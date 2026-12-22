"""R4 adversarial characterization for disposable R3 W08/W09 prototypes.

R4-010 tests enforce the authorized 2026-11-29 disposition C in the disposable
R3 prototype; R4-011 tests enforce candidate-local state/ledger invariants.
The independent R2 reference remains unchanged.
"""
from __future__ import annotations

import hashlib
import unittest
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from r3_candidate_snapshots import (
    SnapshotArtifact,
    SnapshotCode,
    _canonical_payload,
    capture,
    restore,
)
from r3_transaction_core import (
    IrreversibilityBoundary,
    MarkerKind,
    Transaction,
    TransactionBook,
    TxMarker,
    TxSpec,
    TxState,
    apply_irreversibility_boundary,
    cancel,
    commit_effect,
    fail,
    recover,
    reach_next_marker,
    sample_marker,
    start,
    submit,
)


def make_spec(identity: str, marker: TxMarker, *, duration=0, automatic=0, external=0, boundary_declared=False):
    """Build a minimal exact-time transaction descriptor for one marker."""
    boundaries = (IrreversibilityBoundary("boundary", marker.identity, marker.at_common + 1),) if boundary_declared else ()
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="read" if marker.kind is MarkerKind.SAMPLE else "write",
        profile="SMS-NTSC",
        payload="fixture",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(duration),
        automatic_tws=automatic,
        external_tws=external,
        markers=(marker,),
        irreversibility_boundaries=boundaries,
    )


def snapshot_state(
    state: TxState,
    *,
    wait_source=None,
    ready_marker=None,
    sampled=(),
    committed=(),
    failure=None,
    progress_common=Fraction(0),
    boundary_declared=True,
    base_consumed=Fraction(0),
    automatic_tw_consumed=0,
    external_tw_consumed=0,
):
    """Create a structurally valid candidate with one selected transaction state."""
    markers = (
        TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),
        TxMarker("commit", MarkerKind.COMMIT, Fraction(2)),
    )
    boundaries = (IrreversibilityBoundary("commit-boundary", "commit", Fraction(3)),) if boundary_declared else ()
    spec = TxSpec(
        "tx-state",
        0,
        "cpu",
        "vdp",
        "write",
        "SMS-NTSC",
        "payload",
        Fraction(0),
        Fraction(0),
        Fraction(2),
        1,
        1,
        markers,
        boundaries,
    )
    transaction = Transaction(
        spec=spec,
        state=state,
        progress_common=progress_common,
        base_consumed=base_consumed,
        automatic_tw_consumed=automatic_tw_consumed,
        external_tw_consumed=external_tw_consumed,
        ready_marker=ready_marker,
        wait_source=wait_source,
        sampled=sampled,
        committed=committed,
        applied_irreversibility_boundaries=(("commit-boundary", Fraction(3)),) if boundary_declared and "commit" in committed else (),
        failure=failure,
    )
    return AgendaState(transactions=TransactionBook((transaction,)))


