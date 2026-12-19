#!/usr/bin/env python3
"""Run SMS1 VDP readback fixtures in pinned Mesen2 and read CPU RAM via Lua."""
from __future__ import annotations

import argparse
import csv
import hashlib
import importlib.util
import json
import os
import subprocess
import tempfile
from pathlib import Path

MESEN2_COMMIT = "b9fa69ddc6d0a331fb103fdb5eef6904305703c2"
SCENARIOS = ("vram-back-to-back-readback", "write-status-write-readback", "one-byte-control-read-address", "one-byte-control-write-address", "write-then-read")


def load_builder():
    path = Path(__file__).with_name("build_sms1_vdp_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_vdp_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import SMS1 VDP diagnostic builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def run_scenario_once(binary: Path, output_dir: Path, builder, scenario: str, run_index: int) -> dict[str, object]:
    rom, manifest = builder.build_scenario(scenario)
    builder.validate_artifacts(rom, manifest)
    rom_sha = hashlib.sha256(rom).hexdigest()
    events = manifest["events"]
    read_events = [event for event in events if event["kind"] == "IN"]
    addresses = [int(event["store_address"]) for event in read_events]
    address_list = ",".join(str(address) for address in addresses)
    lua = f"""
local addresses = {{{address_list}}}
local frames = 0
local captured = false
emu.addEventCallback(function()
    frames = frames + 1
    if frames >= 2 and not captured then
        captured = true
        local values = {{}}
        for i = 1, #addresses do
            values[i] = string.format("%02X", emu.read(addresses[i], emu.memType.smsDebug))
        end
        print("SUN_VDP_READBACK=" .. table.concat(values, ","))
        emu.stop(0)
    end
end, emu.eventType.endFrame)
"""
    scenario_dir = output_dir / scenario / f"run-{run_index}"
    scenario_dir.mkdir(parents=True, exist_ok=True)
    result_path = scenario_dir / "mesen2-vdp.json"

    config_path = binary.parent / "settings.json"
    if not config_path.exists():
        config_path.write_text("{}", encoding="utf-8")

    with tempfile.TemporaryDirectory(prefix="sun-mesen2-vdp-") as temp:
        temp_path = Path(temp)
        rom_path = temp_path / f"{scenario}.sms"
        lua_path = temp_path / "readback.lua"
        trace_path = temp_path / "mesen2-vdp-state.csv"
        rom_path.write_bytes(rom)
        lua_path.write_text(lua, encoding="utf-8")
        env = os.environ.copy()
        env["SUN_VDP_STATE_TRACE_FILE"] = str(trace_path)
        completed = subprocess.run(
            [str(binary), "--testRunner", str(lua_path), str(rom_path)],
            env=env,
            text=True,
            capture_output=True,
            timeout=180,
        )
        if not trace_path.is_file():
            raise RuntimeError(f"Mesen2 {scenario}: missing internal VDP state trace")
        with trace_path.open(encoding="utf-8", newline="") as trace_file:
            state_trace = list(csv.DictReader(trace_file))
        if not state_trace or not any(row["event"] == "io_write.enter" for row in state_trace):
            raise RuntimeError(f"Mesen2 {scenario}: internal trace has no VDP I/O callback")
        state_trace_sha256 = hashlib.sha256(trace_path.read_bytes()).hexdigest()
    if completed.returncode != 0:
        raise RuntimeError(
            f"Mesen2 {scenario} failed ({completed.returncode})\\n"
            f"stdout:\\n{completed.stdout[-5000:]}\\nstderr:\\n{completed.stderr[-5000:]}"
        )

    marker = "SUN_VDP_READBACK="
    output = completed.stdout + "\n" + completed.stderr
    lines = [line.strip() for line in output.splitlines() if marker in line]
    if not lines:
        raise RuntimeError(f"Mesen2 {scenario}: missing readback marker; output tail:\\n{output[-5000:]}")
    if len(set(lines)) != 1:
        raise RuntimeError(f"Mesen2 {scenario}: repeated callbacks returned different RAM snapshots: {lines}")
    raw_values = lines[0].split(marker, 1)[1].strip().split(",") if addresses else []
    if len(raw_values) != len(addresses):
        raise RuntimeError(f"Mesen2 {scenario}: readback count {len(raw_values)} != {len(addresses)}")
    read_values = [int(value, 16) for value in raw_values]
    read_stage_indices = {event["stage"]: index for index, event in enumerate(read_events)}
    selected = [
        read_values[read_stage_indices[stage]]
        for stage in manifest["expected_readback_stages"]
    ]
    result = {
        "status": "CAPTURED",
        "classification": "OBSERVATION — emulator software-visible readback",
        "reference": {"name": "Mesen2", "version": "2.1.1", "commit": MESEN2_COMMIT},
        "profile": manifest["profile"],
        "scenario": scenario,
        "rom_sha256": rom_sha,
        "manifest_events": events,
        "state_trace": state_trace,
        "state_trace_event_count": len(state_trace),
        "state_trace_sha256": state_trace_sha256,
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "read_values_all": read_values,
        "expected_readback_stages": manifest["expected_readback_stages"],
        "expected_readback": manifest["expected_readback"],
        "observed_readback": selected,
        "runner": {
            "returncode": completed.returncode,
            "stdout_tail": completed.stdout[-1500:],
            "stderr_tail": completed.stderr[-1500:],
        },
    }
    result_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return result


def run_scenario(binary: Path, output_dir: Path, builder, scenario: str) -> dict[str, object]:
    runs = [run_scenario_once(binary, output_dir, builder, scenario, index) for index in range(1, 4)]
    baseline = runs[0]
    for index, current in enumerate(runs[1:], start=2):
        if current["rom_sha256"] != baseline["rom_sha256"]:
            raise RuntimeError(f"{scenario}: ROM SHA changed on cold start {index}")
        if current["read_values_all"] != baseline["read_values_all"]:
            raise RuntimeError(f"{scenario}: Mesen2 readback changed on cold start {index}")
        if current["observed_readback"] != baseline["observed_readback"]:
            raise RuntimeError(f"{scenario}: Mesen2 selected readback changed on cold start {index}")
    def normalized_trace(run):
        return [
            {key: value for key, value in row.items() if key not in ("cycle", "scanline")}
            for row in run["state_trace"]
        ]

    trace_structure = normalized_trace(runs[0])
    trace_structure_reproducible = all(
        normalized_trace(run) == trace_structure for run in runs[1:]
    )
    summary = {
        **baseline,
        "status": "PASS",
        "cold_start_runs": len(runs),
        "state_trace_structure_reproducible": trace_structure_reproducible,
        "state_trace_sha256_by_cold_start": [run["state_trace_sha256"] for run in runs],
        "runs": runs,
    }
    result_path = output_dir / scenario / "mesen2-vdp.json"
    result_path.parent.mkdir(parents=True, exist_ok=True)
    result_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2, sort_keys=True))
    return summary


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing Mesen2 executable: {binary}")
    builder = load_builder()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    for scenario in SCENARIOS:
        run_scenario(binary, args.output_dir, builder, scenario)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
