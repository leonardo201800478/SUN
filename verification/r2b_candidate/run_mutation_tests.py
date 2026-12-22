"""Targeted mutation checks for CHRONOS R2 temporal and dispatch contracts."""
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
    source_relative: str = "deadline_reference.py",
    old: str,
    new: str,
    target_test: str | tuple[str, ...],
    expected_failure_fragment: str | None = None,
) -> dict[str, object]:
    """Run one validated mutation against an isolated candidate test suite."""
    invalid = None
    if type(name) is not str or not name.strip():
        invalid = "mutant name must be non-empty text"
    elif not _valid_expected_failure_fragment(expected_failure_fragment):
        invalid = "expected_failure_fragment must be a non-empty assertion discriminator"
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
    source = HERE / source_rel
    if invalid is None and not source.is_file():
        invalid = "mutation source file does not exist"
    original = ""
    mutated = ""
    if invalid is None:
        try:
            original = source.read_text(encoding="utf-8")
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
            "source": source_relative,
            "target_test": target_test,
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
            (destination / source.name).write_text(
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
            "source": source_relative,
            "target_test": target_test,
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
        "source": source_relative,
        "target_test": target_test,
        "scope": "declared fully-qualified target tests",
        "tests_run": report.get("tests_run", 0) if report else None,
        "mutant_sha256": sha256(mutated.encode("utf-8")),
        "exit_code": returncode,
        "runner_diagnostic": diagnostic,
        "first_divergence": classified.get("target_failure_excerpt", "").splitlines()[:3],
        "minimal_state": {
            "kind": "hand-authored deterministic contract fixture",
            "test_id": list(target_tests),
            "reduction": "the named test is the minimal fixture for this mutation",
        },
        **classified,
    }


