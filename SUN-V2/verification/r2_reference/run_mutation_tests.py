"""Deliberate mutation checks for critical R2 temporal boundaries."""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


HERE = Path(__file__).resolve().parent


def sha256(data: bytes) -> str:
    """Return a SHA-256 digest for exact source bytes."""
    return hashlib.sha256(data).hexdigest()



def _valid_expected_failure_fragment(value: object) -> bool:
    """Return whether a mutation has a non-empty assertion discriminator."""
    return type(value) is str and bool(value.strip())


def _validate_target_ids(target_test: object) -> tuple[str, ...] | None:
    """Validate fully-qualified unittest IDs before creating a temp directory."""
    if isinstance(target_test, str):
        items = (target_test,)
    elif isinstance(target_test, tuple):
        items = target_test
    else:
        return None
    if not items or any(type(item) is not str or not item.strip() for item in items):
        return None
    if len(set(items)) != len(items):
        return None
    for item in items:
        parts = item.split(".")
        if len(parts) < 3 or any(not part.isidentifier() for part in parts):
            return None
    return items


def _classify_mutation_results(
    report: dict[str, object],
    returncode: int,
    target_ids: set[str],
    expected_failure_fragment: str,
) -> dict[str, object]:
    """Classify from unittest result objects, not traceback text."""
    if returncode != 0 or not isinstance(report, dict):
        return {
            "status": "ERROR",
            "target_test_failed_by_assertion": False,
            "reason": "structured unittest runner did not complete successfully",
        }
    if report.get("runner_error"):
        return {
            "status": "ERROR",
            "target_test_failed_by_assertion": False,
            "reason": str(report["runner_error"]),
        }
    executed = set(report.get("executed_test_ids", ()))
    skipped = set(report.get("skipped_test_ids", ()))
    failures = report.get("failures", ())
    errors = report.get("errors", ())
    target_failures = [
        item for item in failures
        if isinstance(item, dict) and item.get("test_id") in target_ids
    ]
    unrelated_failures = [
        item for item in failures
        if not isinstance(item, dict) or item.get("test_id") not in target_ids
    ]
    failed_target_ids = {item["test_id"] for item in target_failures}
    expected_target_failures = all(
        item.get("exception_type") == "AssertionError"
        and expected_failure_fragment in item.get("exception_message", "")
        for item in target_failures
    )
    target_assertion = (
        bool(target_ids)
        and target_ids.issubset(executed)
        and not (target_ids & skipped)
        and target_ids.issubset(failed_target_ids)
        and bool(target_failures)
        and expected_target_failures
    )

    if errors:
        status = "ERROR"
    elif any(
        item.get("exception_type") != "AssertionError"
        or expected_failure_fragment not in item.get("exception_message", "")
        for item in target_failures
    ):
        status = "ERROR"
    elif unrelated_failures:
        status = "BLOCKED"
    elif not target_ids.issubset(executed) or target_ids.intersection(skipped):
        status = "BLOCKED"
    elif target_assertion:
        status = "KILLED"
    else:
        status = "SURVIVED"

    return {
        "status": status,
        "target_test_failed_by_assertion": target_assertion,
        "target_failure_test_ids": sorted(failed_target_ids),
        "target_assertion_failures": len(target_failures),
        "error_tests": [
            f"{item.get('test_id')}: {item.get('exception_type')}"
            for item in errors[:10] if isinstance(item, dict)
        ],
        "unrelated_failure_tests": [
            str(item.get("test_id")) for item in unrelated_failures[:10]
            if isinstance(item, dict)
        ],
        "target_failure_excerpt": "\n".join(
            f"{item.get('exception_type')}: {item.get('exception_message', '')}"
            for item in target_failures
        )[-2000:],
        "expected_failure_fragment": expected_failure_fragment,
        "tests_run": report.get("tests_run", 0),
        "executed_test_ids": sorted(executed),
    }


_STRUCTURED_UNITTEST_RUNNER = r'''
import json
import sys
import unittest


class StructuredResult(unittest.TestResult):
    def __init__(self):
        super().__init__()
        self.executed_test_ids = []
        self.failures_data = []
        self.errors_data = []
        self.skipped_test_ids = []

    def startTest(self, test):
        self.executed_test_ids.append(test.id())
        super().startTest(test)

    @staticmethod
    def _exception_record(test, err):
        return {
            "test_id": test.id(),
            "exception_type": err[0].__name__,
            "exception_message": str(err[1]),
        }

    def addFailure(self, test, err):
        self.failures_data.append(self._exception_record(test, err))
        super().addFailure(test, err)

    def addError(self, test, err):
        self.errors_data.append(self._exception_record(test, err))
        super().addError(test, err)

    def addSubTest(self, test, subtest, err):
        if err is not None:
            record = self._exception_record(test, err)
            record["subtest"] = str(subtest)
            if issubclass(err[0], test.failureException):
                self.failures_data.append(record)
            else:
                self.errors_data.append(record)
        super().addSubTest(test, subtest, err)

    def addSkip(self, test, reason):
        self.skipped_test_ids.append(test.id())
        super().addSkip(test, reason)


try:
    suite = unittest.defaultTestLoader.loadTestsFromNames(sys.argv[1:])
    result = StructuredResult()
    suite.run(result)
    payload = {
        "tests_run": result.testsRun,
        "executed_test_ids": result.executed_test_ids,
        "failures": result.failures_data,
        "errors": result.errors_data,
        "skipped_test_ids": result.skipped_test_ids,
        "runner_error": None,
    }
except Exception as exc:
    payload = {
        "tests_run": 0,
        "executed_test_ids": [],
        "failures": [],
        "errors": [],
        "skipped_test_ids": [],
        "runner_error": f"{type(exc).__name__}: {exc}",
    }
print("__SUN_MUTATION_RESULT__" + json.dumps(payload, sort_keys=True))
'''


