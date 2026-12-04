#!/usr/bin/env python3
"""Run the shared GEAR-004 ROM on instrumented ares v148 and decode its trace."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"
GEARSYSTEM_GEAR004_ROM_SHA256 = "8164ffc2ee96eb561ff21c1df13886d8eeab37d64b0a684c5d2aa98400ab8fda"
MAGIC = b"SUNPSG1\0"
RECORD = struct.Struct("<BQHBBBHHBBHHBBHHHBBBBB")
FIELDS = (
    "kind", "tick", "address", "data", "latch_type", "latch_channel",
    "tone0_counter", "tone0_pitch", "tone0_output", "tone0_volume",
    "tone2_counter", "tone2_pitch", "tone2_output", "tone2_volume",
    "noise_counter", "noise_pitch", "noise_lfsr", "noise_rate",
    "noise_enable", "noise_flip", "noise_output", "noise_volume",
)


def build_shared_gear004_rom(path: Path) -> str:
    """Create the exact 32 KiB GEAR-004 ROM used by the Gearsystem probe."""
    program = bytes([
        0x3E, 0x90, 0xD3, 0x7F,
        0x3E, 0x0F, 0xD3, 0x7F,
        0x3E, 0x03, 0xD3, 0x7F,
        0x18, 0xFE,
    ])
    image = bytearray(0x8000)
    image[:len(program)] = program
    path.write_bytes(image)
    return hashlib.sha256(image).hexdigest()


def decode_trace(path: Path) -> list[dict[str, int]]:
    """Decode the little-endian packed trace records emitted by the disposable build."""
    raw = path.read_bytes()
    if not raw.startswith(MAGIC):
        raise RuntimeError(f"Invalid ares PSG trace header: {raw[:8]!r}")
    payload = raw[len(MAGIC):]
    if len(payload) % RECORD.size:
        raise RuntimeError(
            f"Truncated ares PSG trace: payload={len(payload)} bytes, record_size={RECORD.size}"
        )
    records = []
    for offset in range(0, len(payload), RECORD.size):
        values = RECORD.unpack_from(payload, offset)
        records.append(dict(zip(FIELDS, values, strict=True)))
    return records


def main() -> int:
    """Launch ares in kiosk mode, stop after a fixed PSG tick budget, and compare writes."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--working-dir", required=True, type=Path)
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    parser.add_argument("--max-ticks", type=int, default=65536)
    parser.add_argument("--trace-output", type=Path)
    args = parser.parse_args()

    binary = args.binary.resolve()
    working_dir = args.working_dir.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"ares binary is missing or not executable: {binary}")
    if args.max_ticks < 1024:
        raise SystemExit("--max-ticks must be at least 1024")

    with tempfile.TemporaryDirectory(prefix="sun-ares-gear004-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        rom_path = temp_dir / "sun_gear004_volume_data.sms"
        trace_path = temp_dir / "ares_psg_trace.bin"
        rom_sha256 = build_shared_gear004_rom(rom_path)
        if rom_sha256 != GEARSYSTEM_GEAR004_ROM_SHA256:
            raise RuntimeError(
                f"Shared ROM hash mismatch: expected {GEARSYSTEM_GEAR004_ROM_SHA256}, got {rom_sha256}"
            )

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["SUN_PSG_TRACE_FILE"] = str(trace_path)
        env["SUN_PSG_TRACE_MAX_TICKS"] = str(args.max_ticks)
        env["QT_QPA_PLATFORM"] = "xcb"

        command = [
            "xvfb-run", "-a", str(binary),
            "--kiosk",
            "--system", "Master System",
            "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=None",
            "--setting", "Input/Driver=None",
            str(rom_path),
        ]
        # The disposable hook closes the trace at the exact tick budget. The
        # parent process then terminates the GUI process group; never call
        # std::exit from the PSG worker thread (that triggers GTK teardown there).
        expected_records = 6 + args.max_ticks  # 3 port writes + 3 write states + clocks
        expected_trace_size = len(MAGIC) + expected_records * RECORD.size
        runtime_log = temp_dir / "ares-runtime.log"
        with runtime_log.open("w", encoding="utf-8") as output:
            process = subprocess.Popen(
                command,
                cwd=working_dir,
                env=env,
                text=True,
                stdout=output,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
            deadline = __import__("time").monotonic() + 90
            while True:
                if trace_path.is_file() and trace_path.stat().st_size >= expected_trace_size:
                    break
                if process.poll() is not None:
                    break
                if __import__("time").monotonic() >= deadline:
                    os.killpg(process.pid, __import__("signal").SIGTERM)
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        os.killpg(process.pid, __import__("signal").SIGKILL)
                        process.wait(timeout=5)
                    raise RuntimeError(
                        f"ares did not produce the complete PSG trace within 90 seconds; "
                        f"exit={process.returncode}; log={runtime_log.read_text(encoding='utf-8', errors='replace')[-8000:]}"
                    )
                __import__("time").sleep(0.05)

            trace_complete = (
                trace_path.is_file()
                and trace_path.stat().st_size == expected_trace_size
            )
            if process.poll() is None:
                os.killpg(process.pid, __import__("signal").SIGTERM)
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, __import__("signal").SIGKILL)
                    process.wait(timeout=5)
            runtime_exit_code = process.returncode

        runtime_output = runtime_log.read_text(encoding="utf-8", errors="replace")
        if not trace_complete:
            raise RuntimeError(
                f"ares exited before producing a complete trace; exit={runtime_exit_code}; "
                f"trace_exists={trace_path.is_file()}; "
                f"trace_size={trace_path.stat().st_size if trace_path.exists() else 0}; "
                f"expected_size={expected_trace_size}; "
                f"output_tail:\\n{runtime_output[-8000:]}"
            )
        if not trace_path.is_file():
            raise RuntimeError(
                "ares did not create the trace file; output tail:\n"
                + "\n".join(result.stdout.splitlines()[-80:])
            )

        records = decode_trace(trace_path)
        port_writes = [r for r in records if r["kind"] == 1]
        write_states = [r for r in records if r["kind"] == 2]
        clock_records = [r for r in records if r["kind"] == 3]

        expected_data = [0x90, 0x0F, 0x03]
        actual_data = [r["data"] for r in port_writes[:3]]
        if actual_data != expected_data:
            raise RuntimeError(f"Unexpected ares port write sequence: {actual_data!r}")
        if any((r["address"] & 0x00FF) != 0x7F or (r["address"] & 0x00C0) != 0x0040 for r in port_writes[:3]):
            raise RuntimeError(f"Unexpected PSG port decode: {port_writes[:3]!r}")

        states_by_data = []
        for data in expected_data:
            matching = [r for r in write_states if r["data"] == data]
            if not matching:
                raise RuntimeError(f"Missing post-write state for data 0x{data:02X}")
            states_by_data.append(matching[0])

        observed_volumes = [r["tone0_volume"] for r in states_by_data]
        if observed_volumes != [0, 0, 0]:
            raise RuntimeError(
                f"Unexpected ares tone-0 volume sequence: {observed_volumes}; "
                "expected v148 source behavior [0, 0, 0] for this latch/data-byte fixture"
            )
        if len(clock_records) != args.max_ticks:
            raise RuntimeError(
                f"PSG tick coverage mismatch: {len(clock_records)} != {args.max_ticks}"
            )

        if args.trace_output:
            args.trace_output.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(trace_path, args.trace_output)

        print(json.dumps({
            "case": "GEAR-004 shared ROM on ares v148",
            "ares_commit": args.expected_commit,
            "rom_sha256": rom_sha256,
            "trace_records": len(records),
            "psg_clock_ticks": len(clock_records),
            "port_writes": [
                {"address": f"0x{r['address']:04X}", "data": f"0x{r['data']:02X}"}
                for r in port_writes[:3]
            ],
            "tone0_volume_after_writes": observed_volumes,
            "gear_system_3_9_27_volume_after_same_writes": [0, 15, 3],
            "runtime_difference": "ares v148 ignored the two volume data bytes without a new latch; Gearsystem 3.9.27 applied them.",
            "runtime_exit_code_after_external_trace_stop": runtime_exit_code,
            "runtime_output_tail": runtime_output.splitlines()[-20:],
            "status": "PASS",
            "interpretation": "This is a runtime implementation difference on the identical ROM bytes and pinned revisions. It does not establish which behavior matches physical SMS1 hardware.",
        }, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
