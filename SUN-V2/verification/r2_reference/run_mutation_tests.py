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


def run_mutant(
    *,
    name: str,
    source_relative: str,
    old: str,
    new: str,
    target_test: str,
) -> dict[str, object]:
    """Run one targeted regression against an isolated mutated reference module."""
    source = HERE / source_relative
    original = source.read_text(encoding="utf-8")
    occurrences = original.count(old)
    if occurrences != 1:
        return {
            "name": name,
            "status": "BLOCKED",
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
        # Copy the complete reference fixture set, not only Python modules.
        # CSV vector fixtures are read by unittest cases during mutation runs.
        for asset in HERE.iterdir():
            if asset.is_file():
                shutil.copy2(asset, destination / asset.name)
        mutant_path = destination / source.name
        mutant_path.write_text(mutated, encoding="utf-8", newline="\n")
        completed = subprocess.run(
            [sys.executable, "-m", "unittest", "-v"],
            cwd=destination,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )
    output = completed.stdout + completed.stderr
    target_name = target_test.rsplit(".", 1)[-1]
    target_marker = f"FAIL: {target_name} ("
    target_position = output.find(target_marker)
    next_failure = (
        output.find("\nFAIL: ", target_position + 1)
        if target_position >= 0 else -1
    )
    target_failure = (
        output[target_position:next_failure if next_failure >= 0 else None]
        if target_position >= 0 else ""
    )
    expected_assertion = target_position >= 0 and "AssertionError" in target_failure
    failure_lines = [
        line.strip() for line in output.splitlines()
        if line.startswith(("FAIL: ", "ERROR: "))
    ]
    error_lines = [line for line in failure_lines if line.startswith("ERROR: ")]
    other_failure_lines = [
        line for line in failure_lines
        if line.startswith("FAIL: ") and not line.startswith(target_marker)
    ]
    killed = completed.returncode != 0 and expected_assertion and not error_lines
    if killed:
        status = "KILLED"
    elif completed.returncode == 0:
        status = "SURVIVED"
    else:
        # Test errors or a non-assertion target failure make the execution
        # inconclusive. Additional FAILs are retained as collateral effects
        # of the same mutation; the named target assertion remains decisive.
        status = "BLOCKED"
    diagnostic_lines = [
        line.strip()
        for line in output.splitlines()
        if "FAIL:" in line or "ERROR:" in line or "AssertionError:" in line
    ]
    return {
        "name": name,
        "status": status,
        "failure_tests": failure_lines,
        "error_tests": error_lines,
        "unrelated_failure_tests": other_failure_lines,
        "source": source_relative,
        "target_test": target_test,
        "scope": "full unittest discovery suite",
        "tests_run": next(
            (line.strip() for line in output.splitlines()
             if line.strip().startswith("Ran ")),
            None,
        ),
        "mutant_sha256": sha256(mutated.encode("utf-8")),
        "exit_code": completed.returncode,
        "first_divergence": diagnostic_lines[:3],
        "target_test_failed_by_assertion": expected_assertion,
        "target_test_failure_excerpt": target_failure[-1800:],
        "trace": ["full-suite", target_test],
        "minimal_state": {
            "kind": "hand-authored deterministic contract fixture",
            "test_id": target_test,
            "reduction": "the named test is the minimal fixture for this mutation",
        },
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
        },
        {
            "name": "B_replay_accepts_incremental_same_time_without_stable_order",
            "source_relative": "replay_reference.py",
            "old": "if not _same_time_append_is_deterministic(state.accepted, event):",
            "new": "if False and not _same_time_append_is_deterministic(state.accepted, event):",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_incremental_noncommutative_same_time_inputs_require_logical_order"
            ),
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
        },
        {
            "name": "B_replay_accepts_log_outside_profile_participant_contract",
            "source_relative": "replay_reference.py",
            "old": "if (\n            contract is None\n            or event.owner not in contract.participants\n            or set(event.participants) != set(contract.participants)\n        ):",
            "new": "if False and (\n            contract is None\n            or event.owner not in contract.participants\n            or set(event.participants) != set(contract.participants)\n        ):",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_accepted_log_must_match_profile_participant_contract"
            ),
        },
        {
            "name": "B_replay_accepts_applied_ids_out_of_accepted_order",
            "source_relative": "replay_reference.py",
            "old": "if state.applied_ids != expected_applied_ids:",
            "new": "if False and state.applied_ids != expected_applied_ids:",
            "target_test": (
                "test_replay.R2T12ReplayTests."
                "test_applied_input_order_must_match_accepted_sequence"
            ),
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
        },
        {
            "name": "B_snapshot_allows_pre_dispatch_deadline_commits",
            "source_relative": "snapshot_reference.py",
            "old": "if deadline.state in (DeadlineState.SCHEDULED, DeadlineState.CLAIMED) and deadline.committed_effects:",
            "new": "if False and deadline.state in (DeadlineState.SCHEDULED, DeadlineState.CLAIMED) and deadline.committed_effects:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_scheduled_and_claimed_deadlines_reject_committed_effects_atomically"
            ),
        },
        {
            "name": "B_snapshot_allows_pending_ack_commit_at_closed_watermark",
            "source_relative": "snapshot_reference.py",
            "old": "and irq.commit_at_common <= state.watermark",
            "new": "and False and irq.commit_at_common <= state.watermark",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_ack_commit_cannot_cross_closed_watermark"
            ),
        },
        {
            "name": "B_snapshot_allows_pending_ack_commit_without_active_acknowledge",
            "source_relative": "snapshot_reference.py",
            "old": "if irq.device_effect_commit is AckCommit.PENDING and not irq.acknowledge_active:",
            "new": "if False and irq.device_effect_commit is AckCommit.PENDING and not irq.acknowledge_active:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_pending_ack_commit_requires_active_acknowledge_atomically"
            ),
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
        },
        {
            "name": "B_snapshot_accepts_acknowledge_without_accepted_int",
            "source_relative": "snapshot_reference.py",
            "old": "if (irq.acknowledge_active or irq.vector_sampled is not None) and irq.accepted != \"INT\":",
            "new": "if False and (irq.acknowledge_active or irq.vector_sampled is not None) and irq.accepted != \"INT\":",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_acknowledge_and_vector_sample_require_accepted_int_atomically"
            ),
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
        },
        {
            "name": "B_snapshot_allows_created_transaction_consumed_progress",
            "source_relative": "snapshot_reference.py",
            "old": "if tx.state is TransactionState.CREATED and tx.progress_common != 0:",
            "new": "if False and tx.state is TransactionState.CREATED and tx.progress_common != 0:",
            "target_test": (
                "test_snapshot.R2T11SnapshotTests."
                "test_created_transaction_rejects_consumed_progress_atomically"
            ),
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
        },
        {
            "name": "B_restore_does_not_advance_token_generation",
            "source_relative": "dispatch_cycle_reference.py",
            "old": "generation = snapshot.cycle.cycle_generation + 1",
            "new": "generation = snapshot.cycle.cycle_generation",
            "target_test": (
                "test_dispatch_cycle.R2T14DispatchProvenanceTests."
                "test_snapshot_restore_preserves_dispatch_and_invalidates_old_token"
            ),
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
