#!/usr/bin/env python3
"""Run deterministic post-latch mute/rewrite fixtures against instrumented pinned ares v148."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import struct
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any

from run_ares_psg_pcm_probe import (
    PCM_HEADER,
    PCM_MAGIC,
    parse_pcm,
    sha256_file,
    summarize_samples,
)
from run_ares_gear006_probe import terminate_process_group

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"
EXPECTED_ROM_SHA256 = "84a4bcde585d45406b42223b495fab3583144f7073f176a54975cee0979a11d2"
EVENT_MAGIC = b"SUNPSGE1"
EVENT_HEADER = struct.Struct("<8sII")
EVENT_RECORD = struct.Struct("<QQBBBBHHHBBBBB")
EVENT_NAMES = {
    1: "noise_clock_entry",
    2: "divider_terminal_after_reload",
    3: "latch_before_assignment",
    4: "latch_after_assignment",
    5: "lfsr_before_shift",
    6: "lfsr_after_shift",
    7: "noise_clock_exit",
    8: "psg_write_before",
    9: "psg_write_after",
    10: "power_before",
    11: "power_after",
}
FIELDS = (
    "sequence", "tick", "event", "data", "latch_type", "latch_channel",
    "counter", "pitch", "lfsr", "rate", "enable", "flip", "output", "volume",
)


def build_fixture(path: Path) -> str:
    """Generate a fixed 32 KiB SMS ROM with post-latch mute and noise-control rewrite."""
    code = bytearray([0x3E, 0xF0, 0xD3, 0x7F, 0x3E, 0xE4, 0xD3, 0x7F])
    code.extend([0x00] * 2048)  # 8192 Z80 T-states; reaches the known non-zero output boundary
    code.extend([0x3E, 0xE4, 0xD3, 0x7F])  # rewrite noise control while output latch is non-zero
    code.extend([0x3E, 0xFF, 0xD3, 0x7F])  # mute after the latch-preservation check
    code.extend([0x00] * 128)
    code.extend([0x3E, 0xF0, 0xD3, 0x7F])  # unmute
    code.extend([0x00] * 128)
    code.extend([0x18, 0xFE])  # stable loop while capture reaches its exact tick budget
    image = bytearray(0x8000)
    image[: len(code)] = code
    path.write_bytes(image)
    digest = sha256_file(path)
    if digest != EXPECTED_ROM_SHA256:
        raise RuntimeError(f"discriminating ROM hash changed: {digest}")
    return digest


def decode_events(path: Path) -> list[dict[str, int]]:
    """Decode complete SUNPSGE1 event records and reject truncation or sequence gaps."""
    raw = path.read_bytes()
    if len(raw) < EVENT_HEADER.size:
        raise RuntimeError("event trace header is incomplete")
    magic, version, record_size = EVENT_HEADER.unpack_from(raw)
    if magic != EVENT_MAGIC or version != 1 or record_size != EVENT_RECORD.size:
        raise RuntimeError(
            f"invalid event trace header: magic={magic!r}, version={version}, record={record_size}"
        )
    payload = raw[EVENT_HEADER.size :]
    if len(payload) % EVENT_RECORD.size:
        raise RuntimeError(f"truncated event record payload: {len(payload)} bytes")
    events = [
        dict(zip(FIELDS, EVENT_RECORD.unpack_from(payload, offset), strict=True))
        for offset in range(0, len(payload), EVENT_RECORD.size)
    ]
    for index, event in enumerate(events, start=1):
        if event["sequence"] != index:
            raise RuntimeError(
                f"event sequence gap: index={index}, sequence={event['sequence']}"
            )
        if event["event"] not in EVENT_NAMES:
            raise RuntimeError(f"unknown event id: {event['event']}")
    if any(left["tick"] > right["tick"] for left, right in zip(events, events[1:])):
        raise RuntimeError("PSG event tick regressed")
    return events


def pair_events(events: list[dict[str, int]], before_id: int, after_id: int) -> list[tuple[dict, dict]]:
    """Pair adjacent before/after events and require identical tick and write data."""
    before = [item for item in events if item["event"] == before_id]
    after = [item for item in events if item["event"] == after_id]
    if len(before) != len(after):
        raise RuntimeError(
            f"unpaired events {EVENT_NAMES[before_id]}/{EVENT_NAMES[after_id]}: "
            f"{len(before)} != {len(after)}"
        )
    pairs = list(zip(before, after, strict=True))
    for left, right in pairs:
        if left["tick"] != right["tick"] or left["data"] != right["data"]:
            raise RuntimeError(f"event pair boundary mismatch: {left} / {right}")
    return pairs


def compare_candidates(events: list[dict[str, int]]) -> dict[str, Any]:
    """Evaluate exact pre/post-shift and independent-latch candidate relations."""
    shift_pairs = pair_events(events, 3, 4)
    before_shift = pair_events(events, 5, 6)
    if len(shift_pairs) != len(before_shift):
        raise RuntimeError("latch assignment and LFSR shift event counts differ")
    pre_matches = 0
    post_matches = 0
    for (latch_before, latch_after), (lfsr_before, lfsr_after) in zip(
        shift_pairs, before_shift, strict=True
    ):
        if not (
            latch_before["tick"] == latch_after["tick"]
            == lfsr_before["tick"] == lfsr_after["tick"]
        ):
            raise RuntimeError("shift sub-event tick mismatch")
        pre_matches += latch_after["output"] == (lfsr_before["lfsr"] & 1)
        post_matches += latch_after["output"] == (lfsr_after["lfsr"] & 1)

    # A separate output register must remain unchanged except at its explicit
    # assignment event and power reset. This checks every event boundary exactly.
    retention_mismatches = []
    for previous, current in zip(events, events[1:]):
        if current["event"] not in (4, 11) and current["output"] != previous["output"]:
            retention_mismatches.append({
                "previous_sequence": previous["sequence"],
                "sequence": current["sequence"],
                "previous_event": EVENT_NAMES[previous["event"]],
                "event": EVENT_NAMES[current["event"]],
                "previous_output": previous["output"],
                "output": current["output"],
            })

    writes = pair_events(events, 8, 9)
    mute_pairs = [(a, b) for a, b in writes if a["data"] == 0xFF]
    unmute_pairs = [(a, b) for a, b in writes if a["data"] == 0xF0]
    noise_control_pairs = [(a, b) for a, b in writes if a["data"] == 0xE4]
    if len(mute_pairs) != 1 or len(unmute_pairs) != 2 or len(noise_control_pairs) != 2:
        raise RuntimeError(
            "fixture write coverage mismatch: "
            f"mute={len(mute_pairs)}, volume-zero writes={len(unmute_pairs)}, "
            f"noise_control={len(noise_control_pairs)}"
        )

    mute_write_preserved = mute_pairs[0][0]["output"] == mute_pairs[0][1]["output"]
    unmute_pair = unmute_pairs[-1]  # the first 0xF0 is initial setup; the last is unmute
    unmute_write_preserved = unmute_pair[0]["output"] == unmute_pair[1]["output"]

    rewrite_before, rewrite_after = noise_control_pairs[-1]
    noise_write_preserved = rewrite_after["output"] == rewrite_before["output"]
    noise_write_reset_to_seed = rewrite_after["output"] == (rewrite_after["lfsr"] & 1)
    noise_write_reset_lfsr = rewrite_after["lfsr"] == 0x8000

    power_pairs = pair_events(events, 10, 11)
    if not power_pairs:
        raise RuntimeError("no power() entry/exit events were captured")
    power_output_reset = all(after["output"] == 0 for _before, after in power_pairs)

    first_nonzero = next(
        (item for item in events if item["event"] == 4 and item["output"] == 1), None
    )
    first_nonzero_tick = first_nonzero["tick"] if first_nonzero else None
    mute_tick = mute_pairs[0][0]["tick"]
    unmute_tick = unmute_pair[0]["tick"]
    mute_after_nonzero = first_nonzero_tick is not None and first_nonzero_tick < mute_tick
    muted_clocks = [
        item for item in events
        if item["event"] == 7 and mute_tick < item["tick"] <= unmute_tick
    ]
    muted_latch_updates = [
        item for item in events
        if item["event"] == 4 and mute_tick < item["tick"] < unmute_tick
    ]

    return {
        "shift_events": len(shift_pairs),
        "pre_shift_candidate": {
            "matches": pre_matches,
            "mismatches": len(shift_pairs) - pre_matches,
        },
        "post_shift_candidate": {
            "matches": post_matches,
            "mismatches": len(shift_pairs) - post_matches,
        },
        "independent_latch_retention": {
            "event_boundaries_checked": len(events) - 1,
            "mismatches": len(retention_mismatches),
            "first_mismatch": retention_mismatches[0] if retention_mismatches else None,
        },
        "mute": {
            "tick": mute_tick,
            "output_before": mute_pairs[0][0]["output"],
            "output_after": mute_pairs[0][1]["output"],
            "write_preserved_output": mute_write_preserved,
            "muted_clock_exit_events": len(muted_clocks),
            "latch_updates_while_muted": [
                {"tick": item["tick"], "output": item["output"], "lfsr": f"0x{item['lfsr']:04X}"}
                for item in muted_latch_updates
            ],
        },
        "unmute": {
            "tick": unmute_tick,
            "output_before": unmute_pair[0]["output"],
            "output_after": unmute_pair[1]["output"],
            "write_preserved_output": unmute_write_preserved,
        },
        "noise_control_rewrite": {
            "tick": rewrite_before["tick"],
            "output_before": rewrite_before["output"],
            "output_after": rewrite_after["output"],
            "lfsr_after": f"0x{rewrite_after['lfsr']:04X}",
            "preserve_latch_candidate_matches": noise_write_preserved,
            "reset_to_seed_bit_candidate_matches": noise_write_reset_to_seed,
            "lfsr_seed_reset_matches": noise_write_reset_lfsr,
        },
        "power_calls": len(power_pairs),
        "power_output_after_values": [after["output"] for _before, after in power_pairs],
        "power_output_reset_matches": power_output_reset,
        "first_nonzero_latch_tick": first_nonzero_tick,
        "mute_after_nonzero_latch": mute_after_nonzero,
        "status": "PASS" if (
            pre_matches == len(shift_pairs)
            and len(shift_pairs) > 0
            and post_matches < len(shift_pairs)
            and len(retention_mismatches) == 0
            and mute_after_nonzero
            and mute_write_preserved
            and unmute_write_preserved
            and len(muted_clocks) >= 32
            and noise_write_preserved
            and not noise_write_reset_to_seed
            and noise_write_reset_lfsr
            and power_output_reset
        ) else "FAIL",
    }


def capture(binary: Path, working_dir: Path, output_dir: Path, max_ticks: int, pcm_frames: int) -> dict[str, Any]:
    """Run the deterministic ROM and wait for exact event-trace and PSG-only PCM budgets."""
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sun-ares-output-latch-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        alsa = temp_dir / "asound.conf"
        alsa.write_text("pcm.!default { type null }\n", encoding="utf-8")
        rom = temp_dir / "sun_psg_output_latch.sms"
        rom_sha = build_fixture(rom)
        event_path = output_dir / "ares_output_latch_events.bin"
        pcm_path = output_dir / "ares_output_latch.sunpcm"
        runtime_log = output_dir / "ares_output_latch_runtime.log"
        for path in (event_path, pcm_path, runtime_log):
            path.unlink(missing_ok=True)

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["ALSA_CONFIG_PATH"] = str(alsa)
        env["SUN_PSG_OUTPUT_TRACE_FILE"] = str(event_path)
        env["SUN_PSG_OUTPUT_TRACE_MAX_TICKS"] = str(max_ticks)
        env["SUN_PSG_PCM_FILE"] = str(pcm_path)
        env["SUN_PSG_PCM_MAX_FRAMES"] = str(pcm_frames)
        env["QT_QPA_PLATFORM"] = "xcb"
        command = [
            "xvfb-run", "-a", str(binary), "--kiosk",
            "--system", "Master System", "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=ALSA",
            "--setting", "Input/Driver=None",
            str(rom),
        ]

        deadline = time.monotonic() + 180
        with runtime_log.open("w", encoding="utf-8") as log:
            process = subprocess.Popen(
                command, cwd=working_dir, env=env, text=True,
                stdout=log, stderr=subprocess.STDOUT, start_new_session=True,
            )
            complete = False
            while time.monotonic() < deadline:
                event_complete = False
                if event_path.is_file() and event_path.stat().st_size >= EVENT_HEADER.size + EVENT_RECORD.size:
                    size = event_path.stat().st_size
                    complete_records = (size - EVENT_HEADER.size) // EVENT_RECORD.size
                    with event_path.open("rb") as stream:
                        stream.seek(EVENT_HEADER.size + (complete_records - 1) * EVENT_RECORD.size)
                        last = EVENT_RECORD.unpack(stream.read(EVENT_RECORD.size))
                    event_complete = last[2] == 7 and last[1] >= max_ticks
                pcm_complete = False
                if pcm_path.is_file() and pcm_path.stat().st_size >= PCM_HEADER.size:
                    raw = pcm_path.read_bytes()
                    header = PCM_HEADER.unpack_from(raw)
                    if header[0] == PCM_MAGIC and header[8] == pcm_frames:
                        pcm_complete = len(raw) == PCM_HEADER.size + pcm_frames * header[3] * 8
                if event_complete and pcm_complete:
                    complete = True
                    break
                if process.poll() is not None:
                    break
                time.sleep(0.05)
            terminate_process_group(process)
            exit_code = process.returncode

        if not complete:
            tail = runtime_log.read_text(encoding="utf-8", errors="replace")[-12000:]
            raise RuntimeError(
                f"incomplete event/PCM capture; exit={exit_code}; "
                f"event_bytes={event_path.stat().st_size if event_path.exists() else 0}; "
                f"pcm_bytes={pcm_path.stat().st_size if pcm_path.exists() else 0}; "
                f"log tail:\n{tail}"
            )

        events = decode_events(event_path)
        if not events or events[-1]["event"] != 7 or events[-1]["tick"] < max_ticks:
            raise RuntimeError("event trace did not close at the configured PSG tick budget")
        comparison = compare_candidates(events)

        pcm_metadata, samples = parse_pcm(pcm_path)
        if pcm_metadata["sample_frames"] != pcm_frames:
            raise RuntimeError(f"PCM frame count mismatch: {pcm_metadata}")
        raw_pcm = output_dir / "ares_output_latch.f64le"
        raw_pcm.write_bytes(pcm_path.read_bytes()[PCM_HEADER.size :])
        rom_out = output_dir / "sun_psg_output_latch.sms"
        shutil.copy2(rom, rom_out)

        metadata = {
            "profile": "SMS1 NTSC-U",
            "ares_commit": ARES_COMMIT,
            "ares_binary_sha256": sha256_file(binary),
            "rom_sha256": rom_sha,
            "rom_size_bytes": rom.stat().st_size,
            "write_sequence": ["0xF0", "0xE4", "0xE4", "0xFF", "0xF0"],
            "fixture": "white-noise setup; wait for non-zero output; mute; unmute; rewrite noise control",
            "max_psg_ticks": max_ticks,
            "event_records": len(events),
            "event_trace_sha256": sha256_file(event_path),
            "pcm": {
                **pcm_metadata,
                **summarize_samples(samples),
                "container_sha256": sha256_file(pcm_path),
                "raw_f64le_sha256": sha256_file(raw_pcm),
                "stream_filter": "ares Core::Audio::Stream::read; Node::Object::name() == PSG; YM2413 excluded",
                "tap": "post-resampler",
            },
            "candidate_comparison": comparison,
            "environment": {
                "platform": platform.platform(),
                "python": platform.python_version(),
                "compiler": subprocess.check_output(["c++", "--version"], text=True).splitlines()[0],
                "cmake": subprocess.check_output(["cmake", "--version"], text=True).splitlines()[0],
                "ninja": subprocess.check_output(["ninja", "--version"], text=True).strip(),
            },
            "process_exit_after_external_trace_stop": exit_code,
            "interpretation": (
                "Implementation-level observations of the pinned Ares build only. "
                "Not physical SN76489/SMS1 evidence."
            ),
        }
        (output_dir / "ares_output_latch_manifest.json").write_text(
            json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(json.dumps(metadata, indent=2, sort_keys=True))
        if comparison["status"] != "PASS":
            raise RuntimeError(f"exact event discriminator failed; raw evidence was preserved: {comparison}")
        return metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--working-dir", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--max-ticks", type=int, default=4096)
    parser.add_argument("--pcm-frames", type=int, default=1536)
    args = parser.parse_args()
    capture(args.binary.resolve(), args.working_dir.resolve(), args.output_dir.resolve(),
            args.max_ticks, args.pcm_frames)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
