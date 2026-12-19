#!/usr/bin/env python3
"""Run the SUN VDP readback fixtures on pinned ares v148 and capture VDP I/O."""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import signal
import subprocess
import tempfile
import time
from pathlib import Path

ARES_COMMIT = "0aafd85789215e84e1e43415c07d4c88461b7899"
SCENARIOS = ("vram-back-to-back-readback", "write-status-write-readback", "one-byte-control-read-address", "one-byte-control-write-address", "write-then-read")


def load_builder():
    path = Path(__file__).with_name("build_sms1_vdp_diag.py")
    spec = importlib.util.spec_from_file_location("sms1_vdp_diag", path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot import SMS1 VDP diagnostic builder")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def terminate_group(process: subprocess.Popen) -> None:
    if process.poll() is not None:
        return
    os.killpg(process.pid, signal.SIGTERM)
    try:
        process.wait(timeout=8)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(timeout=5)


def run_scenario_once(binary: Path, working_dir: Path, output_dir: Path, builder, scenario: str, run_index: int) -> dict[str, object]:
    rom, manifest = builder.build_scenario(scenario)
    builder.validate_artifacts(rom, manifest)
    rom_sha = hashlib.sha256(rom).hexdigest()
    expected_count = int(manifest["io_event_count"])
    scenario_dir = output_dir / scenario / f"run-{run_index}"
    scenario_dir.mkdir(parents=True, exist_ok=True)
    result_path = scenario_dir / "ares-vdp.json"

    with tempfile.TemporaryDirectory(prefix="sun-ares-vdp-") as temp:
        temp_dir = Path(temp)
        home = temp_dir / "home"
        home.mkdir()
        rom_path = temp_dir / f"{scenario}.sms"
        trace_path = temp_dir / "ares-vdp-io.csv"
        runtime_log = temp_dir / "ares-runtime.log"
        rom_path.write_bytes(rom)
        env = os.environ.copy()
        env["HOME"] = str(home)
        env["SUN_VDP_IO_TRACE_FILE"] = str(trace_path)
        env["QT_QPA_PLATFORM"] = "xcb"
        command = [
            "xvfb-run", "-a", str(binary),
            "--kiosk",
            "--system", "Master System",
            "--no-file-prompt",
            "--setting", "Video/Driver=None",
            "--setting", "Audio/Driver=None",
            "--setting", "Input/Driver=None",
            str(rom_path),
        ]
        with runtime_log.open("w", encoding="utf-8") as log:
            process = subprocess.Popen(
                command, cwd=working_dir, env=env, text=True,
                stdout=log, stderr=subprocess.STDOUT, start_new_session=True,
            )
            deadline = time.monotonic() + 90
            observed_count = 0
            while time.monotonic() < deadline:
                if trace_path.is_file():
                    lines = trace_path.read_text(encoding="utf-8", errors="replace").splitlines()
                    observed_count = max(0, len(lines) - 1)
                    if observed_count >= expected_count:
                        break
                if process.poll() is not None:
                    break
                time.sleep(0.05)
            complete = trace_path.is_file() and observed_count >= expected_count
            terminate_group(process)
            runtime_exit_code = process.returncode
            runtime_output = runtime_log.read_text(encoding="utf-8", errors="replace")

        if not complete:
            raise RuntimeError(
                f"ares {scenario}: expected {expected_count} VDP I/O events, observed {observed_count}; "
                f"exit={runtime_exit_code}; output tail:\\n{runtime_output[-6000:]}"
            )
        lines = trace_path.read_text(encoding="utf-8").splitlines()
        if not lines or lines[0] != "kind,address,value":
            raise RuntimeError(f"ares {scenario}: invalid VDP trace header")
        trace = []
        for line in lines[1:]:
            fields = line.split(",")
            if len(fields) != 3:
                raise RuntimeError(f"ares {scenario}: malformed trace row {line!r}")
            trace.append({
                "kind": fields[0],
                "address": int(fields[1], 16),
                "value": int(fields[2], 16),
            })

    if len(trace) != expected_count:
        raise RuntimeError(f"ares {scenario}: expected {expected_count} trace rows, got {len(trace)}")
    expected_events = manifest["events"]
    for index, (actual, expected) in enumerate(zip(trace, expected_events)):
        expected_kind = "W" if expected["kind"] == "OUT" else "R"
        if actual["kind"] != expected_kind or actual["address"] != expected["port16"]:
            raise RuntimeError(f"ares {scenario}: I/O event {index} address/kind mismatch: {actual} vs {expected}")
        if expected_kind == "W" and actual["value"] != expected["value"]:
            raise RuntimeError(f"ares {scenario}: I/O write {index} value mismatch: {actual} vs {expected}")

    read_events = [event for event in expected_events if event["kind"] == "IN"]
    read_values = [item["value"] for item in trace if item["kind"] == "R"]
    stage_index = {event["stage"]: index for index, event in enumerate(read_events)}
    selected = [read_values[stage_index[stage]] for stage in manifest["expected_readback_stages"]]
    result = {
        "status": "CAPTURED",
        "classification": "OBSERVATION — emulator software-visible I/O",
        "reference": {"name": "ares", "version": "v148", "commit": ARES_COMMIT},
        "profile": manifest["profile"],
        "scenario": scenario,
        "rom_sha256": rom_sha,
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "manifest_events": expected_events,
        "io_trace": trace,
        "read_values_all": read_values,
        "expected_readback_stages": manifest["expected_readback_stages"],
        "expected_readback": manifest["expected_readback"],
        "observed_readback": selected,
        "runner": {
            "runtime_exit_code_after_external_stop": runtime_exit_code,
            "output_tail": runtime_output.splitlines()[-15:],
        },
    }
    result_path.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(result, indent=2, sort_keys=True))
    return result


def run_scenario(binary: Path, working_dir: Path, output_dir: Path, builder, scenario: str) -> dict[str, object]:
    runs = [run_scenario_once(binary, working_dir, output_dir, builder, scenario, index) for index in range(1, 4)]
    baseline = runs[0]
    for index, current in enumerate(runs[1:], start=2):
        if current["rom_sha256"] != baseline["rom_sha256"]:
            raise RuntimeError(f"{scenario}: ROM SHA changed on cold start {index}")
        if current["read_values_all"] != baseline["read_values_all"]:
            raise RuntimeError(f"{scenario}: ares readback changed on cold start {index}")
        if current["observed_readback"] != baseline["observed_readback"]:
            raise RuntimeError(f"{scenario}: ares selected readback changed on cold start {index}")
        if current["io_trace"] != baseline["io_trace"]:
            raise RuntimeError(f"{scenario}: ares I/O trace changed on cold start {index}")
    summary = {
        **baseline,
        "status": "PASS",
        "cold_start_runs": len(runs),
        "runs": runs,
    }
    result_path = output_dir / scenario / "ares-vdp.json"
    result_path.parent.mkdir(parents=True, exist_ok=True)
    result_path.write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2, sort_keys=True))
    return summary


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--working-dir", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    working_dir = args.working_dir.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit(f"missing ares executable: {binary}")
    builder = load_builder()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    for scenario in SCENARIOS:
        run_scenario(binary, working_dir, args.output_dir, builder, scenario)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
