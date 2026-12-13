#!/usr/bin/env python3
"""Run the eight SUN SMS1 PSG register-sweep ROMs against one pinned emulator."""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import subprocess
import sys
from pathlib import Path

CPU_CLOCK_HZ = 3_579_545
SAMPLE_RATES = {
    "ares": 315_000_000 / (88 * 16),
    "gearsystem": 110_000,
    "mesen2": 96_000,
    "genplus-gx": 48_000,
}
RUNNERS = {
    "ares": "run_ares_psg_pcm_probe.py",
    "gearsystem": "run_gearsystem_psg_pcm_probe.py",
    "mesen2": "run_mesen2_psg_pcm_probe.py",
    "genplus-gx": "run_genplus_gx_psg_pcm_probe.py",
}
METADATA_PREFIX = {
    "ares": "ares-native-mono-",
    "gearsystem": "gearsystem-",
    "mesen2": "mesen2-",
    "genplus-gx": "genplus-gx-",
}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def expected_duration(manifest: dict) -> float:
    register = int(manifest["parameter"])
    prefix = f"register_{register}_data_"
    writes = [w for w in manifest["writes"] if str(w["stage"]).startswith(prefix)]
    if not writes:
        raise ValueError(f"register {register}: no data writes in manifest")
    hold_tstates = int(manifest["capture_policy"]["minimum_cpu_tstates_after_each_register_write"])
    final_tstate = int(writes[-1]["out_instruction_end_tstate"]) + hold_tstates
    # The 250 ms guard covers frontend startup/audio-buffer priming. It is not
    # used as an emulated-time conversion or as a timing/fidelity assertion.
    return final_tstate / CPU_CLOCK_HZ + 0.250


