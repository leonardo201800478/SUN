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


def _failure_test_id(line: str) -> str | None:
    """Extract unittest's fully qualified test ID, ignoring subTest suffixes."""
    if not line.startswith(("FAIL: ", "ERROR: ")):
        return None
    opening = line.find("(")
    closing = line.find(")", opening + 1)
    if opening < 0 or closing < 0:
        return None
    identity = line[opening + 1:closing].strip()
    return identity or None


def _failure_blocks(output: str) -> list[tuple[str, str | None, str]]:
    """Return unittest failure blocks with their exact test IDs."""
    lines = output.splitlines()
    records = []
    for index, line in enumerate(lines):
        if not line.startswith(("FAIL: ", "ERROR: ")):
            continue
        end = next(
            (position for position in range(index + 1, len(lines))
             if lines[position].startswith(("FAIL: ", "ERROR: "))),
            len(lines),
        )
        records.append((line, _failure_test_id(line), "\n".join(lines[index:end])))
    return records


def _valid_expected_failure_fragment(value: object) -> bool:
    """Return whether a mutation has a non-empty assertion discriminator."""
    return type(value) is str and bool(value.strip())


def _classify_mutation_output(
    output: str, returncode: int, target_ids: set[str] | str,
    expected_failure_fragment: str,
) -> dict[str, object]:
    """Require every exact target test to fail on its expected assertion."""
    if isinstance(target_ids, str):
        target_ids = {target_ids}
    records = _failure_blocks(output)
    failures = [record for record in records if record[0].startswith("FAIL: ")]
    errors = [record for record in records if record[0].startswith("ERROR: ")]
    target_failures = [record for record in failures if record[1] in target_ids]
    unrelated_failures = [record for record in failures if record[1] not in target_ids]
    failed_target_ids = {record[1] for record in target_failures}
    target_assertion = bool(target_ids) and target_ids.issubset(failed_target_ids) and all(
        "AssertionError" in record[2]
        and expected_failure_fragment in record[2]
        for record in target_failures
    )
    if returncode == 0:
        status = "SURVIVED"
    elif errors or any("AssertionError" not in record[2] for record in target_failures):
        status = "ERROR"
    elif unrelated_failures:
        status = "BLOCKED"
    elif target_assertion:
        status = "KILLED"
    else:
        status = "BLOCKED"
    return {
        "status": status,
        "target_test_failed_by_assertion": target_assertion,
        "target_failure_test_ids": sorted(failed_target_ids),
        "target_assertion_failures": len(target_failures),
        "error_tests": [record[0] for record in errors[:10]],
        "unrelated_failure_tests": [record[0] for record in unrelated_failures[:10]],
        "unrelated_failure_excerpts": [
            record[2][-1400:] for record in unrelated_failures[:10]
        ],
        "target_failure_excerpt": "\n".join(record[2] for record in target_failures)[-1800:],
        "expected_failure_fragment": expected_failure_fragment,
    }


def run_mutant(
    *,
    name: str,
    source_relative: str,
    old: str,
    new: str,
    target_test: str | tuple[str, ...],
    expected_failure_fragment: str | None = None,
) -> dict[str, object]:
    """Run one targeted regression against an isolated mutated reference module."""
    if not _valid_expected_failure_fragment(expected_failure_fragment):
        return {
            "name": name,
            "status": "INVALID",
            "reason": "expected_failure_fragment must be a non-empty assertion discriminator",
            "source": source_relative,
            "target_test": target_test,
        }
    target_tests = target_test if isinstance(target_test, tuple) else (target_test,)
    target_ids = []
    for item in target_tests:
        parts = item.rsplit(".", 2)
        if len(parts) != 3 or any(not part.strip() for part in parts):
            return {
                "name": name,
                "status": "INVALID",
                "reason": "target_test must contain fully qualified module.Class.test_method IDs",
                "source": source_relative,
                "target_test": target_test,
            }
        target_ids.append(item)
    source = HERE / source_relative
    original = source.read_text(encoding="utf-8")
    occurrences = original.count(old)
    if occurrences != 1:
        return {
            "name": name,
            "status": "INVALID",
            "reason": f"expected one mutation anchor, found {occurrences}",
            "source": source_relative,
            "target_test": target_test,
        }
    mutated = original.replace(old, new, 1)
    environment = os.environ.copy()
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    environment["PYTHONHASHSEED"] = "0"
    with tempfile.TemporaryDirectory(prefix="sun-r2-mutant-") as temporary:
        destination = Path(temporary)
        for asset in HERE.iterdir():
            if asset.is_file():
                shutil.copy2(asset, destination / asset.name)
        mutant_path = destination / source.name
        mutant_path.write_text(mutated, encoding="utf-8", newline="\n")
        completed = subprocess.run(
            [sys.executable, "-m", "unittest", "-v", *target_tests],
            cwd=destination,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )
    output = completed.stdout + completed.stderr
    classified = _classify_mutation_output(
        output, completed.returncode, set(target_ids), expected_failure_fragment
    )
    failure_lines = [
        line.strip() for line in output.splitlines()
        if line.startswith(("FAIL: ", "ERROR: "))
    ]
    return {
        "name": name,
        "source": source_relative,
        "target_test": target_test,
        "scope": "declared discriminating target tests only",
        "tests_run": next(
            (line.strip() for line in output.splitlines()
             if line.strip().startswith("Ran ")),
            None,
        ),
        "mutant_sha256": sha256(mutated.encode("utf-8")),
        "exit_code": completed.returncode,
        "failure_tests": failure_lines,
        "first_divergence": classified["target_failure_excerpt"].splitlines()[:3],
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
