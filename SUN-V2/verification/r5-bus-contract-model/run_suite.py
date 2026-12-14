from __future__ import annotations

import json
import os
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from model import AdapterModel, Descriptor  # noqa: E402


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

    def addSkip(self, test, reason):
        self.case_status.append({"case": test.id(), "status": "SKIPPED", "reason": reason})
        super().addSkip(test, reason)


def canonical_witness() -> tuple[str, int]:
    model = AdapterModel()
    descriptor = Descriptor(
        owner=1, transaction_id=1, generation=1, operation="io_write",
        address=0x7F, write_data=0xA5, sample_plan=(10, 40), commit_plan=(7, 99),
    )
    tx = model.admit(descriptor)
    tx.apply_marker("sample", 10, lambda: 0x5A)
    tx.apply_marker("commit", 7, lambda: "effect-7")
    model.complete(descriptor.key, "witness-complete")
    return model.digest(), len(tx.effects)


def main() -> int:
    suite = unittest.defaultTestLoader.discover(str(ROOT), pattern="test_model.py")
    runner = unittest.TextTestRunner(verbosity=2, resultclass=RecordingResult)
    result = runner.run(suite)
    digest, effect_count = canonical_witness()
    report = {
        "schema_version": 1,
        "candidate_head_sha": os.environ.get("SUN_CANDIDATE_SHA", "LOCAL_UNPINNED"),
        "workflow_sha": os.environ.get("GITHUB_SHA", "LOCAL_UNPINNED"),
        "profile": "synthetic-contract-model; no hardware profile asserted",
        "platform": sys.platform,
        "test_count": result.testsRun,
        "successful": len(result.case_status) - len(result.failures) - len(result.errors),
        "failures": len(result.failures),
        "errors": len(result.errors),
        "cases": result.case_status,
        "canonical_witness_state_sha256": digest,
        "canonical_witness_effect_count": effect_count,
        "witness_scope": "separate deterministic model witness; not a hardware trace",
    }
    output = Path.cwd() / "r5-bus-contract-report.json"
    output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"R5 contract report: {output}")
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())