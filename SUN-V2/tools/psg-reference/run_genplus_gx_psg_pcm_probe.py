#!/usr/bin/env python3
"""Run pinned Genesis Plus GX SDL2 headlessly and capture SMS PSG PCM."""
from __future__ import annotations
import argparse
import hashlib
import importlib.util
import json
import math
import os
import statistics
import struct
import subprocess
import tempfile
import time
from pathlib import Path

MAGIC = b"SUNPCM1\0"
GPGX_COMMIT = "2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0"
SAMPLE_RATE = 48000
MAX_SAMPLES = 32000


def load_builder():
    path = Path(__file__).with_name("build_sms1_psg_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_psg_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import diagnostic ROM builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def metrics(raw: bytes) -> dict:
    if not raw.startswith(MAGIC) or (len(raw) - len(MAGIC)) % 2:
        raise ValueError("invalid GPGX PCM container")
    values = [v[0] for v in struct.iter_unpack("<h", raw[len(MAGIC):])]
    if not values:
        raise ValueError("GPGX PCM capture is empty")
    mean = statistics.fmean(values)
    centered = [v - mean for v in values]
    return {
        "samples": len(values),
        "peak": max(abs(v) for v in values),
        "rms": math.sqrt(sum(v * v for v in values) / len(values)),
        "mean": mean,
        "dc_removed_rms": math.sqrt(sum(v * v for v in centered) / len(centered)),
        "dc_removed_zero_crossings": sum(
            1 for a, b in zip(centered, centered[1:])
            if (a < 0 <= b) or (b < 0 <= a)
        ),
        "sample_transitions": sum(1 for a, b in zip(values, values[1:]) if a != b),
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--scenario", choices=("tone-period", "volume-data"))
    parser.add_argument("--parameter", type=lambda value: int(value, 0), default=254)
    parser.add_argument("--frames", type=int, default=18)
    parser.add_argument("--max-samples", type=int, default=MAX_SAMPLES)
    parser.add_argument("--rom-path", type=Path)
    parser.add_argument("--manifest-path", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing executable: {binary}")
    if not 1 <= args.frames <= 10000:
        raise SystemExit("--frames must be in 1..10000")

    builder = load_builder()
    if bool(args.rom_path) != bool(args.manifest_path): raise SystemExit("--rom-path and --manifest-path must be supplied together")
    if args.rom_path:
        rom = args.rom_path.read_bytes(); manifest = json.loads(args.manifest_path.read_text(encoding="utf-8"))
        builder.validate_artifacts(rom, manifest)
    else:
        if not args.scenario: raise SystemExit("--scenario is required when no ROM path is supplied")
        parameter = args.parameter if args.scenario == "tone-period" else None
        rom, manifest = builder.build_scenario(args.scenario, parameter); builder.validate_artifacts(rom, manifest)
    rom_sha256 = hashlib.sha256(rom).hexdigest()
    if manifest.get("sha256") != rom_sha256: raise RuntimeError("ROM SHA-256 does not match manifest")
    scenario = manifest.get("scenario"); parameter = manifest.get("parameter")
    rom_stem = args.rom_path.stem if args.rom_path else f"{scenario}-{parameter}"
    if not 1024 <= args.max_samples <= 1_000_000: raise SystemExit("--max-samples must be in 1024..1000000")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    pcm_path = args.output_dir / f"genplus-gx-{rom_stem}.pcm"
    metadata_path = args.output_dir / f"genplus-gx-{rom_stem}.json"

    with tempfile.TemporaryDirectory(prefix="sun-gpgx-psg-") as temp:
        rom_path = Path(temp) / "sms1-diagnostic.sms"
        rom_path.write_bytes(rom)
        env = os.environ.copy()
        env["SDL_VIDEODRIVER"] = "dummy"
        env["SDL_AUDIODRIVER"] = "dummy"
        env["SUN_GPGX_MAX_FRAMES"] = str(args.frames)
        env["SUN_GPGX_PCM_FILE"] = str(pcm_path)
        env["SUN_GPGX_PCM_MAX_SAMPLES"] = str(args.max_samples)
        start = time.perf_counter()
        completed = subprocess.run(
            [str(binary), str(rom_path)],
            cwd=temp,
            env=env,
            text=True,
            capture_output=True,
            timeout=120,
        )
        elapsed = time.perf_counter() - start

    if completed.returncode != 0:
        raise RuntimeError(
            f"GPGX SDL2 runner failed ({completed.returncode})\n"
            f"stdout:\n{completed.stdout[-4000:]}\nstderr:\n{completed.stderr[-4000:]}"
        )
    marker = f"SUN_GPGX_FRAMES={args.frames}"
    if marker not in completed.stderr:
        raise RuntimeError(f"GPGX did not confirm requested frame count; stderr={completed.stderr[-2000:]}")
    if not pcm_path.is_file():
        raise RuntimeError("GPGX instrumentation did not create PCM output")
    raw = pcm_path.read_bytes()
    signal = metrics(raw)
    if signal["dc_removed_rms"] < 1e-5 or signal["sample_transitions"] < 100:
        raise RuntimeError(f"GPGX PSG signal is not demonstrably active: {signal}")

    result = {
        "status": "PASS",
        "classification": "OBSERVATION",
        "reference": {
            "name": "Genesis Plus GX",
            "version": "pinned SDL2 source",
            "repository": "ekeeke/Genesis-Plus-GX",
            "commit": GPGX_COMMIT,
        },
        "profile": "SMS NTSC diagnostic ROM; YM2413 forced off; no physical SMS1 identification",
        "rom": {"scenario": scenario, "parameter": parameter, "sha256": rom_sha256, "manifest_sha256": hashlib.sha256(args.manifest_path.read_bytes()).hexdigest() if args.manifest_path else None},
        "capture": {
            "channel": "mono arithmetic average of native stereo Blip output",
            "boundary": "after blip_read_samples, before optional low-pass/EQ/mono processing",
            "sample_format": "signed int16 little-endian",
            "sample_rate_hz": SAMPLE_RATE,
            "duration_seconds": signal["samples"] / SAMPLE_RATE,
            "frames_executed": args.frames,
            "pcm_sha256": hashlib.sha256(raw).hexdigest(),
            **signal,
        },
        "runtime": {
            "elapsed_seconds": elapsed,
            "emulated_frames": args.frames,
            "throughput_frames_per_second": args.frames / elapsed,
            "measurement_scope": "headless SDL2 process wall time including startup and ROM load; not real-time frame pacing",
        },
        "runner": {
            "returncode": completed.returncode,
            "stdout_tail": completed.stdout[-1500:],
            "stderr_tail": completed.stderr[-1500:],
        },
        "limitations": [
            "PSG-only run; YM2413 explicitly disabled and host audio filters disabled.",
            "PCM is captured after GPGX Blip resampling at the SDL frontend's 48 kHz rate.",
            "Metrics are implementation observations; no hardware or analog-output verdict.",
            "Throughput includes process startup and is not directly comparable across different CI hosts.",
        ],
    }
    metadata_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
