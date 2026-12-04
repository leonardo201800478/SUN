#!/usr/bin/env python3
"""Capture ares v148 post-resampler PSG samples for GEAR-005 white and GEAR-006.

The PCM tap is disposable instrumentation in Core::Audio::Stream::read. ALSA's
null PCM device consumes the stream; no physical audio device is used.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import platform
import shutil
import struct
import subprocess
import tempfile
import time
from pathlib import Path
from typing import Any

from run_ares_gear005_probe import (
    ARES_COMMIT,
    FIELDS,
    MAGIC as TRACE_MAGIC,
    RECORD as TRACE_RECORD,
    build_rom as build_gear005_rom,
    decode_trace,
)
from run_ares_gear006_probe import (
    EXPECTED_ROM_SHA256 as GEAR006_ROM_SHA256,
    build_rom as build_gear006_rom,
    terminate_process_group,
)

PCM_MAGIC = b"SUNPCM1\0"
PCM_HEADER = struct.Struct("<8sIIIIdIIQ")
PCM_SAMPLE_FORMAT_F64LE = 1
DEFAULT_MAX_TICKS = 8192
DEFAULT_PCM_FRAMES = 4096
EXPECTED_SAMPLE_RATE = 48000
EXPECTED_CHANNELS = 1


def sha256_file(path: Path) -> str:
    """Return SHA-256 for a file using bounded memory."""
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_pcm(path: Path) -> tuple[dict[str, Any], list[float]]:
    """Validate the SUNPCM1 header and decode its float64 little-endian samples."""
    raw = path.read_bytes()
    if len(raw) < PCM_HEADER.size:
        raise RuntimeError(f"truncated PCM header: {path}")
    (
        magic,
        version,
        sample_rate,
        channels,
        sample_format,
        source_frequency,
        stream_muted,
        _reserved,
        sample_frames,
    ) = PCM_HEADER.unpack_from(raw)
    if magic != PCM_MAGIC or version != 1:
        raise RuntimeError(f"invalid SUNPCM1 header: magic={magic!r}, version={version}")
    if sample_format != PCM_SAMPLE_FORMAT_F64LE:
        raise RuntimeError(f"unsupported PCM sample format: {sample_format}")
    if sample_rate != EXPECTED_SAMPLE_RATE:
        raise RuntimeError(f"unexpected ares stream sample rate: {sample_rate}")
    if channels != EXPECTED_CHANNELS:
        raise RuntimeError(f"unexpected ares PSG stream channel count: {channels}")
    if stream_muted != 0:
        raise RuntimeError("ares Core::Audio::Stream was muted during the capture")
    expected_size = PCM_HEADER.size + sample_frames * channels * 8
    if sample_frames <= 0 or len(raw) != expected_size:
        raise RuntimeError(
            f"PCM payload size mismatch: frames={sample_frames}, "
            f"size={len(raw)}, expected={expected_size}"
        )
    payload = raw[PCM_HEADER.size:]
    samples = [item[0] for item in struct.iter_unpack("<d", payload)]
    if len(samples) != sample_frames * channels:
        raise RuntimeError("PCM sample count does not match header")
    metadata = {
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_format": "IEEE-754 float64 little-endian",
        "source_frequency_hz": source_frequency,
        "stream_muted": bool(stream_muted),
        "sample_frames": sample_frames,
        "payload_bytes": len(payload),
    }
    return metadata, samples


def write_raw_f64(path: Path, pcm_path: Path) -> None:
    """Copy only the raw sample payload, omitting the SUNPCM1 metadata header."""
    path.write_bytes(pcm_path.read_bytes()[PCM_HEADER.size:])


def convert_to_wav(raw_path: Path, wav_path: Path, sample_rate: int, channels: int) -> dict[str, Any]:
    """Convert float64 raw samples to a standard signed-16-bit PCM WAV."""
    ffmpeg = shutil.which("ffmpeg")
    ffprobe = shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        raise RuntimeError("ffmpeg and ffprobe are required in the PCM capture environment")
    subprocess.run(
        [
            ffmpeg,
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "f64le",
            "-ar",
            str(sample_rate),
            "-ac",
            str(channels),
            "-i",
            str(raw_path),
            "-c:a",
            "pcm_s16le",
            str(wav_path),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    result = subprocess.run(
        [
            ffprobe,
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name,sample_rate,channels,sample_fmt",
            "-of",
            "json",
            str(wav_path),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    streams = json.loads(result.stdout).get("streams", [])
    if len(streams) != 1:
        raise RuntimeError(f"expected one WAV audio stream: {streams}")
    stream = streams[0]
    if (
        stream.get("codec_name") != "pcm_s16le"
        or int(stream.get("sample_rate", 0)) != sample_rate
        or int(stream.get("channels", 0)) != channels
        or stream.get("sample_fmt") != "s16"
    ):
        raise RuntimeError(f"unexpected WAV format: {stream}")
    return stream


def summarize_samples(samples: list[float]) -> dict[str, Any]:
    """Compute simple deterministic PCM metrics without third-party dependencies."""
    if not samples:
        raise ValueError("cannot summarize an empty PCM capture")
    peak = max(abs(value) for value in samples)
    rms = math.sqrt(sum(value * value for value in samples) / len(samples))
    first_nonzero = next(
        (index for index, value in enumerate(samples) if abs(value) > 1e-12),
        None,
    )
    return {
        "sample_values": len(samples),
        "peak_absolute": peak,
        "rms": rms,
        "first_nonzero_sample": first_nonzero,
        "zero_threshold_samples": sum(abs(value) <= 1e-12 for value in samples),
    }


def trace_summary(trace_path: Path, expected_writes: list[int], max_ticks: int) -> dict[str, Any]:
    """Validate the digital trace and summarize LFSR/output-flag transitions."""
    records = decode_trace(trace_path)
    writes = [record for record in records if record["kind"] == 1]
    post_writes = [record for record in records if record["kind"] == 2]
    clocks = [record for record in records if record["kind"] == 3]
    if [record["data"] for record in writes] != expected_writes:
        raise RuntimeError(f"unexpected PSG write sequence: {[r['data'] for r in writes]}")
    if len(post_writes) != len(expected_writes):
        raise RuntimeError(
            f"expected {len(expected_writes)} post-write states, got {len(post_writes)}"
        )
    if len(clocks) != max_ticks:
        raise RuntimeError(f"PSG trace clock count {len(clocks)} != {max_ticks}")
    output_transitions: list[int] = []
    previous_output: int | None = None
    lfsr_transitions: list[int] = []
    previous_lfsr: int | None = None
    for record in clocks:
        output = record["noise_output"]
        lfsr = record["noise_lfsr"]
        if previous_output is not None and output != previous_output:
            output_transitions.append(record["tick"])
        if previous_lfsr is not None and lfsr != previous_lfsr:
            lfsr_transitions.append(record["tick"])
        previous_output = output
        previous_lfsr = lfsr
    return {
        "writes": writes,
        "post_write_states": post_writes,
        "clock_records": len(clocks),
        "noise_output_transition_ticks": output_transitions,
        "noise_lfsr_transition_ticks": lfsr_transitions,
        "trace_sha256": sha256_file(trace_path),
    }


def run_fixture(
    binary: Path,
    working_dir: Path,
    output_dir: Path,
    fixture: str,
    max_ticks: int,
    pcm_frames: int,
) -> dict[str, Any]:
    """Run one fixture with ALSA-null output until both trace and PCM budgets complete."""
    with tempfile.TemporaryDirectory(prefix=f"sun-ares-psg-pcm-{fixture}-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        alsa_config = temp_dir / "asound.conf"
        alsa_config.write_text("pcm.!default { type null }\n", encoding="utf-8")

        rom = temp_dir / f"{fixture}.sms"
        trace_path = output_dir / f"ares_{fixture}_trace.bin"
        pcm_path = output_dir / f"ares_{fixture}.sunpcm"
        raw_path = output_dir / f"ares_{fixture}.f64le"
        wav_path = output_dir / f"ares_{fixture}.wav"
        runtime_log = output_dir / f"ares_{fixture}_runtime.log"
        for path in (trace_path, pcm_path, raw_path, wav_path, runtime_log):
            path.unlink(missing_ok=True)

        if fixture == "gear005_white":
            rom_sha256 = build_gear005_rom(0xE4, rom)
            expected_writes = [0xF0, 0xE4]
        elif fixture == "gear006_mute_unmute":
            _pcs, rom_sha256 = build_gear006_rom(rom)
            if rom_sha256 != GEAR006_ROM_SHA256:
                raise RuntimeError(f"GEAR-006 ROM SHA mismatch: {rom_sha256}")
            expected_writes = [0xE0, 0xF0, 0xFF, 0xF0, 0xF0]
        else:
            raise ValueError(f"unsupported fixture: {fixture}")

        env = os.environ.copy()
        env["HOME"] = str(home)
        env["ALSA_CONFIG_PATH"] = str(alsa_config)
        env["SUN_PSG_TRACE_FILE"] = str(trace_path)
        env["SUN_PSG_TRACE_MAX_TICKS"] = str(max_ticks)
        env["SUN_PSG_PCM_FILE"] = str(pcm_path)
        env["SUN_PSG_PCM_MAX_FRAMES"] = str(pcm_frames)
        env["QT_QPA_PLATFORM"] = "xcb"

        command = [
            "xvfb-run",
            "-a",
            str(binary),
            "--kiosk",
            "--system",
            "Master System",
            "--no-file-prompt",
            "--setting",
            "Video/Driver=None",
            "--setting",
            "Audio/Driver=ALSA",
            "--setting",
            "Input/Driver=None",
            str(rom),
        ]

        expected_trace_records = (4 if fixture == "gear005_white" else 10) + max_ticks
        expected_trace_size = len(TRACE_MAGIC) + expected_trace_records * TRACE_RECORD.size
        deadline = time.monotonic() + 120
        with runtime_log.open("w", encoding="utf-8") as log:
            process = subprocess.Popen(
                command,
                cwd=working_dir,
                env=env,
                text=True,
                stdout=log,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
            complete = False
            pcm_header: dict[str, Any] | None = None
            while time.monotonic() < deadline:
                trace_complete = (
                    trace_path.is_file()
                    and trace_path.stat().st_size == expected_trace_size
                )
                pcm_complete = False
                if pcm_path.is_file() and pcm_path.stat().st_size >= PCM_HEADER.size:
                    raw = pcm_path.read_bytes()
                    fields = PCM_HEADER.unpack_from(raw)
                    pcm_header = {
                        "magic": fields[0],
                        "version": fields[1],
                        "sample_rate_hz": fields[2],
                        "channels": fields[3],
                        "sample_format": fields[4],
                        "source_frequency_hz": fields[5],
                        "stream_muted": fields[6],
                        "reserved": fields[7],
                        "sample_frames": fields[8],
                    }
                    if pcm_header["sample_frames"] == pcm_frames:
                        expected_pcm_size = PCM_HEADER.size + pcm_frames * pcm_header["channels"] * 8
                        pcm_complete = pcm_path.stat().st_size == expected_pcm_size
                if trace_complete and pcm_complete:
                    complete = True
                    break
                if process.poll() is not None:
                    break
                time.sleep(0.05)

            terminate_process_group(process)
            exit_code = process.returncode

        if not complete:
            tail = runtime_log.read_text(encoding="utf-8", errors="replace")[-10000:]
            raise RuntimeError(
                f"{fixture}: incomplete trace/PCM capture; exit={exit_code}; "
                f"trace_size={trace_path.stat().st_size if trace_path.exists() else 0}/"
                f"{expected_trace_size}; pcm_size={pcm_path.stat().st_size if pcm_path.exists() else 0}; "
                f"pcm_header={pcm_header}; log tail:\n{tail}"
            )

        pcm_metadata, samples = parse_pcm(pcm_path)
        if pcm_metadata["sample_frames"] != pcm_frames:
            raise RuntimeError(f"{fixture}: PCM frame count mismatch: {pcm_metadata}")
        source_frame_budget = math.floor(
            max_ticks * pcm_metadata["sample_rate_hz"] / pcm_metadata["source_frequency_hz"]
        )
        safe_frame_budget = math.floor(source_frame_budget * 0.90)
        if pcm_frames > safe_frame_budget:
            raise RuntimeError(
                f"{fixture}: PCM capture exceeds trace-supported sample budget: "
                f"frames={pcm_frames}, safe_budget={safe_frame_budget}, "
                f"source_budget={source_frame_budget}"
            )
        pcm_metadata["trace_supported_sample_budget"] = source_frame_budget
        pcm_metadata["safe_capture_sample_budget"] = safe_frame_budget
        pcm_metrics = summarize_samples(samples)
        trace_metadata = trace_summary(trace_path, expected_writes, max_ticks)
        if not trace_metadata["noise_output_transition_ticks"]:
            raise RuntimeError(f"{fixture}: trace has no noise-output transition for PCM alignment")
        first_output_tick = trace_metadata["noise_output_transition_ticks"][0]
        expected_first_sample = round(
            first_output_tick * pcm_metadata["sample_rate_hz"] / pcm_metadata["source_frequency_hz"]
        )
        observed_first_sample = pcm_metrics["first_nonzero_sample"]
        if observed_first_sample is None or abs(observed_first_sample - expected_first_sample) > 1:
            raise RuntimeError(
                f"{fixture}: PCM/trace onset alignment mismatch: "
                f"tick={first_output_tick}, expected_sample={expected_first_sample}, "
                f"observed_sample={observed_first_sample}"
            )
        alignment = {
            "marker": "first ares noise_output transition",
            "marker_tick": first_output_tick,
            "expected_first_nonzero_sample": expected_first_sample,
            "observed_first_nonzero_sample": observed_first_sample,
            "sample_error": observed_first_sample - expected_first_sample,
            "tolerance_samples": 1,
        }
        write_raw_f64(raw_path, pcm_path)
        wav_metadata = convert_to_wav(
            raw_path,
            wav_path,
            pcm_metadata["sample_rate_hz"],
            pcm_metadata["channels"],
        )

        metadata = {
            "fixture": fixture,
            "output_directory": str(output_dir),
            "system_profile": "SMS1 NTSC-U",
            "emulator": "ares",
            "version": "v148",
            "source_commit": ARES_COMMIT,
            "binary_sha256": sha256_file(binary),
            "host_platform": platform.platform(),
            "python_version": platform.python_version(),
            "core": "ms",
            "rom_sha256": rom_sha256,
            "capture_method": "Core::Audio::Stream::read for Node::Object::name() == PSG only, after core resampler/high-pass; ALSA null PCM consumer",
            "stream_filter": "name() == PSG; YM2413 stream excluded",
            "audio_driver": "ALSA",
            "alsa_config": "pcm.!default { type null }",
            "pcm": pcm_metadata,
            "pcm_metrics": pcm_metrics,
            "pcm_trace_alignment": alignment,
            "wav_stream": wav_metadata,
            "trace": trace_metadata,
            "instrumentation": {
                "trace": "SUNPSG1 internal SN76489 state trace",
                "pcm": "SUNPCM1 post-resampler float64 stream tap",
                "pcm_max_frames": pcm_frames,
                "trace_max_ticks": max_ticks,
            },
            "artifacts": {
                "trace": {"file": trace_path.name, "sha256": sha256_file(trace_path), "size_bytes": trace_path.stat().st_size},
                "pcm": {"file": pcm_path.name, "sha256": sha256_file(pcm_path), "size_bytes": pcm_path.stat().st_size},
                "raw_f64le": {"file": raw_path.name, "sha256": sha256_file(raw_path), "size_bytes": raw_path.stat().st_size},
                "wav": {"file": wav_path.name, "sha256": sha256_file(wav_path), "size_bytes": wav_path.stat().st_size},
                "runtime_log": {"file": runtime_log.name, "sha256": sha256_file(runtime_log), "size_bytes": runtime_log.stat().st_size},
            },
            "limitations": [
                "This is the ares core stream after its resampler and configured filters, before host-level dynamic resampling and physical output.",
                "ALSA null consumes samples without a physical audio device.",
                "The PCM stream is not a measurement of physical SMS1 hardware.",
                "ares and Gearsystem use different resampler/filter pipelines; raw sample equality is not an acceptance criterion.",
            ],
        }
        metadata_path = output_dir / f"ares_{fixture}.json"
        metadata_path.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
        return metadata


def main() -> int:
    """Capture the GEAR-005 white and GEAR-006 mute/unmute PCM windows."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--working-dir", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--max-ticks", type=int, default=DEFAULT_MAX_TICKS)
    parser.add_argument("--pcm-frames", type=int, default=DEFAULT_PCM_FRAMES)
    args = parser.parse_args()

    binary = args.binary.resolve()
    working_dir = args.working_dir.resolve()
    output_dir = args.output_dir.absolute()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"ares binary missing or not executable: {binary}")
    if args.max_ticks < 2048:
        raise SystemExit("--max-ticks must be at least 2048")
    if args.pcm_frames < 512:
        raise SystemExit("--pcm-frames must be at least 512")
    output_dir.mkdir(parents=True, exist_ok=True)

    results = [
        run_fixture(binary, working_dir, output_dir, "gear005_white", args.max_ticks, args.pcm_frames),
        run_fixture(binary, working_dir, output_dir, "gear006_mute_unmute", args.max_ticks, args.pcm_frames),
    ]
    summary = {
        "capture_suite": "PSG-PCM-001",
        "output_directory": str(output_dir),
        "emulator": "ares v148",
        "source_commit": ARES_COMMIT,
        "results": results,
    }
    (output_dir / "ares_pcm_capture_summary.json").write_text(
        json.dumps(summary, indent=2) + "\n",
        encoding="utf-8",
    )
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
