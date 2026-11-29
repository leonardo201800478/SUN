"""Valid partial W08 ledger snapshot round-trip characterization for P-D/P-E.

This is candidate-local serialization evidence only, not a full machine
snapshot claim and not a normative CHRONOS gate approval.
"""
from __future__ import annotations

import unittest
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_candidate_snapshots import SnapshotCode, capture, restore
from r3_transaction_core import (
    MarkerKind,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    commit_effect,
    reach_next_marker,
    sample_marker,
    start,
    submit,
)


def make_partial_sampled_book() -> TransactionBook:
    """Build valid SAMPLE-applied / COMMIT-pending transaction state."""
    spec = TxSpec(
        identity="partial-snapshot",
        generation=7,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="partial-ledger",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(0),
        automatic_tws=0,
        external_tws=0,
        markers=(
            TxMarker("sample", MarkerKind.SAMPLE, Fraction(1), False),
            TxMarker("commit", MarkerKind.COMMIT, Fraction(2), True),
        ),
    )
    admitted = submit(TransactionBook(), spec)
    if admitted.code is not TxCode.OK:
        raise AssertionError(admitted.detail)
    started = start(admitted.book, spec.identity)
    if started.code is not TxCode.OK:
        raise AssertionError(started.detail)
    reached = reach_next_marker(started.book, spec.identity, Fraction(1))
    if reached.code is not TxCode.OK:
        raise AssertionError(reached.detail)
    sampled = sample_marker(reached.book, spec.identity, "sample", "0x5A")
    if sampled.code is not TxCode.OK:
        raise AssertionError(sampled.detail)
    return sampled.book


class R4S10ValidPartialSnapshotRoundTripTests(unittest.TestCase):
    def test_pd_valid_partial_ledger_round_trip_preserves_state(self):
        book = make_partial_sampled_book()
        original_tx = book.transactions[0]
        source = AgendaState(transactions=book)
        captured = capture(
            "P-D",
            source,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=19,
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
        self.assertEqual(restored.restored_state, source)
        restored_tx = restored.restored_state.transactions.transactions[0]
        self.assertEqual(restored_tx.spec.identity, original_tx.spec.identity)
        self.assertEqual(restored_tx.spec.generation, original_tx.spec.generation)
        self.assertEqual(restored_tx.progress_common, Fraction(1))
        self.assertEqual(restored_tx.sampled, (("sample", "0x5A"),))
        self.assertEqual(restored_tx.committed, ())
        self.assertEqual(restored_tx.state, TxState.IN_PROGRESS)
        self.assertEqual(restored.artifact.input_cursor, 19)

    def test_pe_valid_partial_ledger_round_trip_preserves_state(self):
        book = make_partial_sampled_book()
        original_tx = book.transactions[0]
        source = SyncState((), (), transactions=book)
        captured = capture(
            "P-E",
            source,
            profile="SMS-NTSC",
            model_version="P-E-R3-W09-1",
            input_cursor=23,
        )
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertIsNotNone(captured.artifact)

        active = SyncState((), ())
        restored = restore(
            active,
            captured.artifact,
            expected_candidate="P-E",
            expected_profile="SMS-NTSC",
            expected_version="P-E-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertIs(restored.active_state, active)
        self.assertEqual(restored.restored_state, source)
        restored_tx = restored.restored_state.transactions.transactions[0]
        self.assertEqual(restored_tx.spec.identity, original_tx.spec.identity)
        self.assertEqual(restored_tx.spec.generation, original_tx.spec.generation)
        self.assertEqual(restored_tx.progress_common, Fraction(1))
        self.assertEqual(restored_tx.sampled, (("sample", "0x5A"),))
        self.assertEqual(restored_tx.committed, ())
        self.assertEqual(restored_tx.state, TxState.IN_PROGRESS)
        self.assertEqual(restored.artifact.input_cursor, 23)

    def test_pending_commit_remains_executable_after_restore(self):
        """A restored partial prefix can continue at COMMIT without resampling."""
        book = make_partial_sampled_book()
        source = AgendaState(transactions=book)
        captured = capture(
            "P-D",
            source,
            profile="SMS-NTSC",
            model_version="P-D-R3-W09-1",
            input_cursor=31,
        )
        restored = restore(
            AgendaState(),
            captured.artifact,
            expected_candidate="P-D",
            expected_profile="SMS-NTSC",
            expected_version="P-D-R3-W09-1",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        restored_book = restored.restored_state.transactions
        reached = reach_next_marker(
            restored_book, "partial-snapshot", Fraction(2)
        )
        self.assertEqual(reached.code, TxCode.OK)
        committed = commit_effect(
            reached.book, "partial-snapshot", "commit"
        )
        self.assertEqual(committed.code, TxCode.OK)
        self.assertEqual(committed.transaction.sampled, (("sample", "0x5A"),))
        self.assertEqual(committed.transaction.committed, ("commit",))


if __name__ == "__main__":
    unittest.main(verbosity=2)
