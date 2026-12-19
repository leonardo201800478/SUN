#!/usr/bin/env python3
"""Run pinned, instrumented MAME SMS1 against SUN-authored VDP readback fixtures."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

MAME_COMMIT = "20d278a27f121c8ef0ca561622267775fa9cab9d"
SCENARIOS = (
    "vram-back-to-back-readback",
    "write-status-write-readback",
    "one-byte-control-read-address",
    "one-byte-control-write-address",
    "write-then-read",
)


def load_builder():
    path = Path(__file__).with_name("build_sms1_vdp_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_vdp_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import SMS1 VDP diagnostic builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def run_once(binary: Path, output_dir: Path, builder, scenario: str, index: int) -> dict[str, object]:
    rom, manifest = builder.build_scenario(scenario)
    builder.validate_artifacts(rom, manifest)
    rom_sha = hashlib.sha256(rom).hexdigest()
    read_events = [event for event in manifest["events"] if event["kind"] == "IN"]
    addresses = [int(event["store_address"]) for event in read_events]
    lua_addresses = ",".join(str(value) for value in addresses)
    lua = f"""
local addresses = {{{lua_addresses}}}
local frames = 0
emu.register_frame_done(function()
    frames = frames + 1
    if frames >= 2 then
        local cpu = manager.machine.devices[":maincpu"]
        if cpu == nil then
            print("SUN_MAME_ERROR=missing_maincpu")
            manager.machine:exit()
            return
        end
        local mem = cpu.spaces["program"]
        if mem == nil then
            print("SUN_MAME_ERROR=missing_program_space")
            manager.machine:exit()
            return
        end
        local values = {{}}
        for i = 1, #addresses do
            values[i] = string.format("%02X", mem:read_u8(addresses[i]))
        end
        print("SUN_MAME_READBACK=" .. table.concat(values, ","))
        manager.machine:exit()
    end
end)
"""
    scenario_dir = output_dir / scenario / f"run-{index}"
    scenario_dir.mkdir(parents=True, exist_ok=True)
    result_path = scenario_dir / "mame-vdp.json"

    with tempfile.TemporaryDirectory(prefix="sun-mame-vdp-") as temp:
        temp_path = Path(temp)
        rom_path = temp_path / f"{scenario}.sms"
        lua_path = temp_path / "readback.lua"
        trace_path = temp_path / "mame-vdp-state.csv"
        rom_path.write_bytes(rom)
        lua_path.write_text(lua, encoding="utf-8")
        env = os.environ.copy()
        env["SUN_VDP_STATE_TRACE_FILE"] = str(trace_path)
        command = [
            str(binary), "sms1", "-cart", str(rom_path),
            "-autoboot_script", str(lua_path), "-autoboot_delay", "0",
            "-seconds_to_run", "8", "-video", "none", "-sound", "none",
            "-skip_gameinfo", "-noreadconfig",
            "-cfg_directory", str(temp_path / "cfg"),
            "-nvram_directory", str(temp_path / "nvram"),
            "-hash_directory", str(temp_path / "hash"),
        ]
        completed = subprocess.run(
            command, env=env, text=True, capture_output=True, timeout=90
        )
        output = completed.stdout + "\n" + completed.stderr
        if completed.returncode != 0:
            raise RuntimeError(
                f"MAME {scenario} failed ({completed.returncode})\n"
                f"command={command}\noutput tail:\n{output[-8000:]}"
            )
        marker = "SUN_MAME_READBACK="
        lines = [line.strip() for line in output.splitlines() if marker in line]
        if len(lines) != 1:
            raise RuntimeError(
                f"MAME {scenario}: expected one Lua readback marker, got {lines}\n"
                f"output tail:\n{output[-8000:]}"
            )
        raw_values = lines[0].split(marker, 1)[1].split(",") if addresses else []
        if len(raw_values) != len(addresses):
            raise RuntimeError(
                f"MAME {scenario}: readback count {len(raw_values)} != {len(addresses)}"
            )
        read_values = [int(value, 16) for value in raw_values]
        if not trace_path.is_file():
            raise RuntimeError(f"MAME {scenario}: missing internal VDP trace")
        trace_bytes = trace_path.read_bytes()
        trace_text = trace_bytes.decode("utf-8")
        trace_lines = trace_text.splitlines()
        if not trace_lines or trace_lines[0] != (
            "event,frame,vpos,hpos,address,mode,buffer,pending_control,value,extra"
        ):
            raise RuntimeError(f"MAME {scenario}: invalid internal trace header")
        state_trace = []
        for line in trace_lines[1:]:
            fields = line.split(",")
            if len(fields) != 10:
                raise RuntimeError(f"MAME {scenario}: malformed state trace row {line!r}")
            state_trace.append(dict(zip(
                ("event", "frame", "vpos", "hpos", "address", "mode",
                 "buffer", "pending_control", "value", "extra"),
                fields,
            )))
        required = {"data_write.enter"}
        if scenario in ("vram-back-to-back-readback", "write-then-read"):
            required.add("data_read.enter")
        if scenario == "write-status-write-readback":
            required.add("status_read.sampled")
        observed = {row["event"] for row in state_trace}
        missing = sorted(required - observed)
        if missing:
            raise RuntimeError(f"MAME {scenario}: missing required trace events {missing}")
        selected_by_stage = {event["stage"]: index for index, event in enumerate(read_events)}
        selected = [
            read_values[selected_by_stage[stage]]
            for stage in manifest["expected_readback_stages"]
        ]
        result = {
            "status": "CAPTURED",
            "classification": "OBSERVATION — MAME software-visible VDP behavior",
            "reference": {
                "name": "MAME",
                "version": "pinned source",
                "commit": MAME_COMMIT,
            },
            "system": "sms1",
            "profile": manifest["profile"],
            "scenario": scenario,
            "rom_sha256": rom_sha,
            "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "manifest_events": manifest["events"],
            "state_trace": state_trace,
            "state_trace_event_count": len(state_trace),
            "state_trace_sha256": hashlib.sha256(trace_bytes).hexdigest(),
            "read_values_all": read_values,
            "expected_readback_stages": manifest["expected_readback_stages"],
            "expected_readback": manifest["expected_readback"],
            "observed_readback": selected,
            "runner": {
                "returncode": completed.returncode,
                "stdout_tail": completed.stdout[-2000:],
                "stderr_tail": completed.stderr[-2000:],
            },
        }
    result_path.write_text(
        json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(json.dumps(result, indent=2, sort_keys=True))
    return result


def run_scenario(binary: Path, output_dir: Path, builder, scenario: str) -> dict[str, object]:
    runs = [run_once(binary, output_dir, builder, scenario, index) for index in range(1, 4)]
    baseline = runs[0]
    for index, current in enumerate(runs[1:], start=2):
        for key in ("rom_sha256", "manifest_events", "read_values_all", "observed_readback"):
            if current[key] != baseline[key]:
                raise RuntimeError(f"MAME {scenario}: {key} changed on cold start {index}")
    summary = {
        **baseline,
        "status": "PASS",
        "cold_start_runs": len(runs),
        "state_trace_structure_reproducible": all(
            [
                [
                    {key: value for key, value in row.items()
                     if key not in ("frame", "vpos", "hpos")}
                    for row in run["state_trace"]
                ]
                for run in runs[1:]
            ][i] == [
                {key: value for key, value in row.items()
                 if key not in ("frame", "vpos", "hpos")}
                for row in baseline["state_trace"]
            ]
            for i in range(len(runs) - 1)
        ),
        "state_trace_sha256_by_cold_start": [
            run["state_trace_sha256"] for run in runs
        ],
        "runs": runs,
    }
    result_path = output_dir / scenario / "mame-vdp.json"
    result_path.parent.mkdir(parents=True, exist_ok=True)
    result_path.write_text(
        json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(json.dumps(summary, indent=2, sort_keys=True))
    return summary


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing MAME executable: {binary}")
    builder = load_builder()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    for scenario in SCENARIOS:
        run_scenario(binary, args.output_dir, builder, scenario)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
