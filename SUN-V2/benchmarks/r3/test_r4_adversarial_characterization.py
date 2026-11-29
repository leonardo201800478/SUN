"""R4 adversarial characterization for disposable R3 W08/W09 prototypes.

These tests do not modify R2 or define a normative R1 field.
R4-010 tests enforce the R3 mapping from operation-contract irreversibility
to both SAMPLE and COMMIT markers. R4-011 tests enforce state/ledger
invariants in the disposable R3 validator.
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
    MarkerKind,
    Transaction,
    TransactionBook,
    TxMarker,
    TxSpec,
    TxState,
    cancel,
    commit_effect,
    reach_next_marker,
    sample_marker,
    start,
    submit,
)


def make_spec(identity: str, marker: TxMarker, *, duration=0, automatic=0, external=0):
    """Build a minimal exact-time transaction descriptor for one marker."""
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
    )


def snapshot_state(
    state: TxState,
    *,
    wait_source=None,
    ready_marker=None,
    sampled=(),
    committed=(),
    failure=None,
    base_consumed=Fraction(0),
    automatic_tw_consumed=0,
    external_tw_consumed=0,
    commit_irreversible=True,
):
    """Create a structurally valid candidate with one selected transaction state."""
    markers = (
        TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),
        TxMarker("commit", MarkerKind.COMMIT, Fraction(2), commit_irreversible),
    )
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
    )
    transaction = Transaction(
        spec=spec,
        state=state,
        progress_common=Fraction(0),
        base_consumed=base_consumed,
        automatic_tw_consumed=automatic_tw_consumed,
        external_tw_consumed=external_tw_consumed,
        ready_marker=ready_marker,
        wait_source=wait_source,
        sampled=sampled,
        committed=committed,
        failure=failure,
    )
    return AgendaState(transactions=TransactionBook((transaction,)))


class R4_010CommitIrreversibilityCharacterization(unittest.TestCase):
    def test_commit_false_allows_cancel_without_rolling_back_committed_effect(self):
        """R1 §7.3: cancellation may follow a non-irreversible committed marker."""
        spec = make_spec(
            "tx-commit-reversible",
            TxMarker("commit", MarkerKind.COMMIT, Fraction(1), False),
        )
        admitted = submit(TransactionBook(), spec)
        self.assertEqual(admitted.code.value, "Ok")

        started = start(admitted.book, spec.identity)
        reached = reach_next_marker(started.book, spec.identity, Fraction(1))
        committed = commit_effect(reached.book, spec.identity, "commit")
        cancelled = cancel(committed.book, spec.identity)

        self.assertEqual(committed.code.value, "Ok")
        self.assertEqual(committed.transaction.committed, ("commit",))
        self.assertEqual(cancelled.code.value, "Ok")
        self.assertEqual(cancelled.transaction.state, TxState.CANCELLED)
        self.assertEqual(cancelled.transaction.committed, ("commit",))

    def test_commit_true_blocks_cancel(self):
        spec = make_spec(
            "tx-commit-irreversible",
            TxMarker("commit", MarkerKind.COMMIT, Fraction(1), True),
        )
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        reached = reach_next_marker(started.book, spec.identity, Fraction(1))
        committed = commit_effect(reached.book, spec.identity, "commit")
        cancelled = cancel(committed.book, spec.identity)

        self.assertEqual(committed.code.value, "Ok")
        self.assertEqual(cancelled.code.value, "LateInput")
        self.assertEqual(cancelled.book, committed.book)

    def test_sample_irreversible_flag_changes_cancel_result(self):
        """R1 §7.3: sampling closes the window only when marked irreversible."""
        outcomes = {}
        for irreversible in (False, True):
            spec = make_spec(
                f"tx-sample-{irreversible}",
                TxMarker("sample", MarkerKind.SAMPLE, Fraction(1), irreversible),
            )
            admitted = submit(TransactionBook(), spec)
            started = start(admitted.book, spec.identity)
            reached = reach_next_marker(started.book, spec.identity, Fraction(1))
            sampled = sample_marker(reached.book, spec.identity, "sample", "0x5A")
            cancelled = cancel(sampled.book, spec.identity)
            self.assertEqual(sampled.code.value, "Ok")
            outcomes[irreversible] = cancelled.code.value

        self.assertEqual(outcomes[False], "Ok")
        self.assertEqual(outcomes[True], "LateInput")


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

    def test_cancelled_with_reversible_commit_roundtrips(self):
        state = snapshot_state(
            TxState.CANCELLED,
            committed=("commit",),
            commit_irreversible=False,
        )
        captured = capture(
            "P-D", state, profile="SMS-NTSC",
            model_version="P-D-R3-W09-1", input_cursor=0,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            AgendaState(), captured.artifact,
            expected_candidate="P-D", expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(
            restored.restored_state.transactions.transactions[0].committed,
            ("commit",),
        )

    def test_created_with_cycle_progress_is_rejected(self):
        self.assert_restore_rejects(
            snapshot_state(TxState.CREATED, base_consumed=Fraction(1))
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
