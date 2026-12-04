#!/usr/bin/env python3
"""Capture Gearsystem SMS1 PSG PCM through its headless MCP AVI recorder.

This is a disposable reference-emulator probe. It does not modify SUN runtime
code and does not claim physical SN76489 behavior.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import platform
import shutil
import struct
import subprocess
import tempfile
import wave
from pathlib import Path
from typing import Any

from gearsystem_mcp_smoke import McpProcess, PROTOCOL_VERSION, require_success, tool_payload
from gearsystem_noise_sequence_probe import make_rom as make_gear005_rom
from gearsystem_unmute_sequence_probe import build_rom as build_gear006_rom

GEARSYSTEM_VERSION = "3.9.27"
GEARSYSTEM_COMMIT = "7babc530c30b5bfd06f300a899e44074f8cadcbc"
GEARSYSTEM_RELEASE_ASSET_SHA256 = (
    "ea12ab58bcb79a37ea222607d071a99884b7e922088a98ac1fc99005f9ed0ee7"
)
EXPECTED_SAMPLE_RATE = 44100
EXPECTED_CHANNELS = 2
EXPECTED_SAMPLE_WIDTH = 2


def sha256_file(path: Path) -> str:
    """Return the SHA-256 digest of a file without loading it all into memory."""
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require_tools(client: McpProcess, required: set[str]) -> None:
    """Fail early if the pinned MCP server does not expose the recording tools."""
    result = require_success(client.request("tools/list"), "tools/list")
    tools = result.get("tools")
    if not isinstance(tools, list):
        raise RuntimeError(f"MCP tools/list returned an invalid result: {response}")
    available = {
        item.get("name")
        for item in tools
        if isinstance(item, dict) and isinstance(item.get("name"), str)
    }
    missing = sorted(required - available)
    if missing:
        raise RuntimeError(f"Gearsystem MCP tools missing: {missing}")


def initialize(client: McpProcess) -> None:
    """Initialize the MCP stdio session and verify the required capture tools."""
    response = client.request(
        "initialize",
        {
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {"name": "SUN-PSG-PCM-001", "version": "1"},
        },
    )
    initialized = require_success(response, "initialize")
    server = initialized.get("serverInfo", {})
    if server.get("name") != "gearsystem-mcp-server" or server.get("version") != GEARSYSTEM_VERSION:
        raise RuntimeError(f"Unexpected Gearsystem identity/version: {server}")
    if initialized.get("protocolVersion") != PROTOCOL_VERSION:
        raise RuntimeError(f"Unexpected MCP protocol version: {initialized}")
    client.notify("notifications/initialized")
    require_tools(
        client,
        {
            "load_media",
            "debug_pause",
            "debug_step_frame",
            "get_psg_status",
            "start_video_recording",
            "stop_video_recording",
        },
    )


def inspect_audio_stream(avi_path: Path) -> dict[str, Any]:
    """Inspect the AVI audio stream and require the pinned PCM format."""
    ffprobe = shutil.which("ffprobe")
    if not ffprobe:
        raise RuntimeError("ffprobe is required; install FFmpeg in the capture environment")
    completed = subprocess.run(
        [
            ffprobe,
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name,sample_rate,channels,sample_fmt,bits_per_sample",
            "-of",
            "json",
            str(avi_path),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    payload = json.loads(completed.stdout)
    streams = payload.get("streams")
    if not isinstance(streams, list) or len(streams) != 1:
        raise RuntimeError(f"Expected exactly one AVI audio stream: {payload}")
    stream = streams[0]
    if stream.get("codec_name") != "pcm_s16le":
        raise RuntimeError(f"Expected PCM S16LE audio, got {stream}")
    if int(stream.get("sample_rate", 0)) != EXPECTED_SAMPLE_RATE:
        raise RuntimeError(f"Unexpected Gearsystem PCM sample rate: {stream}")
    if int(stream.get("channels", 0)) != EXPECTED_CHANNELS:
        raise RuntimeError(f"Unexpected Gearsystem PCM channel count: {stream}")
    if stream.get("sample_fmt") != "s16":
        raise RuntimeError(f"Unexpected Gearsystem PCM sample format: {stream}")
    return stream


def extract_wav(avi_path: Path, wav_path: Path) -> dict[str, int]:
    """Extract the AVI PCM stream without changing its sample rate or precision."""
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("ffmpeg is required; install FFmpeg in the capture environment")
    subprocess.run(
        [
            ffmpeg,
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            str(avi_path),
            "-map",
            "0:a:0",
            "-c:a",
            "pcm_s16le",
            "-ar",
            str(EXPECTED_SAMPLE_RATE),
            "-ac",
            str(EXPECTED_CHANNELS),
            str(wav_path),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    with wave.open(str(wav_path), "rb") as wav:
        details = {
            "sample_rate": wav.getframerate(),
            "channels": wav.getnchannels(),
            "sample_width_bytes": wav.getsampwidth(),
            "sample_frames": wav.getnframes(),
        }
        pcm_bytes = wav.readframes(wav.getnframes())
    values = [item[0] for item in struct.iter_unpack("<h", pcm_bytes)]
    if not values:
        raise RuntimeError(f"Empty PCM sample payload: {wav_path}")

    def channel_metrics(samples: list[int]) -> dict[str, Any]:
        peak = max(abs(value) for value in samples)
        return {
            "sample_values": len(samples),
            "minimum": min(samples),
            "maximum": max(samples),
            "peak_absolute": peak,
            "rms": math.sqrt(sum(value * value for value in samples) / len(samples)),
            "zero_samples": sum(value == 0 for value in samples),
            "first_nonzero_sample": next((i for i, value in enumerate(samples) if value != 0), None),
            "unique_sample_values": len(set(samples)),
        }

    details["metrics"] = {
        "interleaved": channel_metrics(values),
        "left": channel_metrics(values[0::2]),
        "right": channel_metrics(values[1::2]),
    }
    if details["sample_rate"] != EXPECTED_SAMPLE_RATE:
        raise RuntimeError(f"Unexpected WAV sample rate: {details}")
    if details["channels"] != EXPECTED_CHANNELS:
        raise RuntimeError(f"Unexpected WAV channel count: {details}")
    if details["sample_width_bytes"] != EXPECTED_SAMPLE_WIDTH:
        raise RuntimeError(f"Unexpected WAV sample width: {details}")
    if details["sample_frames"] <= 0:
        raise RuntimeError(f"Empty PCM WAV capture: {details}")
    return details


def psg_status(client: McpProcess) -> dict[str, Any]:
    """Return the full exposed PSG status for capture metadata."""
    return tool_payload(client, "get_psg_status")


def capture_fixture(
    client: McpProcess,
    output_dir: Path,
    name: str,
    rom_path: Path,
    rom_sha256: str,
    frames: int,
    expected_white_noise: bool,
    expected_attenuation: int,
    binary_sha256: str,
) -> dict[str, Any]:
    """Record a fixed number of emulator frames and preserve AVI plus extracted PCM."""
    avi_path = output_dir / f"{name}.avi"
    wav_path = output_dir / f"{name}.wav"
    metadata_path = output_dir / f"{name}.json"
    for path in (avi_path, wav_path, metadata_path):
        path.unlink(missing_ok=True)

    loaded = tool_payload(
        client,
        "load_media",
        {"file_path": str(rom_path.resolve()), "stop_at_start": True},
    )
    if loaded.get("success") is not True:
        raise RuntimeError(f"Failed to load {name} ROM: {loaded}")
    tool_payload(client, "debug_pause")

    started = False
    try:
        start = tool_payload(
            client,
            "start_video_recording",
            {
                "file_path": str(avi_path.absolute()),
                "scale": 1,
                "aspect_ratio": "screen",
                "quality": "low",
            },
        )
        started = True
        if start.get("success") is not True:
            raise RuntimeError(f"{name}: start_video_recording did not confirm success: {start}")

        stepped = tool_payload(
            client,
            "debug_step_frame",
            {"frames": frames, "mode": "sync"},
        )
        if stepped.get("success") is not True:
            raise RuntimeError(f"{name}: debug_step_frame did not confirm success: {stepped}")
    finally:
        if started:
            stopped = tool_payload(client, "stop_video_recording")
            if stopped.get("success") is not True:
                raise RuntimeError(f"{name}: stop_video_recording did not confirm success: {stopped}")

    final_status = psg_status(client)
    channels = final_status.get("channels")
    if not isinstance(channels, list) or len(channels) != 4:
        raise RuntimeError(f"Unexpected PSG channel status after capture: {final_status}")
    noise = channels[3]
    if bool(noise.get("noise_white")) != expected_white_noise:
        raise RuntimeError(f"{name}: wrong final noise mode: {noise}")
    if int(noise.get("volume_reg", -1)) != expected_attenuation:
        raise RuntimeError(f"{name}: wrong final attenuation: {noise}")
    expected_feedback = 0x9000 if expected_white_noise else 0x8000
    if int(noise.get("noise_rate", -1)) != 0:
        raise RuntimeError(f"{name}: unexpected noise divider: {noise}")
    if int(final_status.get("noise_feedback", -1)) != expected_feedback:
        raise RuntimeError(f"{name}: unexpected LFSR feedback mask: {final_status}")

    if not avi_path.is_file() or avi_path.stat().st_size <= 1024:
        raise RuntimeError(f"{name}: AVI was not created or is unexpectedly small")
    audio_stream = inspect_audio_stream(avi_path)
    wav_details = extract_wav(avi_path, wav_path)

    metadata = {
        "fixture": name,
        "output_directory": str(output_dir),
        "system_profile": "SMS1 NTSC-U",
        "emulator": "Gearsystem",
        "version": GEARSYSTEM_VERSION,
        "source_commit": GEARSYSTEM_COMMIT,
        "host_platform": platform.platform(),
        "python_version": platform.python_version(),
        "release_asset_sha256": GEARSYSTEM_RELEASE_ASSET_SHA256,
        "binary_sha256": binary_sha256,
        "rom_path": rom_path.name,
        "rom_sha256": rom_sha256,
        "capture_method": "headless MCP start_video_recording -> AVI PCM track",
        "requested_frames": frames,
        "audio_stream": audio_stream,
        "wav": wav_details,
        "settings": {
            "global_mute": False,
            "master_volume": 1.0,
            "psg_volume": 1.0,
            "ym2413_present": False,
            "sdl_audio_driver": "dummy",
            "sdl_video_driver": "dummy",
        },
        "psg_final_status": final_status,
        "artifacts": {
            "avi": {"file": avi_path.name, "size_bytes": avi_path.stat().st_size, "sha256": sha256_file(avi_path)},
            "wav": {"file": wav_path.name, "size_bytes": wav_path.stat().st_size, "sha256": sha256_file(wav_path)},
        },
        "limitations": [
            "The AVI audio track is the emulator's normal mixed output path, not a per-channel internal register trace.",
            "The capture is from a reference emulator, not physical SMS1 hardware.",
            "Blip resampling and Gearsystem audio filters remain part of this output path.",
        ],
    }
    metadata_path.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    return metadata


def main() -> int:
    """Build the shared fixtures, capture Gearsystem PCM, and write evidence metadata."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--frames", type=int, default=2)
    args = parser.parse_args()

    binary = args.binary.resolve()
    output_dir = args.output_dir.absolute()
    if not binary.is_file() or not binary.exists():
        raise SystemExit(f"Gearsystem binary not found: {binary}")
    if args.frames < 1 or args.frames > 10:
        raise SystemExit("--frames must be between 1 and 10")
    output_dir.mkdir(parents=True, exist_ok=True)
    binary_sha256 = sha256_file(binary)

    with tempfile.TemporaryDirectory(prefix="sun-gearsystem-pcm-") as temp:
        temp_dir = Path(temp)
        gear005_rom = temp_dir / "sun_gear005_white.sms"
        _, gear005_sha = make_gear005_rom(0xE4, gear005_rom)
        gear006_rom = temp_dir / "sun_gear006_unmute.sms"
        _, gear006_sha = build_gear006_rom(gear006_rom)

        client = McpProcess(binary)
        try:
            initialize(client)
            results = [
                capture_fixture(
                    client,
                    output_dir,
                    "gearsystem_gear005_white",
                    gear005_rom,
                    gear005_sha,
                    args.frames,
                    expected_white_noise=True,
                    expected_attenuation=0,
                    binary_sha256=binary_sha256,
                ),
                capture_fixture(
                    client,
                    output_dir,
                    "gearsystem_gear006_mute_unmute",
                    gear006_rom,
                    gear006_sha,
                    args.frames,
                    expected_white_noise=False,
                    expected_attenuation=0,
                    binary_sha256=binary_sha256,
                ),
            ]
        finally:
            client.close()

    summary = {
        "capture_suite": "PSG-PCM-001",
        "output_directory": str(output_dir),
        "emulator": "Gearsystem",
        "source_commit": GEARSYSTEM_COMMIT,
        "results": results,
    }
    (output_dir / "gearsystem_pcm_capture_summary.json").write_text(
        json.dumps(summary, indent=2) + "\n",
        encoding="utf-8",
    )
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
