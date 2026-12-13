#!/usr/bin/env python3
"""Validate and collate four independent SMS1 PSG register-sweep capture artifacts."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

EMULATORS = ("ares", "gearsystem", "mesen2", "genplus-gx")
EXPECTED_COMMITS = {
    "ares": "0aafd85789215e84e1e43415c07d4c88461b7899",
    "gearsystem": "7babc530c30b5bfd06f300a899e44074f8cadcbc",
    "mesen2": "137ae7ce3bf3f539d007e2c4ef3cb3b6c97672a1",
    "genplus-gx": "2499cd3e3d1d8b7d0130d8b2825adb4cc608b2c0",
}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--capture-root", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    indexes = {}
    source_heads = set()
    for path in args.capture_root.rglob("sweep-index.json"):
        item = json.loads(path.read_text(encoding="utf-8"))
        emulator = item.get("emulator")
        if emulator in EMULATORS:
            if emulator in indexes:
                raise ValueError(f"duplicate capture index for {emulator}")
            indexes[emulator] = (path.parent, item)
    missing = sorted(set(EMULATORS) - set(indexes))
    if missing:
        raise ValueError(f"missing capture indexes: {missing}")

    if len(source_heads) != 1:
        raise ValueError(f"emulator artifacts were built from different SUN HEADs: {sorted(source_heads)}")

    by_register = {}
    for emulator in EMULATORS:
        base, index = indexes[emulator]
        if index.get("status") != "PASS" or len(index.get("results", [])) != 8:
            raise ValueError(f"{emulator}: incomplete capture index")
        reference = index.get("reference", {})
        provenance = index.get("build_provenance", {})
        if reference.get("commit") != EXPECTED_COMMITS[emulator]:
            raise ValueError(f"{emulator}: emulator source pin mismatch")
        if provenance.get("emulator_source_commit") != EXPECTED_COMMITS[emulator]:
            raise ValueError(f"{emulator}: build provenance source commit mismatch")
        if not provenance.get("binary_sha256") or not provenance.get("instrumentation_patch_sha256"):
            raise ValueError(f"{emulator}: missing binary/instrumentation provenance hashes")
        if not index.get("source_head"):
            raise ValueError(f"{emulator}: missing exact SUN source HEAD")
        source_heads.add(index["source_head"])
        for item in index["results"]:
            register = int(item["register"])
            metadata_path = base / item["metadata"]
            metadata = json.loads(metadata_path.read_text(encoding="utf-8"))
            if metadata.get("status") != "PASS":
                raise ValueError(f"{emulator} register {register}: metadata status not PASS")
            if metadata.get("rom", {}).get("sha256") != item["rom_sha256"]:
                raise ValueError(f"{emulator} register {register}: metadata ROM SHA mismatch")
            pcm_hash = metadata.get("capture", {}).get("pcm_sha256")
            if not pcm_hash or pcm_hash != item.get("pcm_sha256"):
                raise ValueError(f"{emulator} register {register}: PCM hash mismatch")
            pcm_candidates = [p for p in (base / f"register-{register}").glob("*.pcm") if sha256(p) == pcm_hash]
            if not pcm_candidates:
                raise ValueError(f"{emulator} register {register}: raw PCM not present or hash mismatch")
            digital = metadata.get("digital_trace")
            if digital and digital.get("sha256"):
                traces = [p for p in (base / f"register-{register}").glob("*.bin") if sha256(p) == digital["sha256"]]
                if not traces:
                    raise ValueError(f"{emulator} register {register}: raw digital trace missing or hash mismatch")
            by_register.setdefault(register, {})[emulator] = {
                "status": "PASS",
                "rom_sha256": item["rom_sha256"],
                "manifest_sha256": item["manifest_sha256"],
                "pcm_sha256": pcm_hash,
                "samples": item["capture_samples"],
                "sample_rate_hz": item["capture_sample_rate_hz"],
                "duration_seconds": item["capture_duration_seconds"],
                "capture_channel": metadata.get("capture", {}).get("channel"),
                "signal_quality": metadata.get("capture", {}).get("signal_quality", {
                    key: metadata.get("capture", {}).get(key)
                    for key in ("dc_removed_rms", "dc_removed_zero_crossings", "sample_transitions", "peak", "rms", "mean")
                    if key in metadata.get("capture", {})
                }),
                "digital_trace_sha256": digital.get("sha256") if digital else None,
            }

    result = {
        "schema_version": 1,
        "status": "PASS",
        "classification": "CROSS-IMPLEMENTATION OBSERVATION",
        "direct_waveform_comparison": "NOT PERFORMED",
        "cross_pipeline_amplitude_ranking": "NOT VALID",
        "emulators": list(EMULATORS),
        "sun_source_head": next(iter(source_heads)),
        "registers": {},
        "interpretation": [
            "All four captures must use byte-identical ROM and manifest inputs per register.",
            "Raw PCM and ares write-state traces are preserved and hash-verified.",
            "Sample rates, gain, downmix, resampler and capture boundaries differ; raw RMS/peak values must not be used to rank emulator accuracy.",
            "This collator validates provenance and completeness only; it does not infer physical SMS1 behavior.",
        ],
    }
    for register in range(8):
        rows = by_register.get(register, {})
        if set(rows) != set(EMULATORS):
            raise ValueError(f"register {register}: incomplete emulator matrix")
        rom_hashes = {row["rom_sha256"] for row in rows.values()}
        manifest_hashes = {row["manifest_sha256"] for row in rows.values()}
        if len(rom_hashes) != 1 or len(manifest_hashes) != 1:
            raise ValueError(f"register {register}: emulator stimuli are not byte-identical")
        result["registers"][str(register)] = {
            "rom_sha256": next(iter(rom_hashes)),
            "manifest_sha256": next(iter(manifest_hashes)),
            "emulators": rows,
        }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
