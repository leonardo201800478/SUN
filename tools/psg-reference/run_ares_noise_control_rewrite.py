#!/usr/bin/env python3
"""Capture ares v148 state around controlled SMS1 noise-control rewrites.

Each offset runs from a fresh ares process and a newly generated diagnostic ROM.
The output is implementation-specific digital evidence, never a hardware oracle.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import shutil
import signal
import struct
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any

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
# Candidate offsets deliberately span short, boundary-adjacent and longer phases.
DEFAULT_OFFSETS = (18, 19, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 1024, 2065)
MIN_POST_WRITE_TICKS = 1024


def load_builder(path: Path):
    """Load the repository's canonical ROM builder without copying its logic."""
    spec = importlib.util.spec_from_file_location("build_sms1_psg_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load diagnostic ROM builder: {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def decode_trace(path: Path) -> list[dict[str, int]]:
    """Decode the binary trace emitted by the disposable ares PSG instrumentation."""
    raw = path.read_bytes()
    if not raw.startswith(MAGIC):
        raise RuntimeError(f"invalid ares trace magic: {raw[:8]!r}")
    payload = raw[len(MAGIC):]
    if len(payload) % RECORD.size:
        raise RuntimeError(f"truncated ares trace payload: {len(payload)} bytes")
    return [
        dict(zip(FIELDS, RECORD.unpack_from(payload, offset), strict=True))
        for offset in range(0, len(payload), RECORD.size)
    ]


def terminate_process_group(process: subprocess.Popen[str]) -> None:
    """Stop the GUI process group after the requested trace has been flushed."""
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


def summarize_trace(records: list[dict[str, int]], manifest: dict[str, Any], gap: int) -> dict[str, Any]:
    """Compare pre/post rewrite divider state and report subsequent LFSR events."""
    writes = [record for record in records if record["kind"] == 1]
    post_writes = [record for record in records if record["kind"] == 2]
    clocks = [record for record in records if record["kind"] == 3]
    declared = manifest["writes"]
    if len(writes) != len(declared) or len(post_writes) != len(declared):
        raise RuntimeError(
            f"gap {gap}: expected {len(declared)} writes and post-states; "
            f"got {len(writes)} writes/{len(post_writes)} post-states"
        )
    if len(clocks) < MIN_POST_WRITE_TICKS:
        raise RuntimeError(f"gap {gap}: only {len(clocks)} PSG clock records captured")
    if [record["data"] for record in writes] != [item["data"] for item in declared]:
        raise RuntimeError(f"gap {gap}: runtime write sequence differs from ROM manifest")

    target_indices = [
        index for index, item in enumerate(declared)
        if item["stage"] == "noise_control_rewrite_same_value"
    ]
    if len(target_indices) != 1:
        raise RuntimeError(f"gap {gap}: expected one target rewrite in manifest")
    target_index = target_indices[0]
    target_event = next(
        index for index, record in enumerate(records)
        if record["kind"] == 1 and record["data"] == declared[target_index]["data"]
        and sum(1 for previous in records[:index] if previous["kind"] == 1) == target_index
    )
    pre_candidates = [
        record for record in records[:target_event]
        if record["kind"] == 3
    ]
    if not pre_candidates:
        raise RuntimeError(f"gap {gap}: no clock state immediately before rewrite")
    before = pre_candidates[-1]
    after = post_writes[target_index]
    if before["tick"] != writes[target_index]["tick"]:
        raise RuntimeError(
            f"gap {gap}: pre-write clock tick {before['tick']} does not match "
            f"write tick {writes[target_index]['tick']}"
        )

    following = [
        record for record in clocks
        if record["tick"] > after["tick"]
    ][:MIN_POST_WRITE_TICKS]
    if len(following) != MIN_POST_WRITE_TICKS:
        raise RuntimeError(f"gap {gap}: insufficient clocks after target rewrite")

    first_lfsr_change = next(
        (
            {"tick": record["tick"], "lfsr": f"0x{record['noise_lfsr']:04X}"}
            for record in following
            if record["noise_lfsr"] != after["noise_lfsr"]
        ),
        None,
    )
    return {
        "gap_tstates": gap,
        "actual_write_start_delta_tstates": (
            declared[target_index]["out_instruction_start_tstate"]
            - declared[target_index - 1]["out_instruction_end_tstate"]
        ),
        "rom_sha256": manifest["sha256"],
        "target_write_tick": writes[target_index]["tick"],
        "pre_write": {
            key: before[key] for key in (
                "noise_counter", "noise_pitch", "noise_lfsr", "noise_rate",
                "noise_enable", "noise_flip", "noise_output", "tone2_counter",
                "tone2_pitch", "tone2_output",
            )
        },
        "post_write": {
            key: after[key] for key in (
                "noise_counter", "noise_pitch", "noise_lfsr", "noise_rate",
                "noise_enable", "noise_flip", "noise_output", "tone2_counter",
                "tone2_pitch", "tone2_output",
            )
        },
        "same_value_rewrite_preserved": {
            key: before[key] == after[key]
            for key in ("noise_counter", "noise_flip", "noise_output", "tone2_counter", "tone2_output")
        },
        "lfsr_reseeded_to_8000": after["noise_lfsr"] == 0x8000,
        "first_post_write_lfsr_change": first_lfsr_change,
        "post_write_clock_records": len(following),
        "status": "CAPTURED",
        "evidence_class": "OBSERVATION",
    }


def run_gap(
    binary: Path, working_dir: Path, builder: Any, gap: int,
    output_dir: Path, max_ticks: int, timeout_seconds: int,
) -> dict[str, Any]:
    """Run one gap from a fresh cold-start process and preserve its raw trace."""
    rom, manifest = builder.build_scenario("noise-control-rewrite", gap)
    builder.validate_artifacts(rom, manifest)
    with tempfile.TemporaryDirectory(prefix=f"sun-ares-noise-rewrite-{gap}-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        rom_path = temp_dir / f"noise-control-rewrite-{gap}.sms"
        trace_path = temp_dir / f"ares-noise-control-rewrite-{gap}.bin"
        log_path = temp_dir / "ares-runtime.log"
        rom_path.write_bytes(rom)

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["SUN_PSG_TRACE_FILE"] = str(trace_path)
        env["SUN_PSG_TRACE_MAX_TICKS"] = str(max_ticks)
        env["SUN_PSG_TRACE_CLOCKS"] = "1"
        env["QT_QPA_PLATFORM"] = "xcb"
        command = [
            "xvfb-run", "-a", str(binary), "--kiosk",
            "--system", "Master System", "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=None",
            "--setting", "Input/Driver=None",
            str(rom_path),
        ]
        expected_records = 2 * len(manifest["writes"]) + max_ticks
        expected_size = len(MAGIC) + expected_records * RECORD.size
        with log_path.open("w", encoding="utf-8") as log:
            process = subprocess.Popen(
                command, cwd=working_dir, env=env, text=True,
                stdout=log, stderr=subprocess.STDOUT, start_new_session=True,
            )
            deadline = time.monotonic() + timeout_seconds
            while True:
                if trace_path.is_file() and trace_path.stat().st_size == expected_size:
                    break
                if process.poll() is not None:
                    break
                if time.monotonic() >= deadline:
                    terminate_process_group(process)
                    raise RuntimeError(f"gap {gap}: timeout waiting for complete ares trace")
                time.sleep(0.05)
            complete = trace_path.is_file() and trace_path.stat().st_size == expected_size
            terminate_process_group(process)
            exit_code = process.returncode

        if not complete:
            tail = log_path.read_text(encoding="utf-8", errors="replace")[-8000:]
            raise RuntimeError(
                f"gap {gap}: incomplete trace; exit={exit_code}; "
                f"size={trace_path.stat().st_size if trace_path.exists() else 0}; "
                f"expected={expected_size}; log tail:\n{tail}"
            )

        records = decode_trace(trace_path)
        result = summarize_trace(records, manifest, gap)
        output_dir.mkdir(parents=True, exist_ok=True)
        trace_output = output_dir / f"ares-noise-control-rewrite-{gap}.bin"
        manifest_output = output_dir / f"noise-control-rewrite-{gap}.json"
        shutil.copy2(trace_path, trace_output)
        manifest_output.write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
        result.update({
            "ares_commit": ARES_COMMIT,
            "trace_sha256": hashlib.sha256(trace_path.read_bytes()).hexdigest(),
            "trace_file": trace_output.name,
            "manifest_file": manifest_output.name,
            "runtime_exit_code_after_trace_stop": exit_code,
        })
        return result


def main() -> int:
    """Capture selected rewrite offsets; all runs are independent cold starts."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--working-dir", required=True, type=Path)
    parser.add_argument("--rom-builder", type=Path, default=Path("tools/psg-reference/build_sms1_psg_diag.py"))
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--offsets", default=",".join(map(str, DEFAULT_OFFSETS)))
    parser.add_argument("--max-ticks", type=int, default=8192)
    parser.add_argument("--timeout-seconds", type=int, default=90)
    args = parser.parse_args()

    binary = args.binary.resolve()
    working_dir = args.working_dir.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"ares binary missing or not executable: {binary}")
    if args.max_ticks < MIN_POST_WRITE_TICKS:
        raise SystemExit(f"--max-ticks must be at least {MIN_POST_WRITE_TICKS}")
    offsets = [int(value, 0) for value in args.offsets.split(",") if value]
    if not offsets or len(set(offsets)) != len(offsets):
        raise SystemExit("--offsets must contain unique gap values")
    if any(value < 18 or value > 4096 for value in offsets):
        raise SystemExit("--offsets values must be within 18..4096 T-states")

    builder = load_builder(args.rom_builder.resolve())
    results = [
        run_gap(binary, working_dir, builder, gap, args.output_dir.resolve(), args.max_ticks, args.timeout_seconds)
        for gap in offsets
    ]
    summary = {
        "case": "ares v148 SMS1 noise-control same-value rewrite",
        "ares_commit": ARES_COMMIT,
        "offsets": offsets,
        "cold_start_per_offset": True,
        "capture_ticks_per_offset": args.max_ticks,
        "results": results,
        "interpretation": (
            "This is an implementation-specific trace of ares v148. Pre/post state records "
            "are adjacent to the software-visible write call and chip-clock records; they "
            "do not identify a physical PSG latch edge, hardware phase, or universal SMS1 behavior."
        ),
        "status": "CAPTURED",
        "evidence_class": "OBSERVATION",
    }
    args.output_dir.mkdir(parents=True, exist_ok=True)
    (args.output_dir / "ares-noise-control-rewrite-summary.json").write_text(
        json.dumps(summary, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
        json.dumps(summary, indent=2, sort_keys=True) + "\n",
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
