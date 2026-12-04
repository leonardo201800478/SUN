#!/usr/bin/env python3
"""Exercise the public Ares Node::System::power(true) path with noise_output=1."""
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

from run_ares_output_latch_probe import (
    EVENT_HEADER,
    EVENT_MAGIC,
    EVENT_RECORD,
    EVENT_NAMES,
    FIELDS,
    PCM_HEADER,
    PCM_MAGIC,
    decode_events,
    parse_pcm,
    summarize_samples,
)
from run_ares_gear006_probe import terminate_process_group

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"
EXPECTED_ROM_SHA256 = "f0c227adbb1f7bbf02c2d3c0a6b7fc19f9e3a5bdb763698947161bd2f29a4830"
RESET_MAGIC = b"SUNPSGR1"
RESET_HEADER = struct.Struct("<8sII")
RESET_RECORD = struct.Struct("<QQBBBBHHHBBBBB")
RESET_FIELDS = (
    "sequence", "tick", "event", "reset", "source", "mute",
    "counter", "pitch", "lfsr", "rate", "enable", "flip", "output", "volume",
)
RESET_NAMES = {
    1: "host_api_reset_request",
    2: "host_api_reset_return",
    3: "system_power_entry",
    4: "system_power_exit",
    5: "psg_power_entry",
    6: "psg_power_exit",
}


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build_fixture(path: Path) -> str:
    """Generate a stable white-noise ROM that stops writing after latch becomes non-zero."""
    code = bytearray([0x3E, 0xF0, 0xD3, 0x7F, 0x3E, 0xE4, 0xD3, 0x7F])
    code.extend([0x00] * 2048)  # 8192 Z80 T-states; same setup-to-latch schedule as prior fixture
    code.extend([0x18, 0xFE])  # stable loop; no writes after the first latch transition
    image = bytearray(0x8000)
    image[: len(code)] = code
    path.write_bytes(image)
    digest = sha256_file(path)
    if digest != EXPECTED_ROM_SHA256:
        raise RuntimeError(f"reset fixture hash changed: {digest}")
    return digest


def decode_reset_events(path: Path) -> list[dict[str, int]]:
    raw = path.read_bytes()
    if len(raw) < RESET_HEADER.size:
        raise RuntimeError("reset trace header is incomplete")
    magic, version, record_size = RESET_HEADER.unpack_from(raw)
    if magic != RESET_MAGIC or version != 1 or record_size != RESET_RECORD.size:
        raise RuntimeError(
            f"invalid reset trace header: magic={magic!r}, version={version}, record={record_size}"
        )
    payload = raw[RESET_HEADER.size :]
    if len(payload) % RESET_RECORD.size:
        raise RuntimeError(f"truncated reset event payload: {len(payload)} bytes")
    events = [
        dict(zip(RESET_FIELDS, RESET_RECORD.unpack_from(payload, offset), strict=True))
        for offset in range(0, len(payload), RESET_RECORD.size)
    ]
    for index, event in enumerate(events, start=1):
        if event["sequence"] != index:
            raise RuntimeError(f"reset event sequence gap at {index}: {event['sequence']}")
        if event["event"] not in RESET_NAMES:
            raise RuntimeError(f"unknown reset event id: {event['event']}")
    if any(left["tick"] > right["tick"] for left, right in zip(events, events[1:])):
        raise RuntimeError("reset trace PSG tick regressed")
    return events