def _run_structured_unittest(
    destination: Path, environment: dict[str, str], target_ids: tuple[str, ...]
) -> tuple[dict[str, object] | None, int, str]:
    """Execute only declared fully-qualified tests and capture structured results."""
    try:
        completed = subprocess.run(
            [sys.executable, "-c", _STRUCTURED_UNITTEST_RUNNER, *target_ids],
            cwd=destination,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
            timeout=60,
        )
    except subprocess.TimeoutExpired as exc:
        return None, 124, f"TimeoutExpired: {exc}"
    except OSError as exc:
        return None, 1, f"{type(exc).__name__}: {exc}"
    output = completed.stdout + completed.stderr
    marker = "__SUN_MUTATION_RESULT__"
    payload_line = next(
        (line[len(marker):] for line in reversed(output.splitlines())
         if line.startswith(marker)),
        None,
    )
    if payload_line is None:
        return None, completed.returncode or 1, output[-2000:]
    try:
        payload = json.loads(payload_line)
    except json.JSONDecodeError as exc:
        return None, completed.returncode or 1, f"invalid structured result: {exc}"
    return payload, completed.returncode, output[-2000:]


def run_mutant(
    *,
    name: str,
    old: str,
    new: str,
    target_test: str | tuple[str, ...],
    source_relative: str = "deadline_reference.py",
    expected_failure_fragment: str | None = None,
) -> dict[str, object]:
    """Run one validated mutation against an isolated reference test suite."""
    invalid = None
    if type(name) is not str or not name.strip():
        invalid = "mutant name must be non-empty text"
    elif not _valid_expected_failure_fragment(expected_failure_fragment):
        invalid = "every mutant requires a non-empty assertion discriminator"
    elif type(old) is not str or not old.strip():
        invalid = "mutation anchor must be non-empty text"
    elif type(new) is not str:
        invalid = "mutation replacement must be text"
    elif old == new:
        invalid = "mutation replacement does not change the source"
    elif type(source_relative) is not str or not source_relative.strip():
        invalid = "source path must be non-empty text"
    target_tests = _validate_target_ids(target_test)
    if invalid is None and target_tests is None:
        invalid = "target_test IDs must be non-empty, unique, fully-qualified module.Class.test_method IDs"
    source_rel = Path(source_relative) if type(source_relative) is str else Path(".")
    if invalid is None and (
        source_rel.is_absolute()
        or ".." in source_rel.parts
        or source_rel.parent != Path(".")
    ):
        invalid = "source path must name a file directly inside the mutation suite"
    source_path = HERE / source_rel
    if invalid is None and not source_path.is_file():
        invalid = "mutation source file does not exist"
    original = ""
    mutated = ""
    if invalid is None:
        try:
            original = source_path.read_text(encoding="utf-8")
        except (OSError, UnicodeError) as exc:
            invalid = f"mutation source cannot be read: {type(exc).__name__}: {exc}"
    if invalid is None:
        occurrences = original.count(old)
        if occurrences != 1:
            invalid = f"expected one mutation anchor, found {occurrences}"
        else:
            mutated = original.replace(old, new, 1)
            if mutated == original:
                invalid = "mutation replacement produced no source change"
    if invalid is not None:
        return {
            "name": name,
            "status": "INVALID",
            "reason": invalid,
            "target_test": target_test,
            "source_relative": source_relative,
        }

    environment = os.environ.copy()
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    environment["PYTHONHASHSEED"] = "0"
    try:
        with tempfile.TemporaryDirectory(prefix="sun-r2-mutant-") as temporary:
            destination = Path(temporary)
            for asset in HERE.iterdir():
                if asset.is_file():
                    shutil.copy2(asset, destination / asset.name)
            (destination / source_path.name).write_text(
                mutated, encoding="utf-8", newline="\n"
            )
            report, returncode, diagnostic = _run_structured_unittest(
                destination, environment, target_tests
            )
    except OSError as exc:
        return {
            "name": name,
            "status": "ERROR",
            "reason": f"{type(exc).__name__}: {exc}",
            "target_test": target_test,
            "source_relative": source_relative,
        }
    if report is None:
        classified = {
            "status": "ERROR",
            "target_test_failed_by_assertion": False,
            "reason": diagnostic,
        }
    else:
        classified = _classify_mutation_results(
            report, returncode, set(target_tests), expected_failure_fragment
        )
    return {
        "name": name,
        "target_test": target_test,
        "source_relative": source_relative,
        "mutant_sha256": sha256(mutated.encode("utf-8")),
        "runner_diagnostic": diagnostic,
        **classified,
    }


