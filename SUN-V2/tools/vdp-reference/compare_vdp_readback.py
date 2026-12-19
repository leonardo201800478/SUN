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


def cold_start_problem(name: str, result: dict[str, object]) -> str | None:
    runs = result.get("runs")
    if result.get("cold_start_runs") != 3 or not isinstance(runs, list) or len(runs) != 3:
        return f"{name}: expected three cold-start runs"
    baseline = runs[0]
    for index, run in enumerate(runs[1:], start=2):
        if run.get("rom_sha256") != result.get("rom_sha256"):
            return f"{name}: ROM identity changed on cold start {index}"
        if run.get("read_values_all") != baseline.get("read_values_all"):
            return f"{name}: readback changed on cold start {index}"
        if run.get("reference") != result.get("reference"):
            return f"{name}: binary identity changed on cold start {index}"
    return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--mesen2-dir", required=True, type=Path)
    parser.add_argument("--ares-dir", required=True, type=Path)
    parser.add_argument("--gearsystem-dir", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()

    results = []
    overall = "PASS"
    for scenario in SCENARIOS:
        mesen = read_result(args.mesen2_dir, scenario, "mesen2")
        ares = read_result(args.ares_dir, scenario, "ares")
        gearsystem = read_result(args.gearsystem_dir, scenario, "gearsystem")
        references = (("Mesen2", mesen), ("ares", ares), ("Gearsystem", gearsystem))
        issues: list[str] = []

        for name, reference in references:
            problem = cold_start_problem(name, reference)
            if problem:
                issues.append(problem)
            if reference.get("rom_sha256") != mesen.get("rom_sha256"):
                issues.append(f"{name}: ROM SHA differs from Mesen2")
            if reference.get("manifest_events") != mesen.get("manifest_events"):
                issues.append(f"{name}: ROM event manifest differs from Mesen2")
            if name in ("Mesen2", "ares") and not reference.get("binary_sha256"):
                issues.append(f"{name}: executable SHA-256 is missing")
            if name == "Gearsystem" and not reference.get("reference", {}).get("binary_sha256"):
                issues.append("Gearsystem: executable SHA-256 is missing")

        if mesen.get("state_trace_structure_reproducible") is not True:
            issues.append("Mesen2: internal state trace structure is not reproducible")
        if gearsystem.get("state_trace_structure_reproducible") is not True:
            issues.append("Gearsystem: native VDP trace capture is unavailable or empty")

        events = mesen.get("manifest_events", [])
        read_events = [event for event in events if event.get("kind") == "IN"]
        stage_index = {event["stage"]: index for index, event in enumerate(read_events)}
        stages = mesen.get("expected_readback_stages", [])
        expected = mesen.get("expected_readback", [])
        selected: dict[str, list[int]] = {}
        for name, reference in references:
            if reference.get("expected_readback_stages") != stages:
                issues.append(f"{name}: readback stage selection differs")
                continue
            if reference.get("expected_readback") != expected:
                issues.append(f"{name}: expected readback metadata differs")
                continue
            values = reference.get("read_values_all", [])
            if len(values) != len(read_events):
                issues.append(f"{name}: read count differs from ROM manifest")
                continue
            try:
                selected[name] = [values[stage_index[stage]] for stage in stages]
            except (KeyError, IndexError, TypeError):
                issues.append(f"{name}: selected readback stage is missing")

        if len(selected) != 3:
            case_status = "INCONCLUSIVE"
        elif issues:
            case_status = "INCONCLUSIVE"
        elif selected["Mesen2"] != selected["ares"] or selected["Mesen2"] != selected["Gearsystem"]:
            case_status = "DIVERGENCE"
            issues.append("pinned references returned different software-visible readback values")
        elif selected["Mesen2"] != expected:
            case_status = "DIVERGENCE"
            issues.append("all-reference readback differs from the diagnostic fixture's expected bytes")
        else:
            case_status = "PASS"

        if case_status != "PASS":
            overall = "DIVERGENCE" if case_status == "DIVERGENCE" and overall != "INCONCLUSIVE" else "INCONCLUSIVE"
        results.append({
            "scenario": scenario,
            "rom_sha256": mesen.get("rom_sha256"),
            "readback_stages": stages,
            "expected": expected,
            "mesen2": selected.get("Mesen2"),
            "ares": selected.get("ares"),
            "gearsystem": selected.get("Gearsystem"),
            "status": case_status,
            "issues": issues,
        })

    output = {
        "status": overall,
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
            "Divergence and inconclusive results are preserved in this report and require triage; they are not resolved by majority vote.",
        ],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(output, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(output, indent=2, sort_keys=True))
    return 0 if overall == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
