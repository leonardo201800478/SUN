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
from r3_transaction_core import TransactionBook, TxCode, TxState, recover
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


if __name__ == "__main__":
    unittest.main(verbosity=2)
