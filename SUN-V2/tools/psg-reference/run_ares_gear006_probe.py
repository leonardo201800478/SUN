#!/usr/bin/env python3
"""Capture ares v148 PSG state across the shared GEAR-006 mute/unmute fixture."""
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
EXPECTED_ROM_SHA256 = "10da162458046642512100501a4a8769ed210d7d8d42469e27f1b60d8b2fb41a"
MAGIC = b"SUNPSG1\0"
RECORD = struct.Struct("<BQHBBBHHBBHHBBHHHBBBBB")
FIELDS = (
    "kind", "tick", "address", "data", "latch_type", "latch_channel",
    "tone0_counter", "tone0_pitch", "tone0_output", "tone0_volume",
    "tone2_counter", "tone2_pitch", "tone2_output", "tone2_volume",
    "noise_counter", "noise_pitch", "noise_lfsr", "noise_rate",
    "noise_enable", "noise_flip", "noise_output", "noise_volume",
)
EXPECTED_WRITES = [0xE0, 0xF0, 0xFF, 0xF0, 0xF0]
EXPECTED_VOLUMES = [15, 0, 15, 0, 0]


def build_rom(path: Path) -> tuple[dict[str, str], str]:
    """Build the exact 32 KiB GEAR-006 ROM used by Gearsystem 3.9.27."""
    code = bytearray([
        0x3E, 0xE0, 0xD3, 0x7F,  # periodic N/512
        0x3E, 0xF0, 0xD3, 0x7F,  # noise attenuation 0 (audible)
    ])
    code.extend([0x00] * 384)  # 1536T audible interval
    code.extend([0x3E, 0xFF, 0xD3, 0x7F])  # latch noise attenuation 15 (mute)
    after_mute = len(code)
    code.extend([0x3E, 0xF0])  # load volume latch byte for unmute
    code.extend([0x00] * 640)  # 2560T muted interval; A remains 0xF0
    before_unmute = len(code)
    code.extend([0xD3, 0x7F])  # latch noise attenuation 0 (unmute)
    after_unmute = len(code)
    code.extend([0x00] * 128)  # exactly 512T after unmute write
    code.extend([0xD3, 0x7F])  # same-value volume latch commits elapsed PSG time
    after_first_segment = len(code)
    code.extend([0x18, 0xFE])
    if len(code) >= 0x4000:
        raise RuntimeError("GEAR-006 fixture exceeds first ROM bank")

    image = bytearray(0x8000)
    image[:len(code)] = code
    path.write_bytes(image)
    digest = hashlib.sha256(image).hexdigest()
    if digest != EXPECTED_ROM_SHA256:
        raise RuntimeError(f"GEAR-006 shared ROM SHA-256 mismatch: {digest}")
    return {
        "after_mute": f"{after_mute:04X}",
        "before_unmute": f"{before_unmute:04X}",
        "after_unmute": f"{after_unmute:04X}",
        "after_first_segment": f"{after_first_segment:04X}",
    }, digest


