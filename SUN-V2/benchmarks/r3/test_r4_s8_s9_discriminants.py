"""Focused R4 discriminants for TransactionBook S8 and S9.

S8 checks terminal cancellation records for residual active frontier/WAIT data.
S9 checks that explicit recovery preserves the historical failure diagnostic.
These tests exercise disposable R3 prototypes only; they do not modify R1/R2
or authorize production CHRONOS/V2 code.
"""
from __future__ import annotations

import hashlib
import unittest
from dataclasses import replace
from fractions import Fraction

from r3_candidate_snapshots import (
    SnapshotArtifact,
    SnapshotCode,
    _canonical_payload,
    capture,
    restore,
)
from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_transaction_core import (
    MarkerKind, TransactionBook, TxCode, TxMarker, TxSpec, TxState,
    commit_effect, fail, reach_next_marker, recover, start, submit,
)
from test_r4_adversarial_characterization import snapshot_state


class R4S8S9Discriminants(unittest.TestCase):
    def assert_capture_and_restore_rejects(self, state):
        """Reject malformed state at capture and restore without partial mutation."""
        captured = capture(
            "P-D",
            state,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=0,
        )
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT)
        self.assertIsNone(captured.artifact)

        payload = _canonical_payload(
            "P-D", "SMS-NTSC", "P-D-R3-W09-1", 0, state
        )
        artifact = SnapshotArtifact(
            "P-D", "SMS-NTSC", "P-D-R3-W09-1", 0,
            payload, hashlib.sha256(payload).hexdigest(),
        )
        active = type(state)()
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

    def test_s8_cancelled_with_ready_frontier_is_rejected_atomically(self):
        state = snapshot_state(TxState.CANCELLED, ready_marker="sample")
        self.assert_capture_and_restore_rejects(state)

    def test_s8_cancelled_with_wait_source_is_rejected_atomically(self):
        state = snapshot_state(TxState.CANCELLED, wait_source="external")
        self.assert_capture_and_restore_rejects(state)

    def test_s9_explicit_recovery_preserves_failure_history_and_partial_effects(self):
        failed = snapshot_state(
            TxState.FAILED,
            failure="transient transport failure",
            sampled=(("sample", "0x5A"),),
            committed=("commit",),
            base_consumed=Fraction(2),
            automatic_tw_consumed=1,
            external_tw_consumed=1,
        )
        failed_tx = replace(
            failed.transactions.transactions[0],
            progress_common=Fraction(2),
        )
        failed = replace(
            failed, transactions=TransactionBook((failed_tx,))
        )
        result = recover(failed.transactions, "tx-state")

        self.assertEqual(result.code, TxCode.OK)
        self.assertIsNotNone(result.transaction)
        self.assertEqual(result.transaction.state, TxState.IN_PROGRESS)
        self.assertEqual(result.transaction.failure, "transient transport failure")
        self.assertEqual(result.transaction.committed, ("commit",))
        self.assertEqual(result.transaction.recoveries, 1)

        recovered = replace(failed, transactions=result.book)
        captured = capture(
            "P-D",
            recovered,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=0,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        active = type(recovered)()
        restored = restore(
            active,
            captured.artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertIsNotNone(restored.restored_state)
        tx = restored.restored_state.transactions.transactions[0]
        self.assertEqual(tx.state, TxState.IN_PROGRESS)
        self.assertEqual(tx.failure, "transient transport failure")
        self.assertEqual(tx.committed, ("commit",))
        self.assertEqual(tx.recoveries, 1)


    def test_s9_recovery_after_partial_commit_preserves_pending_suffix_through_snapshot_restore(self):
        """Keep committed prefix, failure history and pending suffix across recovery/restore."""
        spec = TxSpec(
            identity="tx-s9-prefix-suffix",
            generation=0,
            origin="cpu",
            destination="vdp",
            operation="write",
            profile="SMS-NTSC",
            payload="ordered-effects",
            admitted_at=Fraction(0),
            start_at=Fraction(0),
            duration_base=Fraction(0),
            automatic_tws=0,
            external_tws=0,
            markers=(
                TxMarker("commit-1", MarkerKind.COMMIT, Fraction(1), True),
                TxMarker("commit-2", MarkerKind.COMMIT, Fraction(2), True),
                TxMarker("sample-3", MarkerKind.SAMPLE, Fraction(3), False),
            ),
        )
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        first_frontier = reach_next_marker(
            started.book, spec.identity, Fraction(1)
        )
        first_commit = commit_effect(
            first_frontier.book, spec.identity, "commit-1"
        )
        failed = fail(
            first_commit.book, spec.identity, "failure after first committed effect"
        )
        recovered = recover(failed.book, spec.identity)

        self.assertEqual(recovered.code, TxCode.OK)
        tx = recovered.transaction
        self.assertIsNotNone(tx)
        self.assertEqual(tx.state, TxState.IN_PROGRESS)
        self.assertEqual(tx.failure, "failure after first committed effect")
        self.assertEqual(tx.committed, ("commit-1",))
        self.assertEqual(tx.recoveries, 1)
        self.assertEqual(
            tuple(m.identity for m in spec.markers if m.identity not in tx.committed),
            ("commit-2", "sample-3"),
        )

        recovered_state = AgendaState(transactions=recovered.book)
        captured = capture(
            "P-D",
            recovered_state,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=1,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        restored = restore(
            AgendaState(),
            captured.artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertIsNotNone(restored.restored_state)
        restored_book = restored.restored_state.transactions
        restored_tx = restored_book.transactions[0]
        self.assertEqual(restored_tx.state, TxState.IN_PROGRESS)
        self.assertEqual(restored_tx.failure, "failure after first committed effect")
        self.assertEqual(restored_tx.committed, ("commit-1",))
        self.assertEqual(restored_tx.recoveries, 1)

        next_frontier = reach_next_marker(
            restored_book, spec.identity, Fraction(3)
        )
        self.assertEqual(next_frontier.code, TxCode.OK)
        self.assertEqual(next_frontier.transaction.ready_marker, "commit-2")
        second_commit = commit_effect(
            next_frontier.book, spec.identity, "commit-2"
        )
        self.assertEqual(second_commit.code, TxCode.OK)
        self.assertEqual(
            second_commit.transaction.committed, ("commit-1", "commit-2")
        )


    def test_s10_characterizes_out_of_order_commit_ledger_regressing_progress_after_restore(self):
        """OBSERVATION: a forged later COMMIT can leave an earlier marker pending."""
        state = snapshot_state(
            TxState.FAILED,
            failure="forged failure after out-of-order commit",
            committed=("commit",),
        )
        failed_tx = replace(
            state.transactions.transactions[0],
            progress_common=Fraction(2),
        )
        state = replace(
            state, transactions=TransactionBook((failed_tx,))
        )

        captured = capture(
            "P-D",
            state,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=0,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        restored = restore(
            AgendaState(),
            captured.artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        restored_book = restored.restored_state.transactions
        restored_tx = restored_book.transactions[0]
        self.assertEqual(restored_tx.progress_common, Fraction(2))
        self.assertEqual(restored_tx.sampled, ())
        self.assertEqual(restored_tx.committed, ("commit",))

        recovered = recover(restored_book, "tx-state")
        self.assertEqual(recovered.code, TxCode.OK)
        self.assertEqual(recovered.transaction.state, TxState.IN_PROGRESS)

        # The declared schedule is SAMPLE@1 then COMMIT@2. Because the
        # validator accepts the forged ledger, explicit recovery reaches
        # SAMPLE@1 after progress has already advanced to 2, then regresses it.
        resumed = reach_next_marker(
            recovered.book, "tx-state", Fraction(2)
        )
        self.assertEqual(resumed.code, TxCode.OK)
        self.assertEqual(resumed.transaction.ready_marker, "sample")
        self.assertEqual(resumed.transaction.progress_common, Fraction(1))
        self.assertLess(
            resumed.transaction.progress_common,
            restored_tx.progress_common,
        )


    def test_s10_p_e_snapshot_path_accepts_the_same_out_of_order_ledger(self):
        """OBSERVATION: P-E shares the validator and accepts the S10 ledger too."""
        state = snapshot_state(
            TxState.FAILED,
            failure="forged failure after out-of-order commit",
            committed=("commit",),
        )
        failed_tx = replace(
            state.transactions.transactions[0],
            progress_common=Fraction(2),
        )
        invalid_book = TransactionBook((failed_tx,))
        sync_state = SyncState((), (), transactions=invalid_book)

        captured = capture(
            "P-E",
            sync_state,
            profile="SMS-NTSC",
            model_version="P-E-R3-W09-1",
            input_cursor=0,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        restored = restore(
            SyncState((), ()),
            captured.artifact,
            expected_candidate="P-E",
            expected_profile="SMS-NTSC",
            expected_version="P-E-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertIsNotNone(restored.restored_state)
        restored_tx = restored.restored_state.transactions.transactions[0]
        self.assertEqual(restored_tx.progress_common, Fraction(2))
        self.assertEqual(restored_tx.sampled, ())
        self.assertEqual(restored_tx.committed, ("commit",))

    def test_s10_direct_recovery_accepts_invalid_ledger_and_allows_progress_regression(self):
        """OBSERVATION: recovery bypasses book validation before resuming the ledger."""
        state = snapshot_state(
            TxState.FAILED,
            failure="forged failure after out-of-order commit",
            committed=("commit",),
        )
        failed_tx = replace(
            state.transactions.transactions[0],
            progress_common=Fraction(2),
        )
        invalid_book = TransactionBook((failed_tx,))

        recovered = recover(invalid_book, "tx-state")
        self.assertEqual(recovered.code, TxCode.OK)
        self.assertEqual(recovered.transaction.state, TxState.IN_PROGRESS)
        self.assertEqual(invalid_book.transactions[0].state, TxState.FAILED)
        self.assertEqual(invalid_book.transactions[0].progress_common, Fraction(2))

        resumed = reach_next_marker(recovered.book, "tx-state", Fraction(2))
        self.assertEqual(resumed.code, TxCode.OK)
        self.assertEqual(resumed.transaction.ready_marker, "sample")
        self.assertEqual(resumed.transaction.progress_common, Fraction(1))
        self.assertEqual(recovered.book.transactions[0].progress_common, Fraction(2))


if __name__ == "__main__":
    unittest.main(verbosity=2)