class R4_010CommitIrreversibilityCharacterization(unittest.TestCase):
    def test_commit_false_allows_cancel_and_preserves_applied_prefix(self):
        """An applied reversible COMMIT is retained while its pending suffix is cancelled."""
        spec = make_spec(
            "tx-commit-reversible",
            TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),
            duration=2,
        )
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        reached = reach_next_marker(started.book, spec.identity, Fraction(1))
        committed = commit_effect(reached.book, spec.identity, "commit")
        retried = commit_effect(committed.book, spec.identity, "commit")
        cancelled = cancel(retried.book, spec.identity)

        self.assertEqual(committed.code.value, "Ok")
        self.assertIs(retried.book, committed.book)
        self.assertEqual(retried.transaction.committed, ("commit",))
        self.assertEqual(committed.transaction.committed, ("commit",))
        self.assertEqual(cancelled.code.value, "Ok")
        self.assertEqual(cancelled.transaction.state, TxState.CANCELLED)
        self.assertEqual(cancelled.transaction.committed, ("commit",))
        self.assertEqual(cancelled.book.transactions[0].committed, ("commit",))
        self.assertEqual(cancelled.book.transactions[0].state, TxState.CANCELLED)

    def test_explicit_commit_boundary_blocks_cancel_without_mutation(self):
        spec = make_spec(
            "tx-commit-irreversible",
            TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),
            boundary_declared=True,
        )
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        reached = reach_next_marker(started.book, spec.identity, Fraction(1))
        committed = commit_effect(reached.book, spec.identity, "commit")
        boundary = apply_irreversibility_boundary(committed.book, spec.identity, "boundary", Fraction(2))
        cancelled = cancel(boundary.book, spec.identity)

        self.assertEqual(committed.code.value, "Ok")
        self.assertEqual(boundary.code.value, "Ok")
        self.assertEqual(cancelled.code.value, "LateInput")
        self.assertIs(cancelled.book, boundary.book)
        self.assertEqual(cancelled.transaction, boundary.transaction)

    def test_later_irreversible_commit_closes_window_after_reversible_prefix(self):
        spec = TxSpec(
            "tx-mixed-commit",
            0, "cpu", "vdp", "write", "SMS-NTSC", "fixture",
            Fraction(0), Fraction(0), Fraction(3), 0, 0,
            (
                TxMarker("reversible", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("irreversible", MarkerKind.COMMIT, Fraction(2)),
            ),
            (IrreversibilityBoundary("commit-boundary", "irreversible", Fraction(3)),),
        )
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        first_frontier = reach_next_marker(started.book, spec.identity, Fraction(1))
        first_commit = commit_effect(first_frontier.book, spec.identity, "reversible")
        second_frontier = reach_next_marker(first_commit.book, spec.identity, Fraction(2))
        second_commit = commit_effect(second_frontier.book, spec.identity, "irreversible")
        boundary = apply_irreversibility_boundary(second_commit.book, spec.identity, "commit-boundary", Fraction(3))
        cancelled = cancel(boundary.book, spec.identity)

        self.assertEqual(first_commit.code.value, "Ok")
        self.assertEqual(second_commit.code.value, "Ok")
        self.assertEqual(boundary.code.value, "Ok")
        self.assertEqual(second_commit.transaction.committed, ("reversible", "irreversible"))
        self.assertEqual(cancelled.code.value, "LateInput")
        self.assertIs(cancelled.book, boundary.book)
        self.assertEqual(cancelled.transaction.committed, ("reversible", "irreversible"))

    def test_reversible_commit_survives_failure_recovery_then_cancel(self):
        spec = make_spec(
            "tx-recovery-prefix",
            TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),
            duration=2,
        )
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        reached = reach_next_marker(started.book, spec.identity, Fraction(1))
        committed = commit_effect(reached.book, spec.identity, "commit")
        failed = fail(committed.book, spec.identity, "fixture failure")
        recovered = recover(failed.book, spec.identity)
        cancelled = cancel(recovered.book, spec.identity)

        self.assertEqual(failed.code.value, "Ok")
        self.assertEqual(recovered.code.value, "Ok")
        self.assertEqual(cancelled.code.value, "Ok")
        self.assertEqual(cancelled.transaction.committed, ("commit",))
        self.assertEqual(cancelled.transaction.recoveries, 1)

    def test_explicit_sample_boundary_changes_cancel_result(self):
        """R1 §7.3: sampling closes the window only when marked irreversible."""
        outcomes = {}
        for irreversible in (False, True):
            spec = make_spec(
                f"tx-sample-{irreversible}",
                TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),
                boundary_declared=irreversible,
            )
            admitted = submit(TransactionBook(), spec)
            started = start(admitted.book, spec.identity)
            reached = reach_next_marker(started.book, spec.identity, Fraction(1))
            sampled = sample_marker(reached.book, spec.identity, "sample", "0x5A")
            boundary_book = sampled.book
            if irreversible:
                boundary = apply_irreversibility_boundary(sampled.book, spec.identity, "boundary", Fraction(2))
                self.assertEqual(boundary.code.value, "Ok")
                boundary_book = boundary.book
            cancelled = cancel(boundary_book, spec.identity)
            self.assertEqual(sampled.code.value, "Ok")
            outcomes[irreversible] = cancelled.code.value
            if not irreversible:
                self.assertEqual(cancelled.transaction.sampled, (("sample", "0x5A"),))

        self.assertEqual(outcomes[False], "Ok")
        self.assertEqual(outcomes[True], "LateInput")

    def test_cancelled_snapshot_round_trips_reversible_commit_prefix(self):
        state = snapshot_state(
            TxState.CANCELLED,
            sampled=(("sample", "0x5A"),),
            committed=("commit",),
            progress_common=Fraction(2),
            boundary_declared=False,
        )
        captured = capture(
            "P-D", state, profile="SMS-NTSC",
            model_version="P-D-R3-W09-1", input_cursor=7,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)
        active = AgendaState()
        restored = restore(
            active,
            captured.artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertIs(restored.active_state, active)
        self.assertEqual(restored.restored_state, state)

class R4_011RestoreSemanticInvariantCharacterization(unittest.TestCase):
    def assert_restore_rejects(self, state):
        """Require capture/restore to reject semantically inconsistent ledgers atomically."""
        captured = capture(
            "P-D",
            state,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=0,
        )
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT)
        self.assertIsNone(captured.artifact)

        # Build a canonical, correctly checksummed envelope without calling
        # capture(), so restore itself must reject semantic ledger corruption.
        payload = _canonical_payload(
            "P-D", "SMS-NTSC", "P-D-R3-W09-1", 0, state
        )
        artifact = SnapshotArtifact(
            "P-D", "SMS-NTSC", "P-D-R3-W09-1", 0,
            payload, hashlib.sha256(payload).hexdigest(),
        )
        active = AgendaState()
        restored = restore(
            active,
            artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertIs(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

    def test_waiting_without_wait_source_is_rejected(self):
        self.assert_restore_rejects(snapshot_state(TxState.WAITING))

    def test_ready_without_frontier_marker_is_rejected(self):
        self.assert_restore_rejects(snapshot_state(TxState.READY))

    def test_ready_marker_must_be_next_uncompleted_marker(self):
        self.assert_restore_rejects(
            snapshot_state(
                TxState.READY,
                ready_marker="sample",
                sampled=(("sample", "0x5A"),),
            )
        )

    def test_failed_without_failure_diagnostic_is_rejected(self):
        self.assert_restore_rejects(snapshot_state(TxState.FAILED))

    def test_completed_with_pending_markers_and_budgets_is_rejected(self):
        self.assert_restore_rejects(snapshot_state(TxState.COMPLETED))

    def test_cancelled_with_irreversible_commit_is_rejected(self):
        self.assert_restore_rejects(
            snapshot_state(TxState.CANCELLED, committed=("commit",))
        )

    def test_created_with_cycle_progress_is_rejected(self):
        self.assert_restore_rejects(
            snapshot_state(TxState.CREATED, base_consumed=Fraction(1))
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