def decode_trace(path: Path) -> list[dict[str, int]]:
    """Decode the packed little-endian trace emitted by disposable ares instrumentation."""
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
    """Stop the GUI process group without treating an already-exited process as an error."""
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
    """Capture mute/unmute boundaries and classify LFSR movement in each volume window."""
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
    if args.max_ticks < 8192:
        raise SystemExit("--max-ticks must be at least 8192")

    with tempfile.TemporaryDirectory(prefix="sun-ares-gear006-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        rom = temp_dir / "sun_gear006_unmute_sequence.sms"
        trace = temp_dir / "ares_gear006_unmute.bin"
        runtime_log = temp_dir / "ares-runtime.log"
        pcs, rom_sha256 = build_rom(rom)

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["SUN_PSG_TRACE_FILE"] = str(trace)
        env["SUN_PSG_TRACE_MAX_TICKS"] = str(args.max_ticks)
        env["QT_QPA_PLATFORM"] = "xcb"
        command = [
            "xvfb-run", "-a", str(binary), "--kiosk",
            "--system", "Master System", "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=None",
            "--setting", "Input/Driver=None",
            str(rom),
        ]
        expected_records = 2 * len(EXPECTED_WRITES) + args.max_ticks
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
                    terminate_process_group(process)
                    raise RuntimeError("GEAR-006 timed out waiting for the complete PSG trace")
                time.sleep(0.05)

            complete = trace.is_file() and trace.stat().st_size == expected_size
            terminate_process_group(process)
            exit_code = process.returncode

        if not complete:
            tail = runtime_log.read_text(encoding="utf-8", errors="replace")[-8000:]
            raise RuntimeError(
                f"incomplete GEAR-006 trace; exit={exit_code}; "
                f"size={trace.stat().st_size if trace.exists() else 0}; "
                f"expected={expected_size}; log tail:\n{tail}"
            )

        records = decode_trace(trace)
        writes = [record for record in records if record["kind"] == 1]
        post_writes = [record for record in records if record["kind"] == 2]
        clocks = [record for record in records if record["kind"] == 3]
        if [record["data"] for record in writes] != EXPECTED_WRITES:
            raise RuntimeError(f"unexpected GEAR-006 PSG write sequence: {writes}")
        if len(post_writes) != len(EXPECTED_WRITES):
            raise RuntimeError(f"expected 5 post-write states, got {len(post_writes)}")
        if len(clocks) != args.max_ticks:
            raise RuntimeError(f"clock count {len(clocks)} != {args.max_ticks}")
        if any(
            (record["address"] & 0xFF) != 0x7F or (record["address"] & 0xC0) != 0x40
            for record in writes
        ):
            raise RuntimeError(f"invalid PSG port decode: {writes}")

        if [record["noise_volume"] for record in post_writes] != EXPECTED_VOLUMES:
            raise RuntimeError(
                "unexpected post-write attenuation sequence: "
                f"{[record['noise_volume'] for record in post_writes]}"
            )
        if any(record["noise_rate"] != 0 or record["noise_enable"] != 0 for record in post_writes):
            raise RuntimeError("GEAR-006 trace left periodic N/512 mode")
        if post_writes[0]["noise_lfsr"] != 0x8000:
            raise RuntimeError(
                f"noise LFSR did not reset to 0x8000: 0x{post_writes[0]['noise_lfsr']:04X}"
            )

        initial_audible = post_writes[1]
        mute_state = post_writes[2]
        unmute_state = post_writes[3]
        first_segment_state = post_writes[4]

        def clocks_between(start_tick: int, end_tick: int) -> list[dict[str, int]]:
            return [
                record for record in clocks
                if start_tick < record["tick"] <= end_tick
            ]

        audible_before_mute = clocks_between(initial_audible["tick"], mute_state["tick"])
        muted_clocks = clocks_between(mute_state["tick"], unmute_state["tick"])
        audible_after_unmute = clocks_between(unmute_state["tick"], first_segment_state["tick"])

        for label, segment, expected_volume in (
            ("audible_before_mute", audible_before_mute, 0),
            ("muted_interval", muted_clocks, 15),
            ("audible_after_unmute", audible_after_unmute, 0),
        ):
            if not segment:
                raise RuntimeError(f"{label}: no PSG clock records inside the fixture window")
            if any(record["noise_volume"] != expected_volume for record in segment):
                raise RuntimeError(f"{label}: volume boundary did not match {expected_volume}")

        def transitions(segment: list[dict[str, int]], initial: int) -> tuple[int, list[int]]:
            previous = initial
            count = 0
            states = [initial]
            for record in segment:
                current = record["noise_lfsr"]
                if current != previous:
                    count += 1
                    states.append(current)
                    previous = current
            return count, states

        audible_before_count, audible_before_states = transitions(
            audible_before_mute, initial_audible["noise_lfsr"]
        )
        muted_count, muted_states = transitions(muted_clocks, mute_state["noise_lfsr"])
        audible_after_count, audible_after_states = transitions(
            audible_after_unmute, unmute_state["noise_lfsr"]
        )

        args.output_dir.mkdir(parents=True, exist_ok=True)
        trace_output = args.output_dir / "ares-gear006-unmute.bin"
        shutil.copy2(trace, trace_output)

        result = {
            "case": "GEAR-006 first fixed-noise segment after mute/unmute on ares v148",
            "ares_commit": args.expected_commit,
            "rom_sha256": rom_sha256,
            "rom_size_bytes": rom.stat().st_size,
            "breakpoints": pcs,
            "trace_sha256": hashlib.sha256(trace.read_bytes()).hexdigest(),
            "trace_file": trace_output.name,
            "trace_records": len(records),
            "psg_clock_ticks": len(clocks),
            "write_sequence": [f"0x{value:02X}" for value in EXPECTED_WRITES],
            "post_write_states": [
                {
                    "write": f"0x{write['data']:02X}",
                    "tick": write["tick"],
                    "noise_lfsr": f"0x{state['noise_lfsr']:04X}",
                    "noise_volume": state["noise_volume"],
                    "noise_rate": state["noise_rate"],
                    "noise_enable": state["noise_enable"],
                }
                for write, state in zip(writes, post_writes, strict=True)
            ],
            "windows": {
                "audible_before_mute": {
                    "clock_records": len(audible_before_mute),
                    "lfsr_transitions": audible_before_count,
                    "first_states": [f"0x{value:04X}" for value in audible_before_states[:21]],
                },
                "muted_interval": {
                    "clock_records": len(muted_clocks),
                    "lfsr_transitions": muted_count,
                    "first_states": [f"0x{value:04X}" for value in muted_states[:21]],
                    "lfsr_unchanged": muted_count == 0,
                },
                "audible_after_unmute_512t": {
                    "clock_records": len(audible_after_unmute),
                    "lfsr_transitions": audible_after_count,
                    "first_states": [f"0x{value:04X}" for value in audible_after_states[:21]],
                },
            },
            "runtime_exit_code_after_external_trace_stop": exit_code,
            "status": "PASS",
            "interpretation": (
                "The ares v148 trace captured the exact shared GEAR-006 ROM and all PSG write/volume "
                "windows. LFSR transition counts are observations of the pinned implementation's "
                "internal state; they are not assumed to represent audible PCM or physical hardware."
            ),
        }
        print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