def compare_reset(events: list[dict[str, int]], reset_events: list[dict[str, int]]) -> dict[str, Any]:
    host_before = [e for e in reset_events if e["event"] == 1]
    host_after = [e for e in reset_events if e["event"] == 2]
    system_before = [e for e in reset_events if e["event"] == 3]
    system_after = [e for e in reset_events if e["event"] == 4]
    psg_before = [e for e in reset_events if e["event"] == 5]
    psg_after = [e for e in reset_events if e["event"] == 6]
    if not all(len(group) == 2 for group in (system_before, system_after, psg_before, psg_after)):
        raise RuntimeError(
            "expected cold power + one host reset at System/PSG boundaries: "
            f"system={len(system_before)}/{len(system_after)}, psg={len(psg_before)}/{len(psg_after)}"
        )
    if len(host_before) != 1 or len(host_after) != 1:
        raise RuntimeError(f"expected exactly one host reset API call: {len(host_before)}/{len(host_after)}")

    request, returned = host_before[0], host_after[0]
    if request["reset"] != 1 or returned["reset"] != 1 or request["source"] != 1 or returned["source"] != 1:
        raise RuntimeError(f"host adapter did not record the requested public reset API: {request} / {returned}")
    if request["tick"] < 513:
        raise RuntimeError(f"host reset occurred before the expected non-zero latch window: {request}")

    sys_pre = [e for e in system_before if e["reset"] == 1]
    sys_post = [e for e in system_after if e["reset"] == 1]
    psg_pre = [e for e in psg_before if e["tick"] == request["tick"]]
    psg_post = [e for e in psg_after if e["tick"] == request["tick"]]
    if len(sys_pre) != 1 or len(sys_post) != 1 or len(psg_pre) != 1 or len(psg_post) != 1:
        raise RuntimeError("host request could not be paired with exactly one System/PSG reset boundary")
    psg_pre, psg_post = psg_pre[0], psg_post[0]
    if not (request["sequence"] < sys_pre[0]["sequence"] < psg_pre["sequence"]
            < psg_post["sequence"] < sys_post[0]["sequence"] < returned["sequence"]):
        raise RuntimeError("host/System/PSG reset call order is not the expected public API chain")
    if psg_pre["output"] != 1 or psg_post["output"] != 0:
        raise RuntimeError(
            f"PSG::power did not show latch 1 -> 0: before={psg_pre['output']} after={psg_post['output']}"
        )
    if psg_pre["lfsr"] == 0x8000 or psg_post["lfsr"] != 0x8000:
        raise RuntimeError("PSG::power state snapshot did not show the expected non-seed -> seed transition")
    if psg_pre["mute"] != 0 or psg_post["mute"] != 0:
        raise RuntimeError("unexpected PSG mute state at reset boundary")

    # Pair the existing SN76489::power() event snapshots at the same tick.
    sn_before = [e for e in events if e["event"] == 10 and e["tick"] == request["tick"]]
    sn_after = [e for e in events if e["event"] == 11 and e["tick"] == request["tick"]]
    if len(sn_before) != 1 or len(sn_after) != 1:
        raise RuntimeError("SN76489::power() before/after snapshots missing at host reset tick")
    if sn_before[0]["output"] != 1 or sn_after[0]["output"] != 0:
        raise RuntimeError("SN76489::power() did not clear the active output latch")

    # The first noise clock after the host API returns must be visible in the old
    # event trace, with the post-power seed/state as its input.
    first_entry = next(
        (e for e in events if e["event"] == 1 and e["tick"] > returned["tick"]), None
    )
    if first_entry is None:
        raise RuntimeError("no noise_clock_entry was captured after host reset return")
    first_exit = next(
        (e for e in events if e["event"] == 7 and e["tick"] == first_entry["tick"]), None
    )
    if first_exit is None:
        raise RuntimeError("first post-reset noise clock has no matching exit")
    if not (
        first_entry["counter"] == 0
        and first_entry["lfsr"] == 0x8000
        and first_entry["flip"] == 0
        and first_entry["output"] == 0
    ):
        raise RuntimeError(f"first post-reset clock did not start from the power state: {first_entry}")

    return {
        "status": "PASS",
        "host_api": "emulator->root->power(true)",
        "host_request_tick": request["tick"],
        "call_order": [
            RESET_NAMES[e["event"]] for e in reset_events
            if request["sequence"] <= e["sequence"] <= returned["sequence"]
        ],
        "psg_power_before": {
            "output": psg_pre["output"], "lfsr": f"0x{psg_pre['lfsr']:04X}",
            "counter": psg_pre["counter"], "flip": psg_pre["flip"], "mute": psg_pre["mute"],
        },
        "psg_power_after": {
            "output": psg_post["output"], "lfsr": f"0x{psg_post['lfsr']:04X}",
            "counter": psg_post["counter"], "flip": psg_post["flip"], "mute": psg_post["mute"],
        },
        "sn76489_power_before_output": sn_before[0]["output"],
        "sn76489_power_after_output": sn_after[0]["output"],
        "first_post_reset_noise_clock": {
            "tick": first_entry["tick"],
            "counter_before": first_entry["counter"],
            "lfsr_before": f"0x{first_entry['lfsr']:04X}",
            "flip_before": first_entry["flip"],
            "output_before": first_entry["output"],
            "counter_after": first_exit["counter"],
            "lfsr_after": f"0x{first_exit['lfsr']:04X}",
            "flip_after": first_exit["flip"],
            "output_after": first_exit["output"],
        },
    }


