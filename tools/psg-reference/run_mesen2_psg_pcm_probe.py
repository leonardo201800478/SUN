#!/usr/bin/env python3
"""Run pinned Mesen2 headlessly and capture native SMS PSG PCM for SUN fixtures."""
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
from pathlib import Path

MAGIC = b"SUNPCM1\0"
MESEN2_COMMIT = "137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1"
SAMPLE_RATE = 96000
FRAMES = 18
MAX_SAMPLES = 32000


def load_builder():
    path = Path(__file__).with_name("build_sms1_psg_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_psg_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import diagnostic ROM builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def pcm_metrics(raw: bytes) -> dict[str, float | int]:
    if not raw.startswith(MAGIC) or (len(raw) - len(MAGIC)) % 2:
        raise ValueError("invalid Mesen2 PCM container")
    values = [sample[0] for sample in struct.iter_unpack("<h", raw[len(MAGIC):])]
    if not values:
        raise ValueError("Mesen2 PCM capture is empty")
    mean = statistics.fmean(values)
    centered = [value - mean for value in values]
    ac_rms = math.sqrt(sum(value * value for value in centered) / len(centered))
    transitions = sum(1 for left, right in zip(values, values[1:]) if left != right)
    crossings = sum(
        1 for left, right in zip(centered, centered[1:])
        if (left < 0 <= right) or (right < 0 <= left)
    )
    return {
        "samples": len(values),
        "peak": max(abs(value) for value in values),
        "rms": math.sqrt(sum(value * value for value in values) / len(values)),
        "mean": mean,
        "dc_removed_rms": ac_rms,
        "dc_removed_zero_crossings": crossings,
        "sample_transitions": transitions,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--scenario", choices=("tone-period", "volume-data"))
    parser.add_argument("--parameter", type=lambda value: int(value, 0), default=254)
    parser.add_argument("--frames", type=int, default=FRAMES)
    parser.add_argument("--max-samples", type=int, default=MAX_SAMPLES)
    parser.add_argument("--rom-path", type=Path)
    parser.add_argument("--manifest-path", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing executable: {binary}")
    if not 1 <= args.frames <= 1000:
        raise SystemExit("--frames must be in 1..1000")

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
    pcm_path = args.output_dir / f"mesen2-{rom_stem}.pcm"
    metadata_path = args.output_dir / f"mesen2-{rom_stem}.json"
    if pcm_path.exists():
        pcm_path.unlink()

    lua = f"""
local frames = 0
emu.addEventCallback(function()
    frames = frames + 1
    if frames >= {args.frames} then
        print("SUN_MESEN2_CAPTURE_FRAMES=" .. frames)
        emu.stop(0)
    end
end, emu.eventType.endFrame)
"""
    # Mesen2 skips its first-run GUI wizard when a portable settings file exists.
    config_path = binary.parent / "settings.json"
    if not config_path.exists():
        config_path.write_text("{}", encoding="utf-8")

    with tempfile.TemporaryDirectory(prefix="sun-mesen2-psg-") as temp:
        temp_path = Path(temp)
        rom_path = temp_path / "sms1-diagnostic.sms"
        lua_path = temp_path / "capture.lua"
        rom_path.write_bytes(rom)
        lua_path.write_text(lua, encoding="utf-8")
        env = os.environ.copy()
        env["SUN_MESEN2_PSG_PCM_FILE"] = str(pcm_path)
        env["SUN_MESEN2_PSG_PCM_MAX_SAMPLES"] = str(args.max_samples)
        command = [str(binary), "--testRunner", str(lua_path), str(rom_path)]
        completed = subprocess.run(
            command, env=env, text=True, capture_output=True, timeout=180
        )
        if completed.returncode != 0:
            raise RuntimeError(
                f"Mesen2 testRunner failed ({completed.returncode})\n"
                f"stdout:\n{completed.stdout[-6000:]}\nstderr:\n{completed.stderr[-6000:]}"
            )

    if not pcm_path.is_file():
        raise RuntimeError("Mesen2 instrumentation did not create PCM output")
    raw = pcm_path.read_bytes()
    metrics = pcm_metrics(raw)
    if metrics["dc_removed_rms"] < 1e-5 or metrics["sample_transitions"] < 100:
        raise RuntimeError(f"Mesen2 PSG signal is not demonstrably active: {metrics}")
    result = {
        "status": "PASS",
        "classification": "OBSERVATION",
        "reference": {
            "name": "Mesen2",
            "version": "2.1.1",
            "repository": "SourMesen/Mesen2",
            "commit": MESEN2_COMMIT,
        },
        "profile": "SMS NTSC diagnostic ROM; runtime is not a physical SMS1 silicon identifier",
        "rom": {"scenario": scenario, "parameter": parameter, "sha256": rom_sha256, "manifest_sha256": hashlib.sha256(args.manifest_path.read_bytes()).hexdigest() if args.manifest_path else None},
        "capture": {
            "channel": "mono average of native left/right PSG PCM",
            "sample_format": "signed int16 little-endian",
            "sample_rate_hz": SAMPLE_RATE,
            "duration_seconds": metrics["samples"] / SAMPLE_RATE,
            "frames_requested": args.frames,
            "pcm_sha256": hashlib.sha256(raw).hexdigest(),
            "path": str(pcm_path),
            **metrics,
        },
        "limitations": [
            "Native Mesen2 SMS PSG output after Blip resampling, before the shared host mixer.",
            "Mono capture is the arithmetic average of native left and right samples.",
            "Disposable instrumentation does not modify the upstream source repository.",
            "Implementation observation only; no physical hardware or analog-output claim.",
        ],
        "runner": {
            "returncode": completed.returncode,
            "stdout_tail": completed.stdout[-2000:],
            "stderr_tail": completed.stderr[-2000:],
        },
    }
    metadata_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
