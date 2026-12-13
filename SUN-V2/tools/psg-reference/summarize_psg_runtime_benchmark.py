#!/usr/bin/env python3
"""Summarize paired, fixed-frame Mesen2/GPGX throughput measurements."""
from __future__ import annotations
import argparse
import json
import statistics
from pathlib import Path


def load_runs(folder: Path, emulator: str, expected_frames: int) -> list[dict]:
    results = []
    for path in sorted(folder.glob("*/" + f"{emulator}-tone-period.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        if data.get("status") != "PASS":
            raise ValueError(f"{path}: capture status is not PASS")
        if data.get("rom", {}).get("scenario") != "tone-period":
            raise ValueError(f"{path}: wrong scenario")
        if data.get("capture", {}).get("sample_rate_hz") != 96000:
            raise ValueError(f"{path}: expected 96 kHz output")
        runtime = data.get("runtime", {})
        if runtime.get("emulated_frames") != expected_frames:
            raise ValueError(f"{path}: wrong frame count")
        if runtime.get("elapsed_seconds", 0) <= 0:
            raise ValueError(f"{path}: invalid elapsed time")
        results.append(data)
    if len(results) != 3:
        raise ValueError(f"{folder}: expected exactly 3 {emulator} runs, got {len(results)}")
    return results


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mesen2-dir", required=True, type=Path)
    parser.add_argument("--gpgx-dir", required=True, type=Path)
    parser.add_argument("--frames", type=int, default=600)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()

    mesen = load_runs(args.mesen2_dir, "mesen2", args.frames)
    gpgx = load_runs(args.gpgx_dir, "genplus-gx", args.frames)
    all_runs = mesen + gpgx
    rom_hashes = {x["rom"]["sha256"] for x in all_runs}
    if len(rom_hashes) != 1:
        raise ValueError(f"ROM SHA-256 mismatch: {sorted(rom_hashes)}")
    if any(x["reference"]["commit"] != "137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1" for x in mesen):
        raise ValueError("Mesen2 source pin mismatch")
    if any(x["reference"]["commit"] != "2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0" for x in gpgx):
        raise ValueError("Genesis Plus GX source pin mismatch")

    def summarize(items: list[dict]) -> dict:
        elapsed = [x["runtime"]["elapsed_seconds"] for x in items]
        throughput = [x["runtime"]["throughput_frames_per_second"] for x in items]
        return {
            "runs": len(items),
            "elapsed_seconds": elapsed,
            "throughput_frames_per_second": throughput,
            "median_elapsed_seconds": statistics.median(elapsed),
            "median_throughput_frames_per_second": statistics.median(throughput),
            "min_throughput_frames_per_second": min(throughput),
            "max_throughput_frames_per_second": max(throughput),
        }

    ms = summarize(mesen)
    gx = summarize(gpgx)
    ratio = gx["median_throughput_frames_per_second"] / ms["median_throughput_frames_per_second"]
    result = {
        "status": "PASS",
        "classification": "OBSERVATION",
        "host_comparison": "same GitHub Actions job and runner; both binaries executed sequentially on the same host",
        "stimulus": {
            "scenario": "tone-period",
            "parameter": 254,
            "rom_sha256": next(iter(rom_hashes)),
            "frames_per_run": args.frames,
            "sample_rate_hz": 96000,
            "repetitions_per_emulator": 3,
        },
        "Mesen2": ms,
        "Genesis Plus GX": gx,
        "relative_throughput_gpgx_over_mesen2": ratio,
        "interpretation": (
            "Throughput is complete headless emulator frames per wall-clock second, including process startup and ROM load. "
            "It is not real-time frame pacing, audio-device underrun testing, or proof of 60 FPS stability on a desktop."
        ),
        "limitations": [
            "Both emulators run the same SMS diagnostic ROM and frame count at 96 kHz audio output.",
            "SDL video/audio devices are dummy/headless; no GPU presentation, VSync, CPAL or host audio device is measured.",
            "A higher frame throughput is a performance observation, not an accuracy score.",
            "The experiment compares these pinned builds and this runner only; do not generalize to every frontend or machine.",
        ],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