def main() -> int:
    """Execute all required mutants and emit a machine-readable report."""
    mutants = (
        {
            "name": "C_equals_D_is_not_strictly_before_deadline",
            "old": "if request.at_common < deadline.at_common:",
            "new": "if request.at_common <= deadline.at_common:",
            "target_test": (
                "test_deadlines.R2BCancellationRaceTests."
                "test_preconstructed_pending_cancellation_must_precede_deadline"
            ),


            "expected_failure_fragment": "R2-MUTATION: C_equals_D_is_not_strictly_before_deadline"
        },
        {
            "name": "C_equals_D_unknown_is_not_late_input",
            "old": (
                'return None, DeadlineCode.INDETERMINATE, (\n'
                '            "profile-owned phase relation is absent for a required non-commutative pair"'
            ),
            "new": (
                'return None, DeadlineCode.LATE_INPUT, (\n'
                '            "profile-owned phase relation is absent for a required non-commutative pair"'
            ),
            "target_test": (
                "test_deadlines.R2BCancellationRaceTests."
                "test_cancel_at_deadline_without_causal_relation_is_indeterminate",
                "test_deadlines.R2BCancellationRaceTests."
                "test_cancel_at_deadline_before_watermark_without_causal_relation_is_indeterminate",
            ),


            "expected_failure_fragment": "R2-MUTATION: C_equals_D_unknown_is_not_late_input"
        },
        {
            "name": "B_snapshot_restore_discards_failed_deadline_state",
            "source_relative": "snapshot_reference.py",
            "old": "causal_line_id=child_line,",
            "new": "deadlines=tuple(replace(item, state=DeadlineState.SCHEDULED) if item.state is DeadlineState.FAILED else item for item in artifact.state.deadlines),\n        causal_line_id=child_line,",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_failed_deadline_preserves_error_and_partial_effect_ledger",
                "test_snapshot.R2T11SnapshotTests."
                "test_every_deadline_lifecycle_state_round_trips",
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_restore_discards_failed_deadline_state"
        },
        {
            "name": "B_snapshot_allows_pre_dispatch_deadline_commits",
            "source_relative": "snapshot_reference.py",
            "old": "if deadline.state in (\n            DeadlineState.SCHEDULED, DeadlineState.CLAIMED,\n        ) and deadline.committed_effects:",
            "new": "if False and deadline.state in (\n            DeadlineState.SCHEDULED, DeadlineState.CLAIMED,\n        ) and deadline.committed_effects:",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_scheduled_and_claimed_deadlines_reject_committed_effects_atomically",
            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_pre_dispatch_deadline_commits"
        },
        {
            "name": "B_snapshot_allows_terminal_transaction_next_marker",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.state in (TransactionState.COMPLETED, TransactionState.CANCELLED) and tx.next_marker is not None:",
            "new": "if False and tx.state in (TransactionState.COMPLETED, TransactionState.CANCELLED) and tx.next_marker is not None:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_completed_and_cancelled_transactions_reject_next_marker_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_terminal_transaction_next_marker"
        },
        {
            "name": "B_snapshot_allows_pending_ack_commit_at_closed_watermark",
            "source_relative": "snapshot_reference.py",
            "old": "and effect.commit_at_common <= state.watermark",
            "new": "and False and effect.commit_at_common <= state.watermark",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_ack_commit_cannot_cross_closed_watermark"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_pending_ack_commit_at_closed_watermark"
        },
        {
            "name": "B_snapshot_allows_pending_ack_commit_without_active_acknowledge",
            "source_relative": "snapshot_reference.py",
            "old": "if effect.commit is AckCommit.PENDING and not irq.acknowledge_active:",
            "new": "if False and effect.commit is AckCommit.PENDING and not irq.acknowledge_active:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_ack_commit_requires_active_acknowledge_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_pending_ack_commit_without_active_acknowledge"
        },
        {
            "name": "B_snapshot_accepts_ack_commit_coordinate_without_effect",
            "source_relative": "snapshot_reference.py",
            "old": "if irq.device_effect_presence is AckPresence.NONE and irq.commit_at_common is not None:",
            "new": "if False and irq.device_effect_presence is AckPresence.NONE and irq.commit_at_common is not None:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_ack_commit_coordinate_requires_a_present_device_effect"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_ack_commit_coordinate_without_effect"
        },
        {
            "name": "B_snapshot_accepts_acknowledge_without_accepted_int",
            "source_relative": "snapshot_reference.py",
            "old": "if (irq.acknowledge_active and not irq.acknowledge_started):",
            "new": "if False and (irq.acknowledge_active and not irq.acknowledge_started):",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_acknowledge_and_vector_sample_require_accepted_int_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_acknowledge_without_accepted_int"
        },
        {
            "name": "B_snapshot_accepts_blank_interrupt_vector_sample",
            "source_relative": "snapshot_reference.py",
            "old": "and (type(irq.vector_sampled) is not str or not irq.vector_sampled.strip())",
            "new": "and False and (type(irq.vector_sampled) is not str or not irq.vector_sampled.strip())",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_interrupt_vector_sample_must_be_nonblank_when_present"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_blank_interrupt_vector_sample"
        },
        {
            "name": "B_snapshot_allows_ready_transaction_without_marker",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.state is TransactionState.READY and tx.next_marker is None:",
            "new": "if False and tx.state is TransactionState.READY and tx.next_marker is None:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_ready_transaction_requires_a_reached_next_marker_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_ready_transaction_without_marker"
        },
        {
            "name": "B_snapshot_allows_created_transaction_consumed_progress",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.state is TransactionState.CREATED and tx.progress_common != tx.admitted_at_common:",
            "new": "if False and tx.state is TransactionState.CREATED and tx.progress_common != tx.admitted_at_common:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_created_transaction_rejects_consumed_progress_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_created_transaction_consumed_progress"
        },
        {
            "name": "B_snapshot_allows_created_transaction_with_applied_markers",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.state is TransactionState.CREATED and (tx.sampled or tx.committed_effects):",
            "new": "if False and tx.state is TransactionState.CREATED and (tx.sampled or tx.committed_effects):",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_created_transaction_rejects_applied_markers_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_created_transaction_with_applied_markers"
        },
        {
            "name": "B_snapshot_accepts_malformed_optional_error_metadata",
            "source_relative": "snapshot_reference.py",
            "old": "return value is None or (type(value) is str and bool(value.strip()))",
            "new": "return True",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_optional_error_metadata_must_be_nonblank_text"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_malformed_optional_error_metadata"
        },
        {
            "name": "B_snapshot_accepts_invalid_transaction_next_marker",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.next_marker is not None and (",
            "new": "if False and tx.next_marker is not None and (",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_invalid_transaction_next_marker_prevents_snapshot"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_invalid_transaction_next_marker"
        },
        {
            "name": "B_replay_accepts_forged_ambiguous_same_time_log",
            "source_relative": "replay_reference.py",
            "old": "order_error = _accepted_same_time_order_error(state.accepted)",
            "new": "order_error = None",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_forged_accepted_log_rejects_ambiguous_same_time_order"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_accepts_forged_ambiguous_same_time_log"
        },
        {
            "name": "B_replay_accepts_incremental_same_time_without_stable_order",
            "source_relative": "replay_reference.py",
            "old": "if not _same_time_append_is_deterministic(state.accepted, event):",
            "new": "if False and not _same_time_append_is_deterministic(state.accepted, event):",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_incremental_noncommutative_same_time_inputs_require_logical_order",
                "test_replay.R2T12ReplayTests."
                "test_incremental_commutative_ties_use_canonical_identity_order",
                "test_replay.R2T12ReplayTests."
                "test_incremental_same_time_explicit_order_must_append_monotonically",
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_accepts_incremental_same_time_without_stable_order"
        },
        {
            "name": "B_replay_accepts_incremental_input_before_accepted_future_event",
            "source_relative": "replay_reference.py",
            "old": "if any(item.event.at_common > event.at_common for item in state.accepted):",
            "new": "if False and any(item.event.at_common > event.at_common for item in state.accepted):",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_incremental_input_cannot_precede_a_later_time_already_accepted"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_accepts_incremental_input_before_accepted_future_event"
        },
        {
            "name": "B_replay_accepts_log_outside_profile_participant_contract",
            "source_relative": "replay_reference.py",
            "old": "and event.owner in contract.participants",
            "new": "and True",
            "target_test": "test_replay.R2T12ReplayTests.test_batch_structure_precedes_resource_capacity_preflight",
            "expected_failure_fragment": "R2-MUTATION: full-batch structural validation must precede capacity preflight"
        },
        {
            "name": "B_replay_accepts_decreasing_accepted_timestamps",
            "source_relative": "replay_reference.py",
            "old": (
                "if any(\n"
                "        left.event.at_common > right.event.at_common\n"
                "        for left, right in zip(state.accepted, state.accepted[1:])\n"
                "    ):"
            ),
            "new": (
                "if False and any(\n"
                "        left.event.at_common > right.event.at_common\n"
                "        for left, right in zip(state.accepted, state.accepted[1:])\n"
                "    ):"
            ),
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_forged_accepted_log_rejects_decreasing_timestamps"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_accepts_decreasing_accepted_timestamps"
        },
        {
            "name": "B_replay_accepts_nonprefix_applied_ids",
            "source_relative": "replay_reference.py",
            "old": "if state.applied_ids != accepted_ids[: len(state.applied_ids)]:",
            "new": "if False and state.applied_ids != accepted_ids[: len(state.applied_ids)]:",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_applied_input_ledger_must_be_accepted_log_prefix",
                "test_replay.R2T12ReplayTests."
                "test_applied_input_order_must_match_accepted_sequence",
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_accepts_nonprefix_applied_ids"
        },
        {
            "name": "B_replay_accepts_virtual_effect_payload_divergence",
            "source_relative": "replay_reference.py",
            "old": "if state.virtual_effects != expected_virtual_effects:",
            "new": "if False and state.virtual_effects != expected_virtual_effects:",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_virtual_effect_ledger_must_match_applied_input_payloads"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_accepts_virtual_effect_payload_divergence"
        },
        {
            "name": "B_deadline_accepts_owner_microstep_after_non_owner_frontier",
            "source_relative": "deadline_reference.py",
            "old": "if at_common <= participant.progress_common():",
            "new": "if False and at_common <= participant.progress_common():",
            "target_test": (
                "test_deadlines.R2BPublicationTests."
                "test_owner_microstep_is_rejected_when_non_owner_has_reached_deadline"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_deadline_accepts_owner_microstep_after_non_owner_frontier"
        },
        {
            "name": "B_replay_publishes_prefix_after_later_batch_failure",
            "source_relative": "replay_reference.py",
            "old": "return ReplayEvaluation(result.code, state, result.detail)",
            "new": "return ReplayEvaluation(result.code, current, result.detail)",
            "target_test": "test_replay.R2T12ReplayTests.test_batch_later_temporal_failure_does_not_publish_prefix",
            "expected_failure_fragment": "R2-MUTATION: rejected temporal batch must not publish a prefix"
        },
        {
            "name": "B_replay_allows_duplicate_identity_inside_batch",
            "source_relative": "replay_reference.py",
            "old": "if len({event.identity for event in events}) != len(events):",
            "new": "if False and len({event.identity for event in events}) != len(events):",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_batch_rejects_duplicate_identity_before_mutation"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_allows_duplicate_identity_inside_batch"
        },
        {
            "name": "B_replay_allows_retry_across_original_batch_boundary",
            "source_relative": "replay_reference.py",
            "old": "or batch_ids not in state.accepted_batches",
            "new": "or False and batch_ids not in state.accepted_batches",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_batch_retry_must_match_original_batch_boundary"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_replay_allows_retry_across_original_batch_boundary"
        },
        {
            "name": "B_snapshot_ignores_replay_log_digest_mismatch",
            "source_relative": "snapshot_reference.py",
            "old": "if replay_log_digest(log) != log.digest:",
            "new": "if False and replay_log_digest(log) != log.digest:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_replay_log_digest_and_identity_are_validated_before_capture",
                "test_atomicity.R2T15CrossSubsystemAtomicityTests."
                "test_cross_subsystem_snapshot_restore_rejection_matrix_is_atomic",
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_ignores_replay_log_digest_mismatch"
        },
        {
            "name": "B_snapshot_ignores_cursor_prefix_divergence",
            "source_relative": "snapshot_reference.py",
            "old": "if state.consumed_input_ids != expected_prefix:",
            "new": "if False and state.consumed_input_ids != expected_prefix:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_replay_cursor_must_match_exact_consumed_log_prefix"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_ignores_cursor_prefix_divergence"
        },
        {
            "name": "B_snapshot_allows_consumed_input_without_effect_record",
            "source_relative": "snapshot_reference.py",
            "old": "or len(state.consumed_input_effects) != state.input_cursor",
            "new": "or False and len(state.consumed_input_effects) != state.input_cursor",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_consumed_input_requires_effect_or_pending_transaction_in_same_cut"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_consumed_input_without_effect_record"
        },
        {
            "name": "B_restore_accepts_operation_id_with_divergent_snapshot",
            "source_relative": "snapshot_reference.py",
            "old": "previous.snapshot_fingerprint != fingerprint",
            "new": "False and previous.snapshot_fingerprint != fingerprint",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_restore_operation_id_reuse_with_divergent_snapshot_or_parent_is_invalid"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_restore_accepts_operation_id_with_divergent_snapshot"
        },
        {
            "name": "B_restore_accepts_missing_registry",
            "source_relative": "snapshot_reference.py",
            "old": "current_registry = registry",
            "new": "current_registry = registry if registry is not None else RestoreRegistry()",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_restore_requires_explicit_registry"
            ),
            "expected_failure_fragment": "R2-MUTATION: restore must reject an omitted registry"
        },
        {
            "name": "B_restore_bridge_accepts_unregistered_operation",
            "source_relative": "replay_resume_reference.py",
            "old": "if restore_operation not in restore_registry.operations:",
            "new": "if False and restore_operation not in restore_registry.operations:",
            "target_test": (
                "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests."
                "test_restore_bridge_requires_registry_membership"
            ),
            "expected_failure_fragment": "R2-MUTATION: bridge must require restore registry membership"
        },
        {
            "name": "B_restore_accepts_forged_registry_child_line",
            "source_relative": "snapshot_reference.py",
            "old": "record.restored_causal_line_id != expected_line",
            "new": "False and record.restored_causal_line_id != expected_line",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_restore_rejects_forged_registry_child_line_atomically"
            ),
            "expected_failure_fragment": "R2-MUTATION: B_restore_accepts_forged_registry_child_line"
        },
        {
            "name": "B_restore_accepts_parent_or_sibling_line_token",
            "source_relative": "snapshot_reference.py",
            "old": "and token.causal_line_id == state.causal_line_id",
            "new": "and True",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_parent_and_sibling_tokens_are_fenced_from_restored_line"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_restore_accepts_parent_or_sibling_line_token"
        },
        {
            "name": "B_snapshot_accepts_wait_source_without_typed_payload",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.wait_source is not None and tx.wait_cycle is None:",
            "new": "if False and tx.wait_source is not None and tx.wait_cycle is None:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_wait_source_string_alone_is_not_a_complete_snapshot_payload"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_wait_source_without_typed_payload"
        },
        {
            "name": "B_snapshot_converts_unknown_wait_level_to_known",
            "source_relative": "snapshot_reference.py",
            "old": "if wait.source is WaitSource.UNKNOWN and any(",
            "new": "if False and wait.source is WaitSource.UNKNOWN and any(",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_invalid_wait_tw_budget_progress_and_unknown_level_reject_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_converts_unknown_wait_level_to_known"
        },
        {
            "name": "B_snapshot_allows_consumed_tw_budget_to_exceed_required",
            "source_relative": "snapshot_reference.py",
            "old": "or wait.automatic_tw_consumed > wait.automatic_tw_required",
            "new": "or False and wait.automatic_tw_consumed > wait.automatic_tw_required",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_invalid_wait_tw_budget_progress_and_unknown_level_reject_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_consumed_tw_budget_to_exceed_required"
        },
        {
            "name": "B_snapshot_accepts_vector_without_started_int_acknowledge",
            "source_relative": "snapshot_reference.py",
            "old": 'if (irq.acknowledge_started or irq.vector_sampled is not None) and irq.accepted != "INT":',
            "new": 'if False and (irq.acknowledge_started or irq.vector_sampled is not None) and irq.accepted != "INT":',
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_acknowledge_and_vector_sample_require_accepted_int_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_vector_without_started_int_acknowledge"
        },
        {
            "name": "B_snapshot_allows_future_irq_transition_at_closed_sample_boundary",
            "source_relative": "snapshot_reference.py",
            "old": "if transition.state is InterruptTransitionState.FUTURE and (",
            "new": "if False and transition.state is InterruptTransitionState.FUTURE and (",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_interrupt_transition_identity_and_sample_boundary_are_validated"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_future_irq_transition_at_closed_sample_boundary"
        },
        {
            "name": "B_snapshot_allows_aggregate_ack_without_per_device_ledger",
            "source_relative": "snapshot_reference.py",
            "old": "if irq.device_effect_presence is AckPresence.PRESENT and not irq.device_effects:",
            "new": "if False and irq.device_effect_presence is AckPresence.PRESENT and not irq.device_effects:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_present_aggregate_ack_effect_requires_per_device_ledger"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_aggregate_ack_without_per_device_ledger"
        },
        {
            "name": "B_snapshot_allows_live_older_deadline_generation",
            "source_relative": "snapshot_reference.py",
            "old": "if any(\n            item.state not in (\n                DeadlineState.CANCELLED, DeadlineState.SUPERSEDED,",
            "new": "if False and any(\n            item.state not in (\n                DeadlineState.CANCELLED, DeadlineState.SUPERSEDED,",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_same_deadline_identity_preserves_terminal_and_new_generations"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_live_older_deadline_generation"
        },
        {
            "name": "B_snapshot_closes_watermark_through_pending_cancellation",
            "source_relative": "snapshot_reference.py",
            "old": "if state.watermark is not None and cancellation.at_common <= state.watermark:",
            "new": "if False and state.watermark is not None and cancellation.at_common <= state.watermark:",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_unresolved_suppressing_cancellation_prevents_watermark_closure",
            "expected_failure_fragment": "R2-MUTATION: B_snapshot_closes_watermark_through_pending_cancellation"
        },
        {
            "name": "B_snapshot_skips_profile_owned_deadline_phase_evidence_validation",
            "source_relative": "snapshot_reference.py",
            "old": (
                '        phase_error = _phase_observation_error(\n'
                '            state,\n'
                '            relation_id=deadline.phase_relation_id,\n'
                '            phase_order=deadline.phase_order,\n'
                '            evidence_id=deadline.phase_evidence,\n'
                '            phase_profile=deadline.phase_profile,\n'
                '            phase_profile_revision=deadline.phase_profile_revision,\n'
                '            scope="deadline_watermark_group",\n'
                '        )'
            ),
            "new": "        phase_error = None",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_deadline_phase_microstep_and_owner_effect_metadata_are_validated"
            ),


            "expected_failure_fragment": "R2-MUTATION: snapshot must validate deadline phase profile revision"
        },


        {
            "name": "A_reference_accepts_phase_evidence_from_unregistered_source_domain",
            "source_relative": "chronos_reference.py",
            "old": "or binding.source_domain not in relation.source_domains",
            "new": "or False",
            "target_test": "test_partial_order.R2T07PartialOrderTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase evidence source domain must belong to relation"
        },
        {
            "name": "A_reference_accepts_empty_phase_relation_scopes",
            "source_relative": "chronos_reference.py",
            "old": "or not relation.scopes",
            "new": "or False",
            "target_test": "test_partial_order.R2T07PartialOrderTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase relation scopes must be non-empty"
        },
        {
            "name": "A_reference_accepts_empty_phase_relation_source_domains",
            "source_relative": "chronos_reference.py",
            "old": "or not relation.source_domains",
            "new": "or False",
            "target_test": "test_partial_order.R2T07PartialOrderTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase relation source domains must be non-empty"
        },
        {
            "name": "A_reference_accepts_empty_phase_evidence_scopes",
            "source_relative": "chronos_reference.py",
            "old": "or not isinstance(binding.scopes, frozenset) or not binding.scopes",
            "new": "or not isinstance(binding.scopes, frozenset) or False",
            "target_test": "test_partial_order.R2T07PartialOrderTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase evidence binding scopes must be non-empty"
        },
        {
            "name": "B_snapshot_accepts_empty_phase_relation_scopes",
            "source_relative": "snapshot_reference.py",
            "old": "or not relation.scopes",
            "new": "or False",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase relation scopes must be non-empty"
        },
        {
            "name": "B_snapshot_accepts_empty_phase_relation_source_domains",
            "source_relative": "snapshot_reference.py",
            "old": "or not relation.source_domains",
            "new": "or False",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase relation source domains must be non-empty"
        },
        {
            "name": "B_snapshot_accepts_phase_evidence_from_unregistered_source_domain",
            "source_relative": "snapshot_reference.py",
            "old": "or binding.source_domain not in relation.source_domains",
            "new": "or False",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase evidence source domain must belong to relation"
        },
        {
            "name": "B_snapshot_accepts_empty_phase_evidence_scopes",
            "source_relative": "snapshot_reference.py",
            "old": "or not binding.scopes",
            "new": "or False",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_phase_registry_requires_nonempty_scopes_and_source_domains",
            "expected_failure_fragment": "R2-MUTATION: phase evidence binding scopes must be non-empty"
        },
        {
            "name": "B_snapshot_accepts_missing_required_component_payload",
            "source_relative": "snapshot_reference.py",
            "old": "if not set(state.required_components).issubset(component_ids):",
            "new": "if False and not set(state.required_components).issubset(component_ids):",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_missing_required_component_payload_is_unsupported_without_artifact"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_missing_required_component_payload"
        },
        {
            "name": "B_snapshot_ignores_component_payload_digest_mismatch",
            "source_relative": "snapshot_reference.py",
            "old": "or hashlib.sha256(payload.payload_bytes).hexdigest() != payload.payload_sha256",
            "new": "or False and hashlib.sha256(payload.payload_bytes).hexdigest() != payload.payload_sha256",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_component_payload_digest_version_and_profile_revision_are_validated"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_ignores_component_payload_digest_mismatch"
        },
        {
            "name": "B_snapshot_ignores_component_profile_revision_mismatch",
            "source_relative": "snapshot_reference.py",
            "old": "or payload.profile_revision != state.profile_revision",
            "new": "or False and payload.profile_revision != state.profile_revision",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_component_payload_digest_version_and_profile_revision_are_validated"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_ignores_component_profile_revision_mismatch"
        },
        {
            "name": "B_snapshot_allows_pending_microstep_at_closed_watermark",
            "source_relative": "snapshot_reference.py",
            "old": "or (state.watermark is not None and microstep.at_common <= state.watermark)",
            "new": "or False and (state.watermark is not None and microstep.at_common <= state.watermark)",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_microstep_rejects_stale_invalid_and_cross_line_records"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_allows_pending_microstep_at_closed_watermark"
        },
        {
            "name": "B_snapshot_accepts_pending_microstep_from_parent_line",
            "source_relative": "snapshot_reference.py",
            "old": "or microstep.causal_line_id != state.causal_line_id",
            "new": "or False and microstep.causal_line_id != state.causal_line_id",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_microstep_rejects_stale_invalid_and_cross_line_records"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_pending_microstep_from_parent_line"
        },
        {
            "name": "B_snapshot_restore_drops_pending_microsteps",
            "source_relative": "snapshot_reference.py",
            "old": "pending_microsteps=tuple(\n            replace(item, causal_line_id=child_line)\n            for item in artifact.state.pending_microsteps\n        ),",
            "new": "pending_microsteps=(),",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_microsteps_round_trip_and_are_renewed_on_restore_forks",
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_microstep_payload_is_preserved_across_idempotent_restore_retry",
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_restore_drops_pending_microsteps"
        },
        {
            "name": "B_snapshot_accepts_ambiguous_same_time_replay_entries",
            "source_relative": "snapshot_reference.py",
            "old": "if (\n                any(order is None for order in orders)\n                or len(set(orders)) != len(orders)\n                or orders != tuple(sorted(orders))\n            ):",
            "new": "if False and (\n                any(order is None for order in orders)\n                or len(set(orders)) != len(orders)\n                or orders != tuple(sorted(orders))\n            ):",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_replay_log_rejects_ambiguous_or_noncanonical_same_time_order"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_ambiguous_same_time_replay_entries"
        },
        {
            "name": "B_snapshot_accepts_replay_log_with_wrong_rom_identity",
            "source_relative": "snapshot_reference.py",
            "old": "or log.rom_sha256 != state.rom_sha256",
            "new": "or False and log.rom_sha256 != state.rom_sha256",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_replay_log_identity_must_match_machine_rom_initial_state_and_contract"
            ),


            "expected_failure_fragment": "R2-MUTATION: B_snapshot_accepts_replay_log_with_wrong_rom_identity"
        },
        {
            "name": "B_snapshot_accepts_replay_owner_outside_participants",
            "source_relative": "snapshot_reference.py",
            "old": "or item.owner not in item.participants",
            "new": "or False and item.owner not in item.participants",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_replay_log_owner_must_be_a_declared_participant"
            ),


            "expected_failure_fragment": "R2-MUTATION: replay owner must belong to declared participants"
        },
        {
            "name": "B_snapshot_allows_committed_effects_in_cancelled_deadline",
            "source_relative": "snapshot_reference.py",
            "old": "if deadline.state in (DeadlineState.CANCELLED, DeadlineState.SUPERSEDED) and deadline.committed_effects:",
            "new": "if False and deadline.state in (DeadlineState.CANCELLED, DeadlineState.SUPERSEDED) and deadline.committed_effects:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_cancelled_and_superseded_deadlines_reject_committed_effects_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: terminal deadline cannot retain committed effects"
        },
        {
            "name": "B_snapshot_allows_committed_effects_in_cancelled_transaction",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.state is TransactionState.CANCELLED and tx.committed_effects:",
            "new": "if False and tx.state is TransactionState.CANCELLED and tx.committed_effects:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_cancelled_transaction_rejects_committed_effects_atomically"
            ),


            "expected_failure_fragment": "R2-MUTATION: cancelled transaction cannot retain committed effects"
        },
        {
            "name": "B_deadline_ignores_profile_owned_strict_phase_edge",
            "source_relative": "deadline_reference.py",
            "old": "if (left_order, right_order) in relation.precedes:",
            "new": "if False and (left_order, right_order) in relation.precedes:",
            "target_test": (
                "test_partial_order.R2T07PartialOrderTests."
                "test_profile_owned_phase_relation_orders_noncommutative_deadlines"
            ),


            "expected_failure_fragment": "R2-MUTATION: profile-owned strict phase edge must order non-commutative deadlines"
        },
        {
            "name": "B_replay_batch_skips_full_batch_prevalidation",
            "source_relative": "replay_reference.py",
            "old": "structural = _prevalidate_batch_structure(state, events)",
            "new": "structural = None",
            "target_test": "test_replay.R2T12ReplayTests.test_batch_structure_precedes_resource_capacity_preflight",
            "expected_failure_fragment": "R2-MUTATION: full-batch structural validation must precede capacity preflight"
        },
        {
            "name": "B_replay_batch_ignores_resource_exhaustion",
            "source_relative": "replay_reference.py",
            "old": "if reservation.code is not ResourceCode.OK:",
            "new": "if reservation.code is ResourceCode.INVALID_INPUT or reservation.code is ResourceCode.INVARIANT_VIOLATION:",
            "target_test": "test_replay.R2T12ReplayTests.test_batch_resource_exhaustion_rejects_whole_batch_atomically",


            "expected_failure_fragment": "R2-MUTATION: B_replay_batch_ignores_resource_exhaustion"
        },
        {
            "name": "B_snapshot_accepts_replay_participant_set_mismatch",
            "source_relative": "snapshot_reference.py",
            "old": "or set(item.participants) != set(contract.participants)",
            "new": "or False",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_replay_log_entries_must_match_profile_input_contract_exactly",


            "expected_failure_fragment": "R2-MUTATION: replay entry must match the profile input-class participant set"
        },
        {
            "name": "B_snapshot_restore_ignores_profile_input_contract_drift",
            "source_relative": "snapshot_reference.py",
            "old": "if artifact.state.input_contracts != active_state.input_contracts:",
            "new": "if False:",
            "target_test": "test_snapshot.R2T11SnapshotTests.test_restore_rejects_profile_input_contract_drift_atomically",


            "expected_failure_fragment": "R2-MUTATION: restore must match active profile input contracts"
        },
        {
            "name": "B_replay_accept_batch_accepts_malformed_resource_effect_ledger",
            "source_relative": "resource_reference.py",
            "old": "    if not _reservation_effects_consistent(ledger):",
            "new": "    if False:",

            "target_test": (
                "test_resource.R2T15ResourceTests."
                "test_reserved_effects_must_match_pending_and_committed_ledger",
                "test_replay.R2T12ReplayTests."
                "test_batch_rejects_malformed_resource_effect_ledger_atomically",
            ),
            "expected_failure_fragment": "R2-MUTATION: reservation effects must be represented exactly once",
        },
        {
            "name": "A_deadline_accepts_malformed_input_participant_declaration",
            "source_relative": "deadline_reference.py",
            "old": "if not isinstance(state.input_participants, tuple):",
            "new": "if False and not isinstance(state.input_participants, tuple):",
            "target_test": "test_deadlines.R2AUD004ReplacementParticipantClassTests.test_malformed_replacement_participant_declaration_is_invalid",
            "expected_failure_fragment": "R2-MUTATION: malformed replacement participant declaration must be invalid"
        },

        {
            "name": "A_deadline_accepts_duplicate_preconstructed_effect_identity",
            "source_relative": "deadline_reference.py",
            "old": "if len(effect_ids) != len(set(effect_ids)):",
            "new": "if False and len(effect_ids) != len(set(effect_ids)):",
            "target_test": "test_deadlines.R2DeadlineEffectIdentityTests.test_preconstructed_duplicate_effect_id_book_is_rejected_without_mutation",
            "expected_failure_fragment": "R2-MUTATION: preconstructed duplicate effect identities must be rejected"
        },
        {
            "name": "A_deadline_publication_reuses_effect_identity",
            "source_relative": "deadline_reference.py",
            "old": "if any(item.effect_id == effect_id for item in book.deadlines):",
            "new": "if False and any(item.effect_id == effect_id for item in book.deadlines):",
            "target_test": "test_deadlines.R2DeadlineEffectIdentityTests.test_publication_rejects_duplicate_effect_identity_without_mutation",
            "expected_failure_fragment": "R2-MUTATION: duplicate effect identity must be rejected at publication"
        },
        {
            "name": "A_deadline_replacement_reuses_successor_effect_identity",
            "source_relative": "deadline_reference.py",
            "old": "if any(item.effect_id == new_effect_id for item in book.deadlines):",
            "new": "if False and any(item.effect_id == new_effect_id for item in book.deadlines):",
            "target_test": "test_deadlines.R2DeadlineEffectIdentityTests.test_replacement_rejects_duplicate_successor_effect_identity_without_mutation",
            "expected_failure_fragment": "R2-MUTATION: duplicate successor effect identity must be rejected at replacement"
        },
        {
            "name": "B_replay_restore_ignores_snapshot_cursor",
            "source_relative": "replay_resume_reference.py",
            "old": "applied_ids=consumed_ids,",
            "new": "applied_ids=(),",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_accepted_replay_prefix_survives_capture_restore_and_same_replay_resume",
            "expected_failure_fragment": "R2-MUTATION: restored replay cursor must bind the consumed log prefix"
        },
        {
            "name": "B_replay_restore_ignores_snapshot_effect_ledger",
            "source_relative": "replay_resume_reference.py",
            "old": "virtual_effects=virtual_effects,",
            "new": "virtual_effects=(),",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_accepted_replay_prefix_survives_capture_restore_and_same_replay_resume",
            "expected_failure_fragment": "R2-MUTATION: restored effect ledger must bind the consumed log prefix"
        },
        {
            "name": "B_snapshot_restore_ignores_active_replay_id",
            "source_relative": "snapshot_reference.py",
            "old": "or active_state.replay_id != artifact.state.replay_id",
            "new": "or False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_rejects_active_machine_with_different_replay_id",
            "expected_failure_fragment": "R2-MUTATION: restore must reject a snapshot from another replay ID"
        },
        {
            "name": "B_replay_bridge_accepts_missing_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "if identity is None:",
            "new": "if False and identity is None:",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_missing_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject missing replay identity"
        },
        {
            "name": "A_replay_accepts_malformed_replay_identity",
            "source_relative": "replay_reference.py",
            "old": "if identity is not None:",
            "new": "if False and identity is not None:",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_replay_rejects_malformed_identity",
            "expected_failure_fragment": "R2-MUTATION: malformed replay identity must be invalid"
        },
        {
            "name": "B_replay_bridge_ignores_replay_id_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "identity.replay_id != restored_machine.replay_id",
            "new": "False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_foreign_admission_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject"
        },
        {
            "name": "B_replay_bridge_ignores_rom_hash_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "or identity.rom_sha256 != restored_machine.rom_sha256",
            "new": "or False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_foreign_admission_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject"
        },
        {
            "name": "B_replay_bridge_ignores_initial_state_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "or identity.initial_state_sha256 != restored_machine.initial_state_sha256",
            "new": "or False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_foreign_admission_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject"
        },
        {
            "name": "B_replay_bridge_ignores_contract_version_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "or identity.contract_version != restored_machine.contract_version",
            "new": "or False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_foreign_admission_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject"
        },
        {
            "name": "B_replay_bridge_ignores_model_version_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "or identity.model_version != restored_machine.model_version",
            "new": "or False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_foreign_admission_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject"
        },
        {
            "name": "B_replay_bridge_ignores_profile_revision_identity",
            "source_relative": "replay_resume_reference.py",
            "old": "or identity.profile_revision != restored_machine.profile_revision",
            "new": "or False",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_foreign_admission_identity",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject"
        },

        {
            "name": "B_replay_bridge_accepts_sibling_line_admission_state",
            "source_relative": "replay_resume_reference.py",
            "old": "if admission_state.causal_line_id != source_snapshot.state.causal_line_id:",
            "new": "if False and admission_state.causal_line_id != source_snapshot.state.causal_line_id:",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_forks_admission_state_onto_distinct_causal_lines",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject admission state rebound to a sibling causal line"
        },
        {
            "name": "B_replay_bridge_accepts_machine_from_wrong_causal_line",
            "source_relative": "replay_resume_reference.py",
            "old": "if restored_machine != expected_restored_machine:",
            "new": "if False:",
            "target_test": "test_replay_snapshot_integration.R2T11T12ReplaySnapshotCompositionTests.test_restore_bridge_rejects_machine_from_other_causal_line",
            "expected_failure_fragment": "R2-MUTATION: bridge must reject machine state from another causal line"
        },
    )
    results = [run_mutant(**mutant) for mutant in mutants]
    report = {
        "schema_version": 2,
        "suite": "SUN CHRONOS R2 temporal and snapshot integrity mutation checks",
        "mutants": results,
        "status": (
            "PASS"
            if all(item["status"] == "KILLED" for item in results)
            else "FAIL"
        ),
    }
    print(json.dumps(report, sort_keys=True, separators=(",", ":")))
    return 0 if report["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
