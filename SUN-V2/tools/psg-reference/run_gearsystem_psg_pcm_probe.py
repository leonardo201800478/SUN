#!/usr/bin/env python3
"""Capture Gearsystem PSG PCM directly from Audio::EndFrame in a disposable build."""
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
from pathlib import Path
from typing import Any

from gearsystem_mcp_smoke import McpProcess, PROTOCOL_VERSION, require_success, tool_payload
from gearsystem_noise_sequence_probe import make_rom as make_gear005_rom
from gearsystem_unmute_sequence_probe import build_rom as build_gear006_rom

GEARSYSTEM_VERSION = "3.9.27"
GEARSYSTEM_COMMIT = "7babc530c30b5bfd06f300a899e44074f8cadcbc"
PCM_MAGIC = b"GSPCM1\0\0"
PCM_HEADER = struct.Struct("<8sIIIIIffQ")
PCM_SAMPLE_FORMAT_S16LE = 1
EXPECTED_SAMPLE_RATE = 44100
EXPECTED_CHANNELS = 2
DEFAULT_SAMPLE_VALUES = 4096


def sha256_file(path: Path) -> str:
    """Return the SHA-256 digest of a file using bounded memory."""
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def initialize(client: McpProcess) -> dict[str, Any]:
    """Initialize the pinned Gearsystem MCP server and verify its capture controls."""
    response = require_success(
        client.request(
            "initialize",
            {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "SUN-GEAR-PCM-001", "version": "1"},
            },
        ),
        "initialize",
    )
    server = response.get("serverInfo", {})
    if server.get("name") != "gearsystem-mcp-server":
        raise RuntimeError(f"Unexpected Gearsystem MCP server identity: {server}")
    version = str(server.get("version", ""))
    if not (version.startswith(GEARSYSTEM_VERSION) or version.startswith(GEARSYSTEM_COMMIT[:7])):
        raise RuntimeError(f"Unexpected Gearsystem build version: {server}")
    if response.get("protocolVersion") != PROTOCOL_VERSION:
        raise RuntimeError(f"Unexpected MCP protocol version: {response}")
    client.notify("notifications/initialized")

    tools_response = require_success(client.request("tools/list"), "tools/list")
    tools = tools_response.get("tools")
    available = {
        item.get("name")
        for item in tools
        if isinstance(item, dict) and isinstance(item.get("name"), str)
    } if isinstance(tools, list) else set()
    required = {"load_media", "debug_pause", "debug_step_frame", "get_psg_status"}
    missing = sorted(required - available)
    if missing:
        raise RuntimeError(f"Gearsystem MCP tools missing: {missing}")
    return server