def main() -> int:
    """Execute every required mutant and emit a machine-readable report."""
    mutants = (
        {
            "name": "C_equals_D_is_not_strictly_before_deadline",
            "source_relative": "deadline_reference.py",
            "old": "if request.at_common < deadline.at_common:",
            "new": "if request.at_common <= deadline.at_common:",
            "target_test": (
                "test_deadlines.R2BCancellationRaceTests."
                "test_preconstructed_pending_cancellation_must_precede_deadline"
            ),
            "expected_failure_fragment": "R2B-MUTATION: C_equals_D_is_not_strictly_before_deadline"
        },
        {
            "name": "C_equals_D_unknown_is_not_late_input",
            "source_relative": "deadline_reference.py",
            "old": "book, DeadlineCode.INDETERMINATE, phase_detail,",
            "new": "book, DeadlineCode.LATE_INPUT, phase_detail,",
            "target_test": (
                "test_deadlines.R2BCancellationRaceTests."
                "test_cancel_at_deadline_without_causal_relation_is_indeterminate"
            ),
            "expected_failure_fragment": "R2B-MUTATION: C_equals_D_unknown_is_not_late_input"
        },
        {
            "name": "A_replay_accepts_multiple_applicable_parent_child_relations",
            "source_relative": "dispatch_cycle_reference.py",
            "old": (
                'if len(applicable_relations) != 1:\n'
                '            return (\n'
                '                DeadlineCode.INDETERMINATE,\n'
                '                "ancestry receipt requires exactly one applicable '
                'profile-owned parent/child declaration",'
            ),
            "new": (
                'if len(applicable_relations) == 0:\n'
                '            return (\n'
                '                DeadlineCode.INDETERMINATE,\n'
                '                "ancestry receipt requires exactly one applicable '
                'profile-owned parent/child declaration",'
            ),
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_replay_rejects_multiple_applicable_parent_child_relations"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_accepts_multiple_applicable_parent_child_relations"
        },
        {
            "name": "A_replay_ignores_parent_owner_binding",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "and parent_event.owner in item.parent_owners",
            "new": "and True",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_replay_authenticates_parent_owner_and_relation_descriptor"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_ignores_parent_owner_binding"
        },
        {
            "name": "A_replay_ignores_emission_parent_identity_binding",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "context[0] != parent_key",
            "new": "False",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_replay_rejects_emission_parent_identity_mismatch"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_ignores_emission_parent_identity_binding"
        },
        {
            "name": "A_replay_accepts_duplicate_parent_links",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "or len(cycle.parent_links) != len(emitted_parents)",
            "new": "or False",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_snapshot_rejects_duplicate_parent_links_atomically"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_accepts_duplicate_parent_links"
        },
        {
            "name": "A_replay_ignores_recorded_relation_shape",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "if _dispatch_relation_shape(relation) != emission[10]:",
            "new": "if False and _dispatch_relation_shape(relation) != emission[10]:",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_replay_authenticates_parent_owner_and_relation_descriptor"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_ignores_recorded_relation_shape"
        },
        {
            "name": "A_replay_ignores_recorded_profile_revision",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "or relation.profile_revision != emission[9]",
            "new": "or False",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_replay_rejects_child_receipt_from_another_profile_revision"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_ignores_recorded_profile_revision"
        },
        {
            "name": "A_replay_ignores_recorded_relation_identity",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "if relation.relation_id != emission[7]:",
            "new": "if False and relation.relation_id != emission[7]:",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_replay_rejects_wrong_parent_child_relation_receipt_identity"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_replay_ignores_recorded_relation_identity"
        },
        {
            "name": "A_commutativity_bypasses_ancestry_authentication",
            "source_relative": "dispatch_cycle_reference.py",
            "old": (
                "if _is_ancestor(cycle, left_key, right_key) or "
                "_is_ancestor(cycle, right_key, left_key):"
            ),
            "new": "if False:",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_commutative_ancestry_requires_matching_relation_receipt"
            ),
            "expected_failure_fragment": "R2B-MUTATION: A_commutativity_bypasses_ancestry_authentication"
        },
        {
            "name": "B_finish_retains_consumed_token",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "active_tokens=tuple(item for item in updated.active_tokens if item != token),",
            "new": "active_tokens=updated.active_tokens,",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_dispatch_token_is_single_use_and_child_rejection_is_atomic"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_finish_retains_consumed_token"
        },
        {
            "name": "B_restore_allows_interleaved_dispatch",
            "source_relative": "dispatch_cycle_reference.py",
            "old": 'if pending_renewals and action != "renew":',
            "new": "if False:",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_restore_renewal_batch_cannot_be_interleaved_with_dispatch"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_allows_interleaved_dispatch"
        },
        {
            "name": "B_restore_resets_sequential_token_allocator",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "snapshot.cycle, cycle_generation=generation, restore_epoch=restore_epoch,\n        active_tokens=tokens,",
            "new": "snapshot.cycle, cycle_generation=generation, restore_epoch=restore_epoch, next_token_id=1,\n        active_tokens=tokens,",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_restore_does_not_reset_sequential_token_allocator"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_resets_sequential_token_allocator"
        },
        {
            "name": "B_restore_reuses_snapshot_restore_epoch",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "restore_epoch = active_cycle.restore_epoch + 1",
            "new": "restore_epoch = snapshot.cycle.restore_epoch + 1",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_restore_of_older_snapshot_cannot_reuse_prior_restore_generation"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_reuses_snapshot_restore_epoch"
        },
        {
            "name": "B_restore_resurrects_cancelled_terminal_deadline",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "active_tokens=tokens,",
            "new": "event_states=tuple((identity, generation, DispatchEventStatus.PENDING if status is DispatchEventStatus.CANCELLED else status) for identity, generation, status in snapshot.cycle.event_states), active_tokens=tokens,",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_restore_preserves_cancelled_terminal_deadline"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_resurrects_cancelled_terminal_deadline"
        },
        {
            "name": "B_snapshot_restore_discards_failed_deadline_state",
            "source_relative": "snapshot_reference.py",
            "old": "restored_state=artifact.state",
            "new": "restored_state=__import__('dataclasses').replace(artifact.state, deadlines=tuple(__import__('dataclasses').replace(item, state=DeadlineState.SCHEDULED) if item.state is DeadlineState.FAILED else item for item in artifact.state.deadlines))",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_failed_deadline_preserves_error_and_partial_effect_ledger"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_snapshot_restore_discards_failed_deadline_state"
        },
        {
            "name": "B_snapshot_accepts_closed_cycle_with_unresolved_claim",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "if cycle.book.watermark_common != cycle.initial_book.watermark_common and any(",
            "new": "if False and cycle.book.watermark_common != cycle.initial_book.watermark_common and any(",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_snapshot_rejects_closed_watermark_with_unresolved_claim"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_snapshot_accepts_closed_cycle_with_unresolved_claim"
        },
        {
            "name": "B_restore_returns_forged_snapshot_cycle_on_validation_error",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "return DispatchEvaluation(active_cycle, code, detail)",
            "new": "return DispatchEvaluation(snapshot.cycle, code, detail)",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_restore_rejects_forged_closed_cycle_without_replacing_active_cycle"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_returns_forged_snapshot_cycle_on_validation_error"
        },
        {
            "name": "B_restore_discards_active_cycle_for_wrong_snapshot_type",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "return DispatchEvaluation(active_cycle, DeadlineCode.INVALID_INPUT, \"dispatch snapshot has an invalid type\")",
            "new": "return DispatchEvaluation(DispatchCycle(DeadlineBook(), Fraction(0), 0, 1, (), ()), DeadlineCode.INVALID_INPUT, \"dispatch snapshot has an invalid type\")",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_restore_wrong_snapshot_type_preserves_active_cycle"
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_discards_active_cycle_for_wrong_snapshot_type"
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
            "expected_failure_fragment": "R2B-MUTATION: B_snapshot_allows_created_transaction_with_applied_markers"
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
            "expected_failure_fragment": "R2B-MUTATION: B_snapshot_accepts_malformed_optional_error_metadata"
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
            "expected_failure_fragment": "R2B-MUTATION: B_snapshot_accepts_invalid_transaction_next_marker"
        },
        {
            "name": "B_restore_does_not_advance_token_generation",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "generation = snapshot.cycle.cycle_generation + 1",
            "new": "generation = snapshot.cycle.cycle_generation",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_snapshot_restore_preserves_dispatch_and_invalidates_old_token",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_active_dispatch_token_rejects_boolean_cycle_generation",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_multiple_snapshot_restores_renew_active_token_generations",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_restore_advances_cycle_generation_without_active_tokens",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_restore_does_not_reset_sequential_token_allocator",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_restore_of_older_snapshot_cannot_reuse_prior_restore_generation",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_restore_preserves_cancelled_terminal_deadline",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_restore_renewal_batch_cannot_be_interleaved_with_dispatch",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_restore_renews_all_active_tokens_in_one_generation",
                "test_dispatch_cycle.R2T14DispatchProvenanceTests.test_snapshot_restore_emission_finish_child_and_replay_as_one_history",
            ),
            "expected_failure_fragment": "R2B-MUTATION: B_restore_does_not_advance_token_generation"
        },
        {
            "name": "B_deadline_accepts_duplicate_preconstructed_effect_identity",
            "source_relative": "deadline_reference.py",
            "old": "if len(effect_ids) != len(set(effect_ids)):",
            "new": "if False and len(effect_ids) != len(set(effect_ids)):",
            "target_test": "test_deadlines.R2DeadlineEffectIdentityTests.test_preconstructed_duplicate_effect_id_book_is_rejected_without_mutation",
            "expected_failure_fragment": "R2-MUTATION: preconstructed duplicate effect identities must be rejected"
        },
        {
            "name": "B_deadline_publication_reuses_effect_identity",
            "source_relative": "deadline_reference.py",
            "old": "if any(item.effect_id == effect_id for item in book.deadlines):",
            "new": "if False and any(item.effect_id == effect_id for item in book.deadlines):",
            "target_test": "test_deadlines.R2DeadlineEffectIdentityTests.test_publication_rejects_duplicate_effect_identity_without_mutation",
            "expected_failure_fragment": "R2-MUTATION: duplicate effect identity must be rejected at publication"
        },
        {
            "name": "B_deadline_replacement_reuses_successor_effect_identity",
            "source_relative": "deadline_reference.py",
            "old": "if any(item.effect_id == new_effect_id for item in book.deadlines):",
            "new": "if False and any(item.effect_id == new_effect_id for item in book.deadlines):",
            "target_test": "test_deadlines.R2DeadlineEffectIdentityTests.test_replacement_rejects_duplicate_successor_effect_identity_without_mutation",
            "expected_failure_fragment": "R2-MUTATION: duplicate successor effect identity must be rejected at replacement"
        },

    )
    results = [run_mutant(**mutant) for mutant in mutants]
    report = {
        "schema_version": 2,
        "suite": "SUN CHRONOS R2 temporal and dispatch contract mutation checks",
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