def load_rom_pair(rom_dir: Path, register: int) -> tuple[Path, Path, dict]:
    stem = f"sms1_psg_diag_001_register-data-sweep_{register:04d}"
    rom_path, manifest_path = rom_dir / f"{stem}.sms", rom_dir / f"{stem}.json"
    rom = rom_path.read_bytes()
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    actual = hashlib.sha256(rom).hexdigest()
    if manifest.get("scenario") != "register-data-sweep" or int(manifest.get("parameter", -1)) != register:
        raise ValueError(f"{stem}: scenario/parameter mismatch")
    if manifest.get("sha256") != actual:
        raise ValueError(f"{stem}: ROM SHA-256 does not match manifest")
    expected_path = Path(__file__).with_name("sms1_psg_register_sweep_sha256.json")
    expected = json.loads(expected_path.read_text(encoding="utf-8"))["registers"][str(register)]
    if actual != expected["rom_sha256"] or sha256(manifest_path) != expected["manifest_sha256"]:
        raise ValueError(f"{stem}: ROM/manifest do not match the pinned diagnostic corpus SHA-256 inventory")
    return rom_path, manifest_path, manifest


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--emulator", choices=tuple(RUNNERS), required=True)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--rom-dir", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--working-dir", type=Path)
    parser.add_argument("--expected-commit")
    args = parser.parse_args()

    emulator = args.emulator
    binary = args.binary.resolve()
    rom_dir = args.rom_dir.resolve()
    output_dir = args.output_dir.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing executable: {binary}")
    if emulator == "ares" and not args.working_dir:
        raise SystemExit("--working-dir is required for ares")
    if not rom_dir.is_dir():
        raise SystemExit(f"missing ROM corpus directory: {rom_dir}")

    runner = Path(__file__).with_name(RUNNERS[emulator]).resolve()
    if not runner.is_file():
        raise SystemExit(f"missing emulator runner: {runner}")
    output_dir.mkdir(parents=True, exist_ok=True)
    rate = SAMPLE_RATES[emulator]
    results = []

    for register in range(8):
        rom_path, manifest_path, manifest = load_rom_pair(rom_dir, register)
        duration = expected_duration(manifest)
        sample_count = math.ceil(rate * duration)
        # Give the frontend at least one complete capture interval plus spare
        # video frames. PCM output closes at sample_count; later frames are ignored.
        frames = min(360, max(60, math.ceil((duration + 0.25) * 60) + 6))
        case_dir = output_dir / f"register-{register}"
        case_dir.mkdir(parents=True, exist_ok=True)
        command = [
            sys.executable, str(runner),
            "--binary", str(binary),
            "--output-dir", str(case_dir),
            "--rom-path", str(rom_path),
            "--manifest-path", str(manifest_path),
            "--max-samples", str(sample_count),
        ]
        if emulator != "ares":
            command += ["--frames", str(frames)]
        else:
            command += ["--working-dir", str(args.working_dir.resolve())]
        if args.expected_commit:
            command += ["--expected-commit", args.expected_commit]
        if emulator == "gearsystem":
            command += ["--expected-commit", args.expected_commit or "7babc530c30b5bfd06f300a899e44074f8cadcbc"]

        print(f"[{emulator}] register={register} ROM={sha256(rom_path)} duration>={duration:.6f}s samples={sample_count}", flush=True)
        subprocess.run(command, check=True, timeout=900)

        metadata_path = case_dir / f"{METADATA_PREFIX[emulator]}{rom_path.stem}.json"
        metadata = json.loads(metadata_path.read_text(encoding="utf-8"))
        if metadata.get("status") != "PASS":
            raise RuntimeError(f"{emulator} register {register}: capture status is not PASS")
        if metadata.get("rom", {}).get("sha256") != sha256(rom_path):
            raise RuntimeError(f"{emulator} register {register}: capture ROM identity mismatch")
        capture = metadata.get("capture", {})
        if emulator == "ares":
            trace = metadata.get("digital_trace", {})
            expected_records = 2 * len(manifest.get("writes", []))
            if not trace.get("sha256") or int(trace.get("bytes", 0)) <= 8 or int(trace.get("record_count", -1)) != expected_records:
                raise RuntimeError(f"ares register {register}: missing or incomplete bounded write/post-write trace")
        samples = int(capture.get("samples", -1))
        sample_rate = float(capture.get("sample_rate_hz", rate))
        if samples < sample_count or samples / sample_rate + 1e-9 < duration:
            raise RuntimeError(f"{emulator} register {register}: capture shorter than ROM stimulus window")
        result = {
            "register": register,
            "rom": rom_path.name,
            "rom_sha256": sha256(rom_path),
            "manifest_sha256": sha256(manifest_path),
            "expected_stimulus_duration_seconds": duration,
            "capture_samples": samples,
            "capture_sample_rate_hz": sample_rate,
            "capture_duration_seconds": samples / sample_rate,
            "pcm_sha256": capture.get("pcm_sha256"),
            "digital_trace": metadata.get("digital_trace"),
            "metadata": str(metadata_path.relative_to(output_dir)),
            "status": "PASS",
        }
        results.append(result)

    index = {
        "schema_version": 1,
        "status": "PASS",
        "classification": "OBSERVATION",
        "emulator": emulator,
        "reference": json.loads(json.dumps(metadata.get("reference", {}))),
        "profile": "SMS NTSC-U diagnostic ROM; emulator model, not physical ASIC identification",
        "source_head": os.environ.get("SUN_SOURCE_HEAD") or os.environ.get("GITHUB_SHA"),
        "build_provenance": {
            "emulator_source_commit": os.environ.get("SUN_EMULATOR_SOURCE_COMMIT"),
            "binary_sha256": os.environ.get("SUN_EMULATOR_BINARY_SHA256"),
            "instrumentation_patch_sha256": os.environ.get("SUN_PSG_INSTRUMENTATION_PATCH_SHA256"),
            "build_toolchain": os.environ.get("SUN_BUILD_TOOLCHAIN"),
        },
        "rom_corpus": "SUN SMS1 PSG register-data-sweep, registers 0..7",
        "capture_policy": "one fresh emulator process per ROM; raw PCM preserved; no cross-pipeline amplitude or sample-phase ranking",
        "results": results,
        "limitations": [
            "PCM capture boundaries differ between emulators and are not sample-aligned.",
            "The 250 ms capture guard is frontend buffer margin, not a hardware timing claim.",
            "A passing capture proves artifact execution and signal acquisition only, not physical hardware accuracy.",
            "Ares records its native pre-resampler four-channel mono mixer; its supplementary write-state trace exposes Tone 0, Tone 2 and noise internals but not the complete Tone 1 counter/volume state. Gearsystem records the selected isolated debug channel; Mesen2 and Genesis Plus GX record their post-Blip mono downmixes.",
        ],
    }
    index_path = output_dir / "sweep-index.json"
    index_path.write_text(json.dumps(index, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(index, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
