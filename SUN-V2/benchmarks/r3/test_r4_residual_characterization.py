"""Residual R4 characterization for disposable R3 transaction/snapshot models.

These tests record candidate-local behavior only. They do not establish
physical precedence, alter R1/R2, or select a temporal-core candidate.
"""
from __future__ import annotations

import unittest
from dataclasses import replace
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_candidate_snapshots import SnapshotCode, capture, restore
from r3_transaction_core import (
    MarkerKind,
    Transaction,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    _validate_book,
    reach_next_marker,
    recover,
    sample_marker,
    start,
    submit,
)


def make_spec(identity: str = "tx-r4-residual", *, simultaneous: bool = False) -> TxSpec:
    """Build the minimal SAMPLE/COMMIT descriptor used by residual tests."""
    commit_at = Fraction(1) if simultaneous else Fraction(2)
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="r4-residual",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(0),
        automatic_tws=0,
        external_tws=0,
        markers=(
            TxMarker("sample", MarkerKind.SAMPLE, Fraction(1), False),
            TxMarker("commit", MarkerKind.COMMIT, commit_at, True),
        ),
    )


class R4ResidualSnapshotTests(unittest.TestCase):
    def test_valid_partial_sample_snapshot_round_trip_p_d_and_p_e(self):
        """Characterize valid partial prefix/suffix preservation in both candidates."""
        spec = make_spec()
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        reached = reach_next_marker(started.book, spec.identity, Fraction(1))
        sampled = sample_marker(reached.book, spec.identity, "sample", "0x5A")
        self.assertEqual(sampled.code, TxCode.OK)

        candidate_states = (
            ("P-D", AgendaState(transactions=sampled.book), "P-D-R3-W09-1",
             AgendaState()),
            ("P-E", SyncState((), (), transactions=sampled.book), "P-E-R3-W09-1",
             SyncState((), ())),
        )
        for candidate, state, version, active in candidate_states:
            with self.subTest(candidate=candidate):
                captured = capture(
                    candidate, state, profile="SMS-NTSC",
                    model_version=version, input_cursor=7,
                )
                self.assertEqual(captured.code, SnapshotCode.OK)
                self.assertIsNotNone(captured.artifact)
                restored = restore(
                    active, captured.artifact,
                    expected_candidate=candidate,
                    expected_profile="SMS-NTSC",
                    expected_version=version,
                )
                self.assertEqual(restored.code, SnapshotCode.OK)
                self.assertEqual(restored.restored_state, state)
                restored_tx = restored.restored_state.transactions.transactions[0]
                self.assertEqual(restored_tx.sampled, (("sample", "0x5A"),))
                self.assertEqual(restored_tx.committed, ())
                self.assertEqual(restored.artifact.input_cursor, 7)


class R4ResidualLifecycleTests(unittest.TestCase):
    def test_cancelled_with_residual_ready_marker_is_rejected(self):
        spec = make_spec()
        tx = Transaction(
            spec=spec, state=TxState.CANCELLED,
            ready_marker="sample",
        )
        self.assertIn("retains an active frontier", _validate_book(TransactionBook((tx,))))

    def test_cancelled_with_residual_wait_source_is_rejected(self):
        spec = make_spec()
        tx = Transaction(
            spec=spec, state=TxState.CANCELLED,
            wait_source="external",
        )
        self.assertIn("retains an active frontier", _validate_book(TransactionBook((tx,))))

    def test_nonterminal_failure_diagnostic_is_currently_accepted(self):
        """FACT about the disposable validator; not a normative semantic decision."""
        spec = make_spec()
        tx = Transaction(
            spec=spec, state=TxState.IN_PROGRESS,
            failure="historical diagnostic",
        )
        self.assertIsNone(_validate_book(TransactionBook((tx,))))

    def test_recovery_preserves_historical_failure_diagnostic(self):
        spec = make_spec()
        failed = Transaction(
            spec=spec, state=TxState.FAILED,
            failure="transient failure",
        )
        book = TransactionBook((failed,))
        self.assertIsNone(_validate_book(book))
        result = recover(book, spec.identity)
        self.assertEqual(result.code, TxCode.OK)
        self.assertEqual(result.transaction.state, TxState.IN_PROGRESS)
        self.assertEqual(result.transaction.failure, "transient failure")

    def test_equal_time_marker_ledger_accepts_both_descriptor_permutations(self):
        """No physical ordering is inferred from descriptor tuple order."""
        base = make_spec(simultaneous=True)
        for markers in (base.markers, tuple(reversed(base.markers))):
            with self.subTest(marker_order=tuple(item.identity for item in markers)):
                spec = replace(base, markers=markers)
                tx = Transaction(
                    spec=spec, state=TxState.FAILED,
                    progress_common=Fraction(1),
                    committed=("commit",),
                    failure="equal-time ordering remains unresolved",
                )
                self.assertIsNone(_validate_book(TransactionBook((tx,))))


if __name__ == "__main__":
    unittest.main(verbosity=2)
