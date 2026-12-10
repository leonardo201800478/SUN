#!/usr/bin/env python3
"""Reproducible R4 validation entry point for the disposable CHRONOS R3 suite.

This runner executes the complete R3 unittest suite (including all test_r4_*
regressions), records the exact repository SHA and test result, and verifies
that the approved R1 contract and every file in the independent R2 reference
directory remain byte-for-byte unchanged during execution.

It does not run hardware tests, benchmarks, select a candidate, approve R4/R5,
or execute production CHRONOS/V2 code.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any


SCRIPT = Path(__file__).resolve()
REPO_ROOT = SCRIPT.parents[3]
R3_DIR = SCRIPT.parent
R1_CONTRACT = REPO_ROOT / "SUN-V2/docs/temporal-core/R1_TEMPORAL_CONTRACTS.md"
R2_DIR = REPO_ROOT / "SUN-V2/verification/r2_reference"


def git(*args: str) -> str:
    """Run a read-only Git command at the repository root."""
    result = subprocess.run(
        ["git", *args],
        cwd=REPO_ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout.strip()


def worktree_status() -> str:
    """Return porcelain status, including untracked files."""
    return git("status", "--porcelain", "--untracked-files=all")


def sha256_file(path: Path) -> str:
    """Hash protected text after normalizing Windows CRLF to LF."""
    content = path.read_bytes().replace(b"\r\n", b"\n")
    return hashlib.sha256(content).hexdigest()


def protected_hashes() -> dict[str, str]:
    """Hash the approved R1 contract and every regular file in R2."""
    if not R1_CONTRACT.is_file():
        raise FileNotFoundError(f"R1 contract not found: {R1_CONTRACT}")
    if not R2_DIR.is_dir():
        raise FileNotFoundError(f"R2 reference directory not found: {R2_DIR}")

    protected = [R1_CONTRACT]
    protected.extend(
        path for path in sorted(R2_DIR.rglob("*"))
        if path.is_file() and "__pycache__" not in path.parts
    )
    return {
        path.relative_to(REPO_ROOT).as_posix(): sha256_file(path)
        for path in protected
    }


def run_suite() -> dict[str, Any]:
    """Run the complete disposable R3 suite and capture its evidence."""
    command = [
        sys.executable,
        "-m",
        "unittest",
        "discover",
        "-s",
        ".",
        "-p",
        "test_*.py",
        "-v",
    ]
    environment = os.environ.copy()
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    environment["PYTHONHASHSEED"] = "0"

    started = time.perf_counter()
    completed = subprocess.run(
        command,
        cwd=R3_DIR,
        env=environment,
        capture_output=True,
        text=True,
        check=False,
    )
    elapsed = time.perf_counter() - started
    output = completed.stdout + completed.stderr
    match = re.search(r"Ran (\d+) tests? in ([0-9.]+)s", output)
    count = int(match.group(1)) if match else None
    failure_cases = [
        {"kind": kind, "test": case}
        for kind, case in re.findall(
            r"^(FAIL|ERROR): (.+)$", output, flags=re.MULTILINE
        )
    ]
    failure_count = sum(item["kind"] == "FAIL" for item in failure_cases)
    error_count = sum(item["kind"] == "ERROR" for item in failure_cases)

    return {
        "name": "complete_r3_unittest_suite",
        "status": "PASS" if completed.returncode == 0 and count is not None else "FAIL",
        "command": command,
        "working_directory": R3_DIR.relative_to(REPO_ROOT).as_posix(),
        "return_code": completed.returncode,
        "tests_run": count,
        "failure_count": failure_count,
        "error_count": error_count,
        "failure_cases": failure_cases,
        "duration_seconds": round(elapsed, 6),
        "summary": match.group(0) if match else "unittest summary not found",
        "output_tail": output[-50000:],
    }


def main() -> int:
    """Validate the checkout, run R3 tests, and write a machine-readable report."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--expected-sha",
        default=os.environ.get("R4_EXPECTED_SHA"),
        help="Require HEAD to equal this exact Git SHA (also reads R4_EXPECTED_SHA).",
    )
    parser.add_argument(
        "--output",
        default=os.environ.get("R4_RESULT_PATH"),
        help="JSON report path; defaults to the system temporary directory.",
    )
    args = parser.parse_args()

    os.environ.setdefault("PYTHONDONTWRITEBYTECODE", "1")
    os.environ.setdefault("PYTHONHASHSEED", "0")

    head = git("rev-parse", "HEAD")
    branch = git("branch", "--show-current")
    before_status = worktree_status()
    before_hashes = protected_hashes()

    identity_status = "PASS"
    if args.expected_sha and head.lower() != args.expected_sha.lower():
        identity_status = "FAIL"
    if before_status:
        identity_status = "FAIL"

    suite = run_suite()
    after_hashes = protected_hashes()
    after_status = worktree_status()

    protected_status = "PASS" if before_hashes == after_hashes else "FAIL"
    worktree_clean_status = "PASS" if not after_status else "FAIL"
    overall = (
        "PASS"
        if identity_status == "PASS"
        and suite["status"] == "PASS"
        and protected_status == "PASS"
        and worktree_clean_status == "PASS"
        else "FAIL"
    )

    report: dict[str, Any] = {
        "schema": "sun-v2-r4-validation-report/v1",
        "protected_hash_normalization": "CRLF -> LF",
        "created_at_utc": datetime.now(timezone.utc).isoformat(),
        "repository": "leonardo201800478/SUN",
        "head_sha": head,
        "branch": branch,
        "expected_sha": args.expected_sha,
        "python": sys.version,
        "platform": platform.platform(),
        "overall": overall,
        "checks": {
            "exact_checkout_identity": identity_status,
            "complete_r3_unittest_suite": suite["status"],
            "r1_r2_protected_content_unchanged": protected_status,
            "worktree_clean_before_and_after": worktree_clean_status,
            "r2_test_execution": (
                "NOT RUN BY THIS SCRIPT — the existing CI workflow runs the "
                "independent R2 Linux and Windows jobs separately"
            ),
            "hardware_validation": "NOT RUN — not a project prerequisite",
            "production_chronos_validation": "NOT RUN — production code is gated by R5",
        },
        "r1_sha256": before_hashes.get(
            R1_CONTRACT.relative_to(REPO_ROOT).as_posix()
        ),
        "r2_protected_files_sha256": {
            path: digest
            for path, digest in before_hashes.items()
            if path.startswith("SUN-V2/verification/r2_reference/")
        },
        "r3_suite": suite,
        "worktree_before": before_status,
        "worktree_after": after_status,
        "limitations": [
            "R3 tests are disposable Python prototype tests, not production runtime tests.",
            "A passing suite does not resolve the normative R4-010 COMMIT ambiguity.",
            "A passing suite does not by itself dispose all R4-011 semantic questions.",
            "No physical SMS timing, electrical behavior, or frame pacing is established.",
            "This report does not approve R4, select a candidate, or authorize R5.",
        ],
    }

    output_path = (
        Path(args.output).expanduser().resolve()
        if args.output
        else Path(tempfile.gettempdir()) / "sun-v2-r4-validation.json"
    )
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(
        json.dumps(report, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )

    print(f"R4 validation: {overall}")
    print(f"HEAD: {head}")
    print(f"R3 tests: {suite['tests_run'] if suite['tests_run'] is not None else 'unknown'}")
    print(f"R1/R2 protected content: {protected_status}")
    print(f"Worktree: {worktree_clean_status}")
    print(f"Report: {output_path}")

    return 0 if overall == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
