#!/usr/bin/env python3
"""Compare software-visible VDP readback bytes from pinned Mesen2 and ares."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

SCENARIOS = ("vram-back-to-back-readback", "write-status-write-readback", "one-byte-control-read-address", "one-byte-control-write-address", "write-then-read")


def read_result(root: Path, scenario: str, name: str) -> dict[str, object]:
    path = root / scenario / f"{name}-vdp.json"
    if not path.is_file():
        raise FileNotFoundError(path)
    return json.loads(path.read_text(encoding="utf-8"))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mesen2-dir", required=True, type=Path)
    parser.add_argument("--ares-dir", required=True, type=Path)
    parser.add_argument("--mame-dir", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()

    results = []
    for scenario in SCENARIOS:
        mesen = read_result(args.mesen2_dir, scenario, "mesen2")
        ares = read_result(args.ares_dir, scenario, "ares")
        mame = read_result(args.mame_dir, scenario, "mame")
        if mesen["rom_sha256"] != ares["rom_sha256"] or mesen["rom_sha256"] != mame["rom_sha256"]:
            raise RuntimeError(f"{scenario}: references did not execute identical ROM bytes")
        if mesen["manifest_events"] != ares["manifest_events"] or mesen["manifest_events"] != mame["manifest_events"]:
            raise RuntimeError(f"{scenario}: ROM event manifests differ")
        if mesen["cold_start_runs"] != 3 or ares["cold_start_runs"] != 3 or mame["cold_start_runs"] != 3:
            raise RuntimeError(f"{scenario}: expected three cold starts per reference")
        if mesen.get("state_trace_structure_reproducible") is not True:
            raise RuntimeError(f"{scenario}: Mesen2 internal state trace structure is not reproducible")
        if mame.get("state_trace_structure_reproducible") is not True:
            raise RuntimeError(f"{scenario}: MAME internal state trace structure is not reproducible")
        if not mesen.get("binary_sha256") or not mame.get("binary_sha256"):
            raise RuntimeError(f"{scenario}: missing instrumented executable SHA-256")
        for reference_name, reference in (("Mesen2", mesen), ("ares", ares), ("MAME", mame)):
            baseline_run = reference["runs"][0]
            for run_index, current_run in enumerate(reference["runs"][1:], start=2):
                if current_run["reference"] != baseline_run["reference"]:
                    raise RuntimeError(f"{scenario}: {reference_name} revision changed on cold start {run_index}")
                if current_run["read_values_all"] != baseline_run["read_values_all"]:
                    raise RuntimeError(f"{scenario}: {reference_name} readback changed on cold start {run_index}")
        events = mesen["manifest_events"]
        read_events = [event for event in events if event["kind"] == "IN"]
        mesen_values = mesen["read_values_all"]
        ares_values = ares["read_values_all"]
        mame_values = mame["read_values_all"]
        if len(mesen_values) != len(read_events) or len(ares_values) != len(read_events) or len(mame_values) != len(read_events):
            raise RuntimeError(f"{scenario}: read count differs from ROM manifest")
        stage_index = {event["stage"]: index for index, event in enumerate(read_events)}
        stages = mesen["expected_readback_stages"]
        if stages != ares["expected_readback_stages"]:
            raise RuntimeError(f"{scenario}: readback stage selection differs")
        mesen_selected = [mesen_values[stage_index[stage]] for stage in stages]
        ares_selected = [ares_values[stage_index[stage]] for stage in stages]
        mame_selected = [mame_values[stage_index[stage]] for stage in stages]
        expected = mesen["expected_readback"]
        if expected != ares["expected_readback"]:
            raise RuntimeError(f"{scenario}: expected readback metadata differs")
        if mesen_selected != ares_selected or mesen_selected != mame_selected:
            raise RuntimeError(
                f"{scenario}: cross-reference readback differs: "
                f"Mesen2={mesen_selected}, ares={ares_selected}, MAME={mame_selected}"
            )
        if mesen_selected != expected:
            raise RuntimeError(
                f"{scenario}: observed readback {mesen_selected} differs from fixture bytes {expected}"
            )
        results.append({
            "scenario": scenario,
            "rom_sha256": mesen["rom_sha256"],
            "readback_stages": stages,
            "expected": expected,
            "mesen2": mesen_selected,
            "ares": ares_selected,
            "mame": mame_selected,
            "status": "PASS",
        })

    output = {
        "status": "PASS",
        "classification": "OBSERVATION — cross-emulator software-visible compatibility",
        "references": {
            "mesen2": f'{mesen["reference"]["version"]} / {mesen["reference"]["commit"]}',
            "ares": f'{ares["reference"]["version"]} / {ares["reference"]["commit"]}',
            "mame": f'{mame["reference"]["version"]} / {mame["reference"]["commit"]}',
        },
        "cases": results,
        "limitations": [
            "Only the listed software-visible VRAM readback cases were exercised.",
            "The result does not identify an internal VDP acceptance edge or prove physical hardware behavior.",
            "Different internal scheduling models may be compatible when their observable results match.",
        ],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(output, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