def parse_pcm(path: Path, expected_values: int) -> tuple[dict[str, Any], bytes, list[int]]:
    """Validate the GSPCM1 header and decode signed 16-bit little-endian samples."""
    raw = path.read_bytes()
    if len(raw) < PCM_HEADER.size:
        raise RuntimeError(f"truncated GSPCM1 PCM header: {path}")
    (
        magic,
        version,
        sample_rate,
        channels,
        sample_format,
        flags,
        master_volume,
        psg_volume,
        sample_values,
    ) = PCM_HEADER.unpack_from(raw)
    if magic != PCM_MAGIC or version != 1:
        raise RuntimeError(f"invalid GSPCM1 header: magic={magic!r}, version={version}")
    if sample_rate != EXPECTED_SAMPLE_RATE or channels != EXPECTED_CHANNELS:
        raise RuntimeError(f"unexpected Gearsystem PCM rate/channels: {sample_rate}/{channels}")
    if sample_format != PCM_SAMPLE_FORMAT_S16LE:
        raise RuntimeError(f"unsupported Gearsystem PCM format: {sample_format}")
    if sample_values != expected_values or sample_values % channels:
        raise RuntimeError(f"PCM sample-value count mismatch: {sample_values} != {expected_values}")
    expected_size = PCM_HEADER.size + sample_values * 2
    if len(raw) != expected_size:
        raise RuntimeError(f"PCM file size mismatch: {len(raw)} != {expected_size}")

    payload = raw[PCM_HEADER.size:]
    samples = [item[0] for item in struct.iter_unpack("<h", payload)]
    if len(samples) != sample_values:
        raise RuntimeError("PCM payload count does not match header")
    metadata = {
        "sample_rate_hz": sample_rate,
        "channels": channels,
        "sample_format": "signed 16-bit little-endian",
        "sample_values": sample_values,
        "sample_frames": sample_values // channels,
        "duration_seconds": (sample_values // channels) / sample_rate,
        "global_muted": bool(flags & 1),
        "psg_enabled": bool(flags & 2),
        "ym2413_output_enabled": bool(flags & 4),
        "master_volume": master_volume,
        "psg_volume": psg_volume,
    }
    return metadata, payload, samples


def channel_metrics(samples: list[int]) -> dict[str, Any]:
    """Calculate deterministic amplitude and sparsity metrics for one channel."""
    if not samples:
        raise ValueError("cannot summarize an empty channel")
    return {
        "sample_values": len(samples),
        "minimum": min(samples),
        "maximum": max(samples),
        "peak_absolute": max(abs(value) for value in samples),
        "rms": math.sqrt(sum(value * value for value in samples) / len(samples)),
        "zero_samples": sum(value == 0 for value in samples),
        "first_nonzero_sample": next((i for i, value in enumerate(samples) if value != 0), None),
        "unique_sample_values": len(set(samples)),
    }


def pcm_metrics(samples: list[int]) -> dict[str, Any]:
    """Summarize interleaved stereo PCM and each channel independently."""
    return {
        "interleaved": channel_metrics(samples),
        "left": channel_metrics(samples[0::2]),
        "right": channel_metrics(samples[1::2]),
    }


def convert_to_wav(raw_path: Path, wav_path: Path) -> dict[str, Any]:
    """Wrap the raw S16LE stereo samples in a WAV container without resampling."""
    ffmpeg = shutil.which("ffmpeg")
    ffprobe = shutil.which("ffprobe")
    if not ffmpeg or not ffprobe:
        raise RuntimeError("ffmpeg and ffprobe are required")
    subprocess.run(
        [
            ffmpeg,
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "s16le",
            "-ar",
            str(EXPECTED_SAMPLE_RATE),
            "-ac",
            str(EXPECTED_CHANNELS),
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
        raise RuntimeError(f"expected one WAV stream: {streams}")
    stream = streams[0]
    if (
        stream.get("codec_name") != "pcm_s16le"
        or int(stream.get("sample_rate", 0)) != EXPECTED_SAMPLE_RATE
        or int(stream.get("channels", 0)) != EXPECTED_CHANNELS
        or stream.get("sample_fmt") != "s16"
    ):
        raise RuntimeError(f"unexpected Gearsystem WAV format: {stream}")
    return stream


def read_psg_status(client: McpProcess) -> dict[str, Any]:
    """Read the exposed PSG status after the fixture has executed."""
    return tool_payload(client, "get_psg_status")


def run_fixture(
    binary: Path,
    output_dir: Path,
    fixture: str,
    rom_path: Path,
    rom_sha256: str,
    expected_white_noise: bool,
    expected_feedback: int,
    expected_values: int,
) -> dict[str, Any]:
    """Run the ROM and capture the core's post-Blip PSG samples from Audio::EndFrame."""
    pcm_path = output_dir / f"gearsystem_{fixture}.gspcm"
    raw_path = output_dir / f"gearsystem_{fixture}.s16le"
    wav_path = output_dir / f"gearsystem_{fixture}.wav"
    metadata_path = output_dir / f"gearsystem_{fixture}.json"
    for path in (pcm_path, raw_path, wav_path, metadata_path):
        path.unlink(missing_ok=True)

    old_file = os.environ.get("SUN_GEAR_PCM_FILE")
    old_values = os.environ.get("SUN_GEAR_PCM_MAX_VALUES")
    os.environ["SUN_GEAR_PCM_FILE"] = str(pcm_path.absolute())
    os.environ["SUN_GEAR_PCM_MAX_VALUES"] = str(expected_values)
    client = McpProcess(binary)
    try:
        server = initialize(client)
        loaded = tool_payload(
            client,
            "load_media",
            {"file_path": str(rom_path.absolute()), "stop_at_start": True},
        )
        if loaded.get("success") is not True:
            raise RuntimeError(f"{fixture}: failed to load ROM: {loaded}")
        tool_payload(client, "debug_pause")

        complete = False
        for _ in range(6):
            stepped = tool_payload(
                client,
                "debug_step_frame",
                {"frames": 2, "mode": "sync"},
            )
            if stepped.get("success") is not True:
                raise RuntimeError(f"{fixture}: debug_step_frame failed: {stepped}")
            if pcm_path.is_file() and pcm_path.stat().st_size >= PCM_HEADER.size:
                fields = PCM_HEADER.unpack_from(pcm_path.read_bytes())
                if fields[8] == expected_values:
                    complete = True
                    break
        if not complete:
            raise RuntimeError(
                f"{fixture}: PCM capture incomplete; "
                f"file_size={pcm_path.stat().st_size if pcm_path.exists() else 0}"
            )

        final_status = read_psg_status(client)
    finally:
        client.close()
        if old_file is None:
            os.environ.pop("SUN_GEAR_PCM_FILE", None)
        else:
            os.environ["SUN_GEAR_PCM_FILE"] = old_file
        if old_values is None:
            os.environ.pop("SUN_GEAR_PCM_MAX_VALUES", None)
        else:
            os.environ["SUN_GEAR_PCM_MAX_VALUES"] = old_values

    channels = final_status.get("channels")
    if not isinstance(channels, list) or len(channels) != 4:
        raise RuntimeError(f"{fixture}: invalid final PSG status: {final_status}")
    noise = channels[3]
    if bool(noise.get("noise_white")) != expected_white_noise:
        raise RuntimeError(f"{fixture}: wrong final noise mode: {noise}")
    if int(noise.get("noise_rate", -1)) != 0:
        raise RuntimeError(f"{fixture}: wrong final noise divider: {noise}")
    if int(noise.get("volume_reg", -1)) != 0:
        raise RuntimeError(f"{fixture}: wrong final noise attenuation: {noise}")
    if int(final_status.get("noise_feedback", -1)) != expected_feedback:
        raise RuntimeError(f"{fixture}: wrong final feedback mask: {final_status}")

    pcm_metadata, payload, samples = parse_pcm(pcm_path, expected_values)
    if pcm_metadata["global_muted"] or not pcm_metadata["psg_enabled"] or pcm_metadata["ym2413_output_enabled"]:
        raise RuntimeError(f"{fixture}: invalid capture mixer flags: {pcm_metadata}")
    if pcm_metadata["master_volume"] != 1.0 or pcm_metadata["psg_volume"] != 1.0:
        raise RuntimeError(f"{fixture}: unexpected capture gain: {pcm_metadata}")
    metrics = pcm_metrics(samples)
    if metrics["interleaved"]["peak_absolute"] == 0 or metrics["interleaved"]["unique_sample_values"] <= 1:
        raise RuntimeError(f"{fixture}: captured PCM is silent/constant: {metrics}")

    raw_path.write_bytes(payload)
    wav_stream = convert_to_wav(raw_path, wav_path)
    metadata = {
        "fixture": fixture,
        "output_directory": str(output_dir),
        "system_profile": "SMS1 NTSC-U",
        "emulator": "Gearsystem",
        "version": GEARSYSTEM_VERSION,
        "source_commit": GEARSYSTEM_COMMIT,
        "server_info": server,
        "binary_sha256": sha256_file(binary),
        "host_platform": platform.platform(),
        "python_version": platform.python_version(),
        "rom_path": rom_path.name,
        "rom_sha256": rom_sha256,
        "capture_method": "Audio::EndFrame after Stereo_Buffer::read_samples; independent of SDL audio callback",
        "audio_tap": "m_pSampleBuffer: PSG mixed stereo PCM after Blip resampling, before host mute/gain/FM mix",
        "pcm": pcm_metadata,
        "pcm_metrics": metrics,
        "wav_stream": wav_stream,
        "psg_final_status": final_status,
        "artifacts": {
            "pcm": {"file": pcm_path.name, "size_bytes": pcm_path.stat().st_size, "sha256": sha256_file(pcm_path)},
            "raw_s16le": {"file": raw_path.name, "size_bytes": raw_path.stat().st_size, "sha256": sha256_file(raw_path)},
            "wav": {"file": wav_path.name, "size_bytes": wav_path.stat().st_size, "sha256": sha256_file(wav_path)},
        },
        "limitations": [
            "The tap captures the Gearsystem PSG stereo buffer after Blip resampling, not physical SMS1 output.",
            "The tap is before host mute/master/PSG gain and FM mixing; metadata records those settings.",
            "The test profile has PSG enabled, master/PSG gain 1.0, global mute off and YM2413 output disabled.",
        ],
    }
    metadata_path.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    return metadata


def main() -> int:
    """Capture GEAR-005 white and GEAR-006 mute/unmute from the pinned source build."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--sample-values", type=int, default=DEFAULT_SAMPLE_VALUES)
    args = parser.parse_args()

    binary = args.binary.absolute()
    output_dir = args.output_dir.absolute()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"Gearsystem binary missing or not executable: {binary}")
    if args.sample_values < 1024 or args.sample_values % 2:
        raise SystemExit("--sample-values must be even and at least 1024")
    output_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="sun-gearsystem-psg-pcm-") as temp:
        temp_dir = Path(temp)
        gear005_rom = temp_dir / "sun_gear005_white.sms"
        _, gear005_sha = make_gear005_rom(0xE4, gear005_rom)
        gear006_rom = temp_dir / "sun_gear006_mute_unmute.sms"
        _, gear006_sha = build_gear006_rom(gear006_rom)

        results = [
            run_fixture(
                binary,
                output_dir,
                "gear005_white",
                gear005_rom,
                gear005_sha,
                expected_white_noise=True,
                expected_feedback=0x9000,
                expected_values=args.sample_values,
            ),
            run_fixture(
                binary,
                output_dir,
                "gear006_mute_unmute",
                gear006_rom,
                gear006_sha,
                expected_white_noise=False,
                expected_feedback=0x8000,
                expected_values=args.sample_values,
            ),
        ]

    summary = {
        "capture_suite": "PSG-PCM-001",
        "output_directory": str(output_dir),
        "emulator": "Gearsystem",
        "source_commit": GEARSYSTEM_COMMIT,
        "results": results,
    }
    (output_dir / "gearsystem_source_pcm_summary.json").write_text(
        json.dumps(summary, indent=2) + "\n",
        encoding="utf-8",
    )
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