def capture(binary: Path, working_dir: Path, output_dir: Path, max_ticks: int, pcm_frames: int) -> dict[str, Any]:
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sun-ares-reset-latch-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        alsa = temp_dir / "asound.conf"
        alsa.write_text("pcm.!default { type null }\n", encoding="utf-8")
        rom = temp_dir / "sun_psg_reset_latch.sms"
        rom_sha = build_fixture(rom)
        event_path = output_dir / "ares_reset_latch_events.bin"
        reset_path = output_dir / "ares_reset_latch_api_events.bin"
        pcm_path = output_dir / "ares_reset_latch.sunpcm"
        runtime_log = output_dir / "ares_reset_latch_runtime.log"
        for path in (event_path, reset_path, pcm_path, runtime_log):
            path.unlink(missing_ok=True)

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["ALSA_CONFIG_PATH"] = str(alsa)
        env["SUN_PSG_OUTPUT_TRACE_FILE"] = str(event_path)
        env["SUN_PSG_OUTPUT_TRACE_MAX_TICKS"] = str(max_ticks)
        env["SUN_PSG_RESET_TRACE_FILE"] = str(reset_path)
        env["SUN_PSG_TEST_RESET_AT_TICK"] = "513"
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
                f"incomplete reset capture; exit={exit_code}; "
                f"event_bytes={event_path.stat().st_size if event_path.exists() else 0}; "
                f"reset_bytes={reset_path.stat().st_size if reset_path.exists() else 0}; "
                f"pcm_bytes={pcm_path.stat().st_size if pcm_path.exists() else 0}; log tail:\n{tail}"
            )

        events = decode_events(event_path)
        reset_events = decode_reset_events(reset_path)
        comparison = compare_reset(events, reset_events)

        pcm_metadata, samples = parse_pcm(pcm_path)
        if pcm_metadata["sample_frames"] != pcm_frames:
            raise RuntimeError(f"PCM frame count mismatch: {pcm_metadata}")
        raw_pcm = output_dir / "ares_reset_latch.f64le"
        raw_pcm.write_bytes(pcm_path.read_bytes()[PCM_HEADER.size :])
        rom_out = output_dir / "sun_psg_reset_latch.sms"
        shutil.copy2(rom, rom_out)

        metadata = {
            "profile": "SMS1 NTSC-U",
            "ares_commit": ARES_COMMIT,
            "ares_binary_sha256": sha256_file(binary),
            "rom_sha256": rom_sha,
            "rom_size_bytes": rom.stat().st_size,
            "reset_trigger": "Program::main test adapter -> emulator->root->power(true)",
            "reset_api_matches_host_hotkey_and_menu_expression": True,
            "max_psg_ticks": max_ticks,
            "event_records": len(events),
            "event_trace_sha256": sha256_file(event_path),
            "reset_event_records": len(reset_events),
            "reset_trace_sha256": sha256_file(reset_path),
            "reset_comparison": comparison,
            "pcm": {
                **pcm_metadata,
                **summarize_samples(samples),
                "container_sha256": sha256_file(pcm_path),
                "raw_f64le_sha256": sha256_file(raw_pcm),
                "stream_filter": "ares Core::Audio::Stream::read; Node::Object::name() == PSG; YM2413 excluded",
                "tap": "post-resampler",
            },
            "environment": {
                "platform": platform.platform(),
                "python": platform.python_version(),
                "compiler": subprocess.check_output(["c++", "--version"], text=True).splitlines()[0],
                "cmake": subprocess.check_output(["cmake", "--version"], text=True).splitlines()[0],
                "ninja": subprocess.check_output(["ninja", "--version"], text=True).strip(),
            },
            "process_exit_after_external_trace_stop": exit_code,
            "interpretation": "Ares v148 software-call-path observation only; not physical SMS1 reset evidence.",
        }
        (output_dir / "ares_reset_latch_manifest.json").write_text(
            json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(json.dumps(metadata, indent=2, sort_keys=True))
        return metadata


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--working-dir", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--max-ticks", type=int, default=8192)
    parser.add_argument("--pcm-frames", type=int, default=1536)
    args = parser.parse_args()
    capture(args.binary.resolve(), args.working_dir.resolve(), args.output_dir.resolve(),
            args.max_ticks, args.pcm_frames)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
