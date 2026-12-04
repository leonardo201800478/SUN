#!/usr/bin/env python3
"""Capture ares v148 periodic and white-noise LFSR sequences for GEAR-005."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import signal
import struct
import subprocess
import tempfile
import time
from pathlib import Path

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
EXPECTED_ROM_SHA256 = {
    0xE0: "9346ca0f702ecec56ce5d5834063d083e6d5708582f25f0bbcac482e6561d9be",
    0xE4: "9e1a4b805b212ec0c89545fc102260ca8ce9c10f1d9ba01293a3e10f1cc616a3",
}


def build_rom(control: int, path: Path) -> str:
    """Build the same 32 KiB periodic/white fixture used by Gearsystem GEAR-005."""
    if control not in (0xE0, 0xE4):
        raise ValueError(f"unsupported noise control: 0x{control:02X}")
    code = bytearray([0x3E, 0xF0, 0xD3, 0x7F, 0x3E, control, 0xD3, 0x7F])
    for _ in range(20):
        code.extend([0x00] * 128)  # 128 NOPs = 512 Z80 T-states
    code.extend([0x18, 0xFE])
    image = bytearray(0x8000)
    image[:len(code)] = code
    path.write_bytes(image)
    digest = hashlib.sha256(image).hexdigest()
    if digest != EXPECTED_ROM_SHA256[control]:
        raise RuntimeError(f"GEAR-005 shared ROM hash mismatch: {digest}")
    return digest


def decode_trace(path: Path) -> list[dict[str, int]]:
    """Decode the packed little-endian trace emitted by the disposable ares hook."""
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


def run_mode(binary: Path, working_dir: Path, control: int, max_ticks: int, output_dir: Path) -> dict:
    """Run one mode until the exact PSG clock budget has been captured."""
    label = "periodic" if control == 0xE0 else "white"
    with tempfile.TemporaryDirectory(prefix=f"sun-ares-gear005-{label}-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        rom = temp_dir / f"sun_gear005_{label}.sms"
        trace = temp_dir / f"ares_gear005_{label}.bin"
        runtime_log = temp_dir / "ares-runtime.log"
        rom_sha256 = build_rom(control, rom)

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["SUN_PSG_TRACE_FILE"] = str(trace)
        env["SUN_PSG_TRACE_MAX_TICKS"] = str(max_ticks)
        env["QT_QPA_PLATFORM"] = "xcb"
        command = [
            "xvfb-run", "-a", str(binary), "--kiosk",
            "--system", "Master System", "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=None",
            "--setting", "Input/Driver=None",
            str(rom),
        ]
        expected_records = 4 + max_ticks  # 2 writes + 2 post-write states + clock records
        expected_size = len(MAGIC) + expected_records * RECORD.size
        with runtime_log.open("w", encoding="utf-8") as output:
            process = subprocess.Popen(
                command, cwd=working_dir, env=env, text=True,
                stdout=output, stderr=subprocess.STDOUT, start_new_session=True,
            )
            deadline = time.monotonic() + 90
            while True:
                if trace.is_file() and trace.stat().st_size == expected_size:
                    break
                if process.poll() is not None:
                    break
                if time.monotonic() >= deadline:
                    os.killpg(process.pid, signal.SIGTERM)
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        os.killpg(process.pid, signal.SIGKILL)
                        process.wait(timeout=5)
                    raise RuntimeError(f"{label}: timeout waiting for complete trace")
                time.sleep(0.05)

            complete = trace.is_file() and trace.stat().st_size == expected_size
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait(timeout=5)
            exit_code = process.returncode

        if not complete:
            tail = runtime_log.read_text(encoding="utf-8", errors="replace")[-8000:]
            raise RuntimeError(
                f"{label}: incomplete trace; exit={exit_code}; "
                f"size={trace.stat().st_size if trace.exists() else 0}; "
                f"expected={expected_size}; log tail:\\n{tail}"
            )

        records = decode_trace(trace)
        writes = [record for record in records if record["kind"] == 1]
        post_writes = [record for record in records if record["kind"] == 2]
        clocks = [record for record in records if record["kind"] == 3]
        expected_writes = [0xF0, control]
        if [record["data"] for record in writes] != expected_writes:
            raise RuntimeError(f"{label}: unexpected PSG writes: {writes}")
        if any((record["address"] & 0xFF) != 0x7F or (record["address"] & 0xC0) != 0x40 for record in writes):
            raise RuntimeError(f"{label}: invalid PSG port decode: {writes}")
        if len(clocks) != max_ticks:
            raise RuntimeError(f"{label}: clock count {len(clocks)} != {max_ticks}")
        if len(post_writes) != 2:
            raise RuntimeError(f"{label}: expected 2 post-write states, got {len(post_writes)}")

        configured = post_writes[-1]
        expected_white = 1 if control == 0xE4 else 0
        if configured["latch_channel"] != 3 or configured["latch_type"] != 0:
            raise RuntimeError(f"{label}: noise register not selected: {configured}")
        if configured["noise_rate"] != 0 or configured["noise_enable"] != expected_white:
            raise RuntimeError(f"{label}: unexpected mode/rate state: {configured}")
        if configured["noise_volume"] != 0:
            raise RuntimeError(f"{label}: noise attenuation is not audible: {configured}")

        # Preserve the exact ares-internal state sequence. Do not equate this
        # representation with Gearsystem's LFSR encoding or infer physical silicon.
        sequence = [configured["noise_lfsr"]]
        transition_ticks = []
        previous = sequence[0]
        # The trace starts at the first port write, so it also contains clocks
        # between the volume write (0xF0) and the noise-control write (0xE0/0xE4).
        # Exclude those pre-configuration clocks from the LFSR sequence.
        clocks_after_config = [
            record for record in clocks if record["tick"] > configured["tick"]
        ]
        for record in clocks_after_config:
            current = record["noise_lfsr"]
            if current != previous:
                sequence.append(current)
                transition_ticks.append(record["tick"])
                previous = current
        if sequence[0] != 0x8000:
            raise RuntimeError(f"{label}: unexpected ares noise-register reset seed 0x{sequence[0]:04X}")
        if len(sequence) < 21:
            raise RuntimeError(
                f"{label}: only {len(sequence)-1} LFSR transitions in {max_ticks} ares PSG clocks"
            )

        output_dir.mkdir(parents=True, exist_ok=True)
        trace_output = output_dir / f"ares-gear005-{label}.bin"
        shutil.copy2(trace, trace_output)
        return {
            "mode": label,
            "control": f"0x{control:02X}",
            "rom_sha256": rom_sha256,
            "trace_sha256": hashlib.sha256(trace.read_bytes()).hexdigest(),
            "trace_file": trace_output.name,
            "trace_records": len(records),
            "psg_clock_ticks": len(clocks),\n            "post_configuration_clock_records": len(clocks_after_config),
            "write_sequence": [f"0x{value:02X}" for value in expected_writes],
            "noise_seed": f"0x{sequence[0]:04X}",
            "first_21_lfsr_states": [f"0x{value:04X}" for value in sequence[:21]],
            "first_20_transition_ticks": transition_ticks[:20],
            "first_20_clock_intervals": [
                b - a for a, b in zip([configured["tick"]] + transition_ticks[:19], transition_ticks[:20])
            ],
            "noise_rate": configured["noise_rate"],
            "noise_enable": configured["noise_enable"],
            "noise_volume": configured["noise_volume"],
            "runtime_exit_code_after_external_trace_stop": exit_code,
        }


def main() -> int:
    """Capture both ares noise modes and verify distinct observed sequences."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--working-dir", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--expected-commit", default=ARES_COMMIT)
    parser.add_argument("--max-ticks", type=int, default=65536)
    args = parser.parse_args()

    binary = args.binary.resolve()
    working_dir = args.working_dir.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"ares binary missing or not executable: {binary}")
    if args.max_ticks < 10240:
        raise SystemExit("--max-ticks must be at least 10240")
    result = {
        "case": "GEAR-005 periodic and white-noise state capture on ares v148",
        "ares_commit": args.expected_commit,
        "max_ticks_per_mode": args.max_ticks,
        "periodic": run_mode(binary, working_dir, 0xE0, args.max_ticks, args.output_dir),
        "white": run_mode(binary, working_dir, 0xE4, args.max_ticks, args.output_dir),
    }
    periodic = result["periodic"]["first_21_lfsr_states"]
    white = result["white"]["first_21_lfsr_states"]
    if periodic == white:
        raise RuntimeError("ares periodic and white-noise sequences did not diverge")
    result["sequences_diverged"] = True
    result["status"] = "PASS"
    result["interpretation"] = (
        "The pinned ares v148 build captured distinct periodic and white-noise LFSR state "
        "sequences for the shared GEAR-005 fixtures. Tick intervals are ares PSG clock "
        "invocations, not assumed Z80 T-states. Internal LFSR encodings are not compared "
        "directly with Gearsystem or treated as physical hardware evidence."
    )
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
