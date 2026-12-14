#!/usr/bin/env python3
"""Run the exact SUN SMS1 PSG 12T burst against pinned Mesen2 and assert state."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import subprocess
import tempfile
from pathlib import Path

MESEN2_COMMIT = "137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1"
EXPECTED_DATA = [0x9F, 0x00, 0x9F, 0x05, 0x9F, 0x0A] * 2
EXPECTED_VOLUME = [15, 0, 15, 5, 15, 10] * 2


def load_builder():
    path = Path(__file__).with_name("build_sms1_psg_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_psg_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import SMS1 PSG diagnostic ROM builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()

    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing executable: {binary}")

    builder = load_builder()
    rom, manifest = builder.build_scenario("fast-burst", None)
    builder.validate_artifacts(rom, manifest)
    rom_sha256 = hashlib.sha256(rom).hexdigest()
    if len(manifest["writes"]) != 12:
        raise RuntimeError(f"expected 12 manifest writes, got {len(manifest['writes'])}")

    args.output_dir.mkdir(parents=True, exist_ok=True)
    trace_path = args.output_dir / "mesen2-psg-fast-burst.csv"
    result_path = args.output_dir / "mesen2-psg-fast-burst.json"
    for path in (trace_path, result_path):
        if path.exists():
            path.unlink()

    lua = """
local frames = 0
emu.addEventCallback(function()
    frames = frames + 1
    if frames >= 2 then
        print("SUN_MESEN2_FAST_BURST_FRAMES=" .. frames)
        emu.stop(0)
    end
end, emu.eventType.endFrame)
"""
    config_path = binary.parent / "settings.json"
    if not config_path.exists():
        config_path.write_text("{}", encoding="utf-8")

    with tempfile.TemporaryDirectory(prefix="sun-mesen2-psg-fast-burst-") as temp:
        temp_path = Path(temp)
        rom_path = temp_path / "sun-sms1-psg-fast-burst.sms"
        lua_path = temp_path / "capture.lua"
        rom_path.write_bytes(rom)
        lua_path.write_text(lua, encoding="utf-8")
        env = os.environ.copy()
        env["SUN_MESEN2_PSG_TRACE_FILE"] = str(trace_path)
        command = [str(binary), "--testRunner", str(lua_path), str(rom_path)]
        completed = subprocess.run(
            command, env=env, text=True, capture_output=True, timeout=180
        )
        if completed.returncode != 0:
            raise RuntimeError(
                f"Mesen2 testRunner failed ({completed.returncode})\\n"
                f"stdout:\\n{completed.stdout[-6000:]}\\nstderr:\\n{completed.stderr[-6000:]}"
            )

    if not trace_path.is_file():
        raise RuntimeError("Mesen2 PSG instrumentation produced no trace")
    rows = trace_path.read_text(encoding="utf-8").splitlines()
    if not rows or rows[0] != "master_clock,value,selected_reg,tone0_volume":
        raise RuntimeError("invalid Mesen2 PSG trace header")
    records = []
    for line in rows[1:]:
        fields = line.split(",")
        if len(fields) != 4:
            raise RuntimeError(f"malformed Mesen2 PSG trace row: {line}")
        records.append({
            "master_clock": int(fields[0]),
            "value": int(fields[1]),
            "selected_reg": int(fields[2]),
            "tone0_volume": int(fields[3]),
        })

    if len(records) != 12:
        raise RuntimeError(f"expected 12 PSG writes, observed {len(records)}")
    observed_data = [item["value"] for item in records]
    observed_volume = [item["tone0_volume"] for item in records]
    observed_registers = [item["selected_reg"] for item in records]
    clocks = [item["master_clock"] for item in records]
    if observed_data != EXPECTED_DATA:
        raise RuntimeError(f"PSG write sequence mismatch: {observed_data}")
    if observed_volume != EXPECTED_VOLUME:
        raise RuntimeError(f"volume-state mismatch: {observed_volume}")
    if observed_registers != [1] * 12:
        raise RuntimeError(f"selected-register mismatch: {observed_registers}")
    if any(right < left for left, right in zip(clocks, clocks[1:])):
        raise RuntimeError(f"PSG trace master clock regressed: {clocks}")

    result = {
        "status": "PASS",
        "classification": "OBSERVATION — emulator software state",
        "reference": {
            "name": "Mesen2",
            "version": "2.1.1",
            "commit": MESEN2_COMMIT,
        },
        "profile": "SMS1 NTSC-U diagnostic configuration; not a physical silicon identity",
        "rom": {
            "scenario": "fast-burst",
            "sha256": rom_sha256,
            "size_bytes": len(rom),
        },
        "stimulus": {
            "ports": ["0x9F7E", "0x9F7F"],
            "out_start_spacing_tstates": 12,
            "writes_per_port": 6,
            "data": [f"0x{value:02X}" for value in EXPECTED_DATA[:6]],
        },
        "observed": {
            "write_count": len(records),
            "values": [f"0x{value:02X}" for value in observed_data],
            "selected_registers": observed_registers,
            "tone0_volume_after_each_write": observed_volume,
            "master_clock_after_each_write": clocks,
            "trace_sha256": hashlib.sha256(trace_path.read_bytes()).hexdigest(),
        },
        "limitations": [
            "Mesen2 source is pinned and instrumented only in a disposable build.",
            "The trace records Mesen2's software state after SmsPsg::Write; it is not a physical timing measurement.",
            "Adjacent master-clock samples may be equal; this counter is not treated as exact Z80 T-state timing.",
            "Agreement with another emulator is compatibility evidence, not hardware proof.",
        ],
        "runner": {
            "returncode": completed.returncode,
            "stdout_tail": completed.stdout[-2000:],
            "stderr_tail": completed.stderr[-2000:],
        },
    }
    result_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
