"""Emit the seven-test W05 lifecycle corpus on the normative Windows x64 runner."""
from __future__ import annotations

import argparse
import importlib
import json
import subprocess
import unittest
from pathlib import Path

from trace_fixture_support import build_document, reset


TEST_SELECTION = (
    (
        "test_p_a_deadline_lifecycle",
        "PADeadlineLifecycleTests",
        (
            "test_close_watermark_rejects_scheduled_deadline_at_or_behind_existing_watermark_matches_r2",
            "test_scheduled_watermark_invariant_matches_r2_for_all_comparable_operations",
            "test_processed_watermark_invariant_matches_r2_for_dispatch_and_completion",
            "test_replacement_rolls_back_when_successor_is_at_closed_watermark_matches_r2",
        ),
    ),
    (
        "test_p_de_differential",
        "CandidateDifferentialTests",
        (
            "test_p_d_w05_closed_watermark_invariant_matches_p_a_for_all_comparable_operations",
            "test_p_d_w05_processed_watermark_invariant_matches_p_a_on_all_operations",
            "test_p_d_w05_replacement_rolls_back_if_successor_is_at_closed_watermark",
        ),
    ),
)

OPERATIONS = (
    "publish",
    "cancel",
    "arbitrate",
    "close_watermark",
    "dispatch",
    "complete",
    "replace",
)


def git_head() -> str:
    """Return checked-out revision for reproducible artifact provenance."""
    try:
        result = subprocess.run(
            ["git", "rev-parse", "HEAD"], check=False,
            capture_output=True, text=True,
        )
    except OSError:
        return "UNKNOWN"
    return result.stdout.strip() if result.returncode == 0 else "UNKNOWN"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--output", type=Path, default=Path("w05_crosswalk_corpus.json")
    )
    args = parser.parse_args()

    reset()
    loader = unittest.defaultTestLoader
    suite = unittest.TestSuite()
    for module_name, class_name, methods in TEST_SELECTION:
        module = importlib.import_module(module_name)
        for method in methods:
            suite.addTests(
                loader.loadTestsFromName(f"{class_name}.{method}", module)
            )

    result = unittest.TextTestRunner(verbosity=1).run(suite)
    expected_test_count = sum(len(methods) for _, _, methods in TEST_SELECTION)
    if not result.wasSuccessful():
        return 1
    if result.testsRun != expected_test_count:
        raise AssertionError(
            f"expected {expected_test_count} W05 tests, ran {result.testsRun}"
        )

    document = build_document(
        git_head=git_head(),
        test_count=result.testsRun,
    )
    document["schema"] = "sun.chronos.r3.w05-watermark-crosswalk-corpus.v1"
    document["scope"] = {
        "comparable_operations": list(OPERATIONS),
        "scheduled_deadline_boundaries": ["D=W", "D<W"],
        "processed_statuses": ["Claimed", "Dispatched", "Completed"],
        "processed_watermarks": ["absent where comparable", "W=9 for D=10"],
        "replacement_successor_at_watermark": True,
        "oracles": {
            "P-A": "independent R2 differential",
            "P-D": "P-A comparator only; not an independent R2 oracle",
        },
        "separate_functional_coverage": {
            "schedule_microstep": {
                "corpus_inclusion": "EXCLUDED_BY_DESIGN",
                "reason": "A separate functional operation, not one of the seven shared W05 lifecycle operations.",
                "r2_to_p_a_tests": [
                    "test_schedule_microstep_increments_child_and_matches_r2",
                    "test_schedule_microstep_preserves_earlier_closed_watermark_and_matches_r2",
                    "test_schedule_microstep_at_closed_watermark_is_late_and_atomic_matches_r2",
                    "test_schedule_microstep_limit_is_explicit_and_non_mutating_matches_r2",
                    "test_schedule_microstep_rejects_out_of_order_child_without_mutation_matches_r2",
                    "test_schedule_microstep_invalid_descriptors_are_rejected_without_mutation_matches_r2",
                    "test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2"
                ],
                "p_a_to_p_d_tests": [
                    "test_p_d_w05_schedule_microstep_preserves_earlier_watermark_like_p_a",
                    "test_p_d_w05_schedule_microstep_closed_watermark_and_limit_are_atomic_like_p_a",
                    "test_p_d_w05_schedule_microstep_rejects_out_of_order_child_like_p_a",
                    "test_p_d_w05_schedule_microstep_invalid_descriptors_match_p_a",
                    "test_p_d_w05_schedule_microstep_chains_zero_one_two_then_rejects_over_limit_atomically"
                ],
                "performance_measurement": "NOT_MEASURED"
            }
        },
    }
    document["non_comparable_or_out_of_scope"] = [
        "P-D has no Failed event status; Failed is exercised only by P-A/R2.",
        "Candidate-local P-D claim without W has no equivalent R2/P-A comparison.",
        "schedule_microstep has separate functional differential coverage (R2->P-A and P-A->P-D) and is deliberately excluded from this seven-test W05 lifecycle corpus; the chained 0->1->2 tests run in the full R3 suite, not in this corpus or C16.",
        "W06 ordering remains UNKNOWN; W07 remains UNKNOWN/BLOCKED.",
    ]

    schedule_metadata = document["scope"]["separate_functional_coverage"]["schedule_microstep"]
    if (
        schedule_metadata["corpus_inclusion"] != "EXCLUDED_BY_DESIGN"
        or "schedule_microstep" in OPERATIONS
        or expected_test_count != 7
    ):
        raise AssertionError("schedule_microstep must remain separate from the seven-test W05 lifecycle corpus")

    fixture_names = {item["fixture"] for item in document["fixtures"]}
    missing_operations = [
        operation
        for operation in OPERATIONS
        if not any(name.endswith(f":{operation}") for name in fixture_names)
    ]
    if missing_operations:
        raise AssertionError(
            f"W05 artifact lacks operation-labeled cuts: {missing_operations}"
        )
    if (
        document["cut_count"] == 0
        or document["differential_cut_count"] == 0
        or document["property_cut_count"] == 0
        or not document["all_equal"]
    ):
        raise AssertionError("W05 artifact is empty, incomplete, or divergent")

    args.output.write_text(
        json.dumps(document, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    print(json.dumps({
        "status": "PASS",
        "schema": document["schema"],
        "tests": document["test_count"],
        "fixtures": document["fixture_count"],
        "cuts": document["cut_count"],
        "differential_cuts": document["differential_cut_count"],
        "property_cuts": document["property_cut_count"],
        "trace_digest": document["trace_digest"],
        "output": str(args.output),
    }, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
