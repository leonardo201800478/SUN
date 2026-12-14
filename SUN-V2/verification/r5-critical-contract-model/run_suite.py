from __future__ import annotations

import json
import os
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from model import (  # noqa: E402
    AdmissionBook, AdmissionSpec, EffectLedger, EffectSpec, Participant, digest,
)


class RecordingResult(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.case_status = []

    def addSuccess(self, test):
        self.case_status.append({"case": test.id(), "status": "PASS"})
        super().addSuccess(test)

    def addFailure(self, test, err):
        self.case_status.append({"case": test.id(), "status": "FAIL"})
        super().addFailure(test, err)

    def addError(self, test, err):
        self.case_status.append({"case": test.id(), "status": "ERROR"})
        super().addError(test, err)


def witness():
    book = AdmissionBook(
        AdmissionSpec("cpu", ("cpu", "vdp"), 10),
        {"cpu": Participant("cpu", 12), "vdp": Participant("vdp", 11)},
    )
    book.accept("input-1", 13, "sha-input")
    ledger = EffectLedger(
        "bus", (EffectSpec("sample", False), EffectSpec("commit", True))
    )
    ledger.apply_next(lambda: "sampled")
    ledger.apply_next(lambda: "committed")
    state = {"admission": book.state_digest(), "ledger": ledger.retry()}
    return digest(state), len(ledger.committed)


def main() -> int:
    suite = unittest.defaultTestLoader.discover(str(ROOT), pattern="test_model.py")
    result = unittest.TextTestRunner(verbosity=2, resultclass=RecordingResult).run(suite)
    state_sha, effect_count = witness()
    report = {
        "schema_version": 1,
        "candidate_head_sha": os.environ.get("SUN_CANDIDATE_SHA", "LOCAL_UNPINNED"),
        "workflow_sha": os.environ.get("GITHUB_SHA", "LOCAL_UNPINNED"),
        "profile": "abstract contract fixture; no hardware profile asserted",
        "platform": sys.platform,
        "test_count": result.testsRun,
        "failures": len(result.failures),
        "errors": len(result.errors),
        "cases": result.case_status,
        "canonical_witness_state_sha256": state_sha,
        "canonical_witness_effect_count": effect_count,
        "witness_scope": "separate deterministic abstract witness; not a hardware trace",
    }
    output = Path.cwd() / "r5-critical-contract-report.json"
    output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"R5 critical contract report: {output}")
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())