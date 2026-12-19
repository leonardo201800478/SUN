#!/usr/bin/env python3
"""Compare software-visible SMS1 VDP readback from pinned Mesen2, ares and Gearsystem."""
from __future__ import annotations

import argparse
import json
from pathlib import Path

SCENARIOS = (
    "vram-back-to-back-readback",
    "write-status-write-readback",
    "one-byte-control-read-address",
    "one-byte-control-write-address",
    "write-then-read",
)


def read_result(root: Path, scenario: str, name: str) -> dict[str, object]:
    path = root / scenario / f"{name}-vdp.json"
    if not path.is_file():
        raise FileNotFoundError(path)
    return json.loads(path.read_text(encoding="utf-8"))


def validate_cold_starts(scenario: str, name: str, result: dict[str, object]) -> None:
    runs = result.get("runs")
    if result.get("cold_start_runs") != 3 or not isinstance(runs, list) or len(runs) != 3:
        raise RuntimeError(f"{scenario}: {name} must contain three cold-start runs")
    baseline = runs[0]
    for index, run in enumerate(runs[1:], start=2):
        if run.get("rom_sha256") != result.get("rom_sha256"):
            raise RuntimeError(f"{scenario}: {name} ROM identity changed on cold start {index}")
        if run.get("read_values_all") != baseline.get("read_values_all"):
            raise RuntimeError(f"{scenario}: {name} readback changed on cold start {index}")
        if run.get("reference") != result.get("reference"):
            raise RuntimeError(f"{scenario}: {name} binary identity changed on cold start {index}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mesen2-dir", required=True, type=Path)
    parser.add_argument("--ares-dir", required=True, type=Path)
    parser.add_argument("--gearsystem-dir", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()

    results = []
    for scenario in SCENARIOS:
        mesen = read_result(args.mesen2_dir, scenario, "mesen2")
        ares = read_result(args.ares_dir, scenario, "ares")
        gearsystem = read_result(args.gearsystem_dir, scenario, "gearsystem")
        references = (("Mesen2", mesen), ("ares", ares), ("Gearsystem", gearsystem))

        for name, reference in references:
            validate_cold_starts(scenario, name, reference)
            if reference["rom_sha256"] != mesen["rom_sha256"]:
                raise RuntimeError(f"{scenario}: references did not execute identical ROM bytes")
            if reference["manifest_events"] != mesen["manifest_events"]:
                raise RuntimeError(f"{scenario}: ROM event manifests differ")
            if name == "Mesen2" and not reference.get("binary_sha256"):
                raise RuntimeError(f"{scenario}: Mesen2 binary SHA-256 is missing")
            if name == "Gearsystem" and not reference.get("reference", {}).get("binary_sha256"):
                raise RuntimeError(f"{scenario}: Gearsystem binary SHA-256 is missing")

        if mesen.get("state_trace_structure_reproducible") is not True:
            raise RuntimeError(f"{scenario}: Mesen2 internal state trace structure is not reproducible")
        if gearsystem.get("state_trace_structure_reproducible") is not True:
            raise RuntimeError(f"{scenario}: Gearsystem VDP trace capture is unavailable or empty")

        events = mesen["manifest_events"]
        read_events = [event for event in events if event["kind"] == "IN"]
        stage_index = {event["stage"]: index for index, event in enumerate(read_events)}
        stages = mesen["expected_readback_stages"]
        expected = mesen["expected_readback"]
        selected: dict[str, list[int]] = {}
        for name, reference in references:
            if reference["expected_readback_stages"] != stages:
                raise RuntimeError(f"{scenario}: {name} readback stage selection differs")
            if reference["expected_readback"] != expected:
                raise RuntimeError(f"{scenario}: {name} expected readback metadata differs")
            values = reference["read_values_all"]
            if len(values) != len(read_events):
                raise RuntimeError(f"{scenario}: {name} read count differs from ROM manifest")
            selected[name] = [values[stage_index[stage]] for stage in stages]

        if selected["Mesen2"] != selected["ares"] or selected["Mesen2"] != selected["Gearsystem"]:
            raise RuntimeError(
                f"{scenario}: cross-reference readback differs: "
                f"Mesen2={selected['Mesen2']}, ares={selected['ares']}, "
                f"Gearsystem={selected['Gearsystem']}"
            )
        if selected["Mesen2"] != expected:
            raise RuntimeError(
                f"{scenario}: observed readback {selected['Mesen2']} differs from fixture bytes {expected}"
            )

        results.append({
            "scenario": scenario,
            "rom_sha256": mesen["rom_sha256"],
            "readback_stages": stages,
            "expected": expected,
            "mesen2": selected["Mesen2"],
            "ares": selected["ares"],
            "gearsystem": selected["Gearsystem"],
            "status": "PASS",
        })

    output = {
        "status": "PASS",
        "classification": "OBSERVATION — cross-emulator software-visible compatibility",
        "references": {
            "mesen2": f'{mesen["reference"]["version"]} / {mesen["reference"]["commit"]}',
            "ares": f'{ares["reference"]["version"]} / {ares["reference"]["commit"]}',
            "gearsystem": f'{gearsystem["reference"]["version"]} / {gearsystem["reference"]["commit"]}',
        },
        "cases": results,
        "limitations": [
            "Only the listed software-visible VRAM readback cases were exercised.",
            "The result does not identify an internal VDP acceptance edge or prove physical hardware behavior.",
            "Different internal scheduling models may be compatible when their observable results match.",
            "This workflow compares reference emulators only; it does not execute SUN V2.",
        ],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(output, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
