#!/usr/bin/env python3
"""Capture the SMS1 address-matrix ROM through disposable ares v148 PSG hooks."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import signal
import struct
import subprocess
import tempfile
import time

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"
MAGIC = b"SUNPSG1\0"
RECORD = struct.Struct("<BQHBBBHHBBHHBBHHHBBBBB")
FIELDS = (
    "kind", "tick", "address", "data", "latch_type", "latch_channel",
    "tone0_counter", "tone0_pitch", "tone0_output", "tone0_volume",
    "tone2_counter", "tone2_pitch", "tone2_output", "tone2_volume",
    "noise_counter", "noise_pitch", "noise_lfsr", "noise_rate",
    "noise_enable", "noise_flip", "noise_output", "noise_volume",
)


def load_builder():
    path = Path(__file__).with_name("build_sms1_psg_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_psg_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load SMS1 diagnostic ROM builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def decode_trace(path: Path) -> list[dict[str, int]]:
    raw = path.read_bytes()
    if not raw.startswith(MAGIC):
        raise RuntimeError(f"invalid trace header: {raw[:8]!r}")
    payload = raw[len(MAGIC):]
    if len(payload) % RECORD.size:
        raise RuntimeError(f"truncated trace payload: {len(payload)} bytes")
    return [
        dict(zip(FIELDS, RECORD.unpack_from(payload, offset), strict=True))
        for offset in range(0, len(payload), RECORD.size)
    ]


def terminate_process_group(process: subprocess.Popen[str]) -> None:
    if process.poll() is not None:
        return
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait(timeout=5)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--working-dir", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument("--scenario", choices=("address-matrix", "address-protocol", "fast-burst"), default="address-matrix")
    args = parser.parse_args()

    binary = args.binary.resolve()
    working_dir = args.working_dir.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"ares binary missing or not executable: {binary}")

    builder = load_builder()
    rom_bytes, manifest = builder.build_scenario(args.scenario, None)
    builder.validate_artifacts(rom_bytes, manifest)
    rom_sha256 = hashlib.sha256(rom_bytes).hexdigest()
    expected = [
        item for item in manifest["writes"]
        if (int(item["port16"]) & 0xC0) == 0x40
    ]
    if not expected:
        raise RuntimeError("manifest contains no PSG-selected writes")

    args.output_dir.mkdir(parents=True, exist_ok=True)
    trace_output = args.output_dir / f"ares-{args.scenario}.bin"
    with tempfile.TemporaryDirectory(prefix=f"sun-ares-{args.scenario}-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        rom = temp_dir / f"sms1-psg-{args.scenario}.sms"
        trace = temp_dir / f"ares-{args.scenario}.bin"
        runtime_log = temp_dir / f"ares-{args.scenario}-runtime.log"
        rom.write_bytes(rom_bytes)

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["SUN_PSG_TRACE_FILE"] = str(trace)
        env["SUN_PSG_TRACE_MAX_TICKS"] = "100000000"
        env["SUN_PSG_TRACE_MAX_WRITES"] = str(len(expected))
        env["SUN_PSG_TRACE_CLOCKS"] = "0"
        env["QT_QPA_PLATFORM"] = "xcb"
        command = [
            "xvfb-run", "-a", str(binary), "--kiosk",
            "--system", "Master System", "--setting", "Boot/Prefer=NTSC-U", "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=None",
            "--setting", "Input/Driver=None",
            str(rom),
        ]
        expected_size = len(MAGIC) + 2 * len(expected) * RECORD.size
        with runtime_log.open("w", encoding="utf-8") as output:
            process = subprocess.Popen(
                command, cwd=working_dir, env=env, text=True,
                stdout=output, stderr=subprocess.STDOUT, start_new_session=True,
            )
            deadline = time.monotonic() + args.timeout
            while time.monotonic() < deadline:
                if trace.is_file() and trace.stat().st_size == expected_size:
                    break
                if process.poll() is not None:
                    break
                time.sleep(0.05)
            complete = trace.is_file() and trace.stat().st_size == expected_size
            terminate_process_group(process)
            exit_code = process.returncode
            # Preserve raw evidence before any parsing or manifest validation can fail.
            if trace.is_file():
                shutil.copy2(trace, trace_output)

        if not complete:
            tail = runtime_log.read_text(encoding="utf-8", errors="replace")[-8000:]
            raise RuntimeError(
                f"incomplete ares address-matrix trace; exit={exit_code}; "
                f"size={trace.stat().st_size if trace.exists() else 0}; "
                f"expected={expected_size}; log tail:\n{tail}"
            )

        records = decode_trace(trace)
        if len(records) != 2 * len(expected):
            raise RuntimeError(f"trace record count {len(records)} != {2 * len(expected)}")
        observations = []
        latched_channel: int | None = None
        latched_type: int | None = None
        expected_tone0_volume: int | None = None
        for index, item in enumerate(expected):
            write, state = records[index * 2:index * 2 + 2]
            if write["kind"] != 1 or state["kind"] != 2:
                raise RuntimeError(f"unexpected record pair at index {index}: {write}, {state}")
            if write["address"] != item["port16"] or write["data"] != item["data"]:
                raise RuntimeError(
                    f"write mismatch at {index}: trace={write['address']:04X}/{write['data']:02X}, "
                    f"manifest={item['port16']:04X}/{item['data']:02X}"
                )
            data = int(item["data"])
            if data & 0x80:
                latched_channel = (data >> 5) & 0x03
                latched_type = (data >> 4) & 0x01
                if latched_channel == 0 and latched_type == 1:
                    expected_tone0_volume = data & 0x0F
            elif latched_channel == 0 and latched_type == 1:
                expected_tone0_volume = data & 0x0F
            state_check = expected_tone0_volume is not None
            expected_volume = expected_tone0_volume
            observed_volume = state["tone0_volume"]
            observations.append({
                "stage": item["stage"], "port16": write["address"],
                "data": write["data"], "source_register": item.get("source_register"),
                "out_instruction_start_tstate": item["out_instruction_start_tstate"],
                "out_instruction_end_tstate": item["out_instruction_end_tstate"],
                "ares_psg_clock_index": write["tick"],
                "state_checked": state_check,
                "expected_tone0_volume": expected_volume if state_check else None,
                "observed_tone0_volume": observed_volume,
                "pass": (observed_volume == expected_volume) if state_check else None,
            })

        failures = [item for item in observations if item["state_checked"] and not item["pass"]]
        state_checked_count = sum(1 for item in observations if item["state_checked"])
        state_pass_count = sum(1 for item in observations if item["state_checked"] and item["pass"])
        result = {
            "status": "PASS" if not failures else "FAIL",
            "classification": "OBSERVATION",
            "reference": {
                "name": "ares", "release": "v148", "commit": args.expected_commit,
                "core": "ms", "system": "Master System",
                "settings": {"Boot/Prefer": "NTSC-U"},
                "resolved_profile": "[Sega] Master System (NTSC-U)",
                "profile": "Model::MasterSystemI / Region::NTSCU resolved by ares region preference",
                "bios": "No external BIOS supplied; HOME is isolated for this run.",
            },
            "rom": {"scenario": args.scenario, "sha256": rom_sha256, "size_bytes": len(rom_bytes)},
            "trace": {
                "file": trace_output.name,
                "sha256": hashlib.sha256(trace.read_bytes()).hexdigest(),
                "records": len(records), "record_size": RECORD.size,
            },
            "capture": "all ares-dispatched PSG writes and post-write channel-0 volume state",
            "stimulus": ("fastest consecutive OUT (C),r burst; 12T between OUT starts" if args.scenario == "fast-burst" else "candidate-specific complete setup and no-explicit-delay writes" if args.scenario == "address-protocol" else "bounded address matrix with canonical setup"),
            "observations": observations,
            "pass_count": state_pass_count,
            "fail_count": len(failures),
            "write_match_count": len(observations),
            "state_checked_count": state_checked_count,
            "state_not_checked_count": len(observations) - state_checked_count,
            "runtime_exit_code_after_external_trace_stop": exit_code,
            "limitations": [
                "The ares hook records its own PSG dispatch and post-write software state, not a physical latch edge.",
                "No physical bus waveform, internal silicon signal, PCM or analog output was captured.",
                "Negative-control writes are not dispatched to the ares PSG hook; their absence is checked by the paired Gearsystem device-state probe and pinned source decode.",
                "The trace does not independently assert the active ares region/model; profile-specific claims remain limited."
            ],
        }
        (args.output_dir / f"ares-{args.scenario}.json").write_text(
            json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(json.dumps(result, indent=2, sort_keys=True))
        return 0 if not failures else 1


if __name__ == "__main__":
    raise SystemExit(main())
