"""Additional candidate-local vectors from the original Gemini R4 report.

These tests record the current disposable R3 behavior. They do not establish
physical precedence for simultaneous effects or add normative requirements.
"""
from __future__ import annotations

import unittest
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_candidate_snapshots import SnapshotCode, capture
from r3_transaction_core import (
    MarkerKind,
    Transaction,
    TransactionBook,
    TxMarker,
    TxSpec,
    TxState,
    reach_next_marker,
    recover,
)


def spec(identity: str, markers: tuple[TxMarker, ...]) -> TxSpec:
    """Create an exact-time marker schedule for one characterization vector."""
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="gemini-r4-vector",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(0),
        automatic_tws=0,
        external_tws=0,
        markers=markers,
    )


class GeminiResidualVectorTests(unittest.TestCase):
    def test_capture_rejects_corrupted_in_progress_book_before_failed_state(self):
        """Exercise the exact pre-FAILED capture gap named in the Gemini report."""
        descriptor = spec(
            "tx-corrupt-before-failed",
            (
                TxMarker("sample", MarkerKind.SAMPLE, Fraction(1), False),
                TxMarker("commit", MarkerKind.COMMIT, Fraction(2), True),
            ),
        )
        corrupt = Transaction(
            spec=descriptor,
            state=TxState.IN_PROGRESS,
            progress_common=Fraction(2),
            committed=("commit",),
        )
        book = TransactionBook((corrupt,))
        for candidate, state, version in (
            ("P-D", AgendaState(transactions=book), "P-D-R3-W09-1"),
            ("P-E", SyncState((), (), transactions=book), "P-E-R3-W09-1"),
        ):
            with self.subTest(candidate=candidate):
                result = capture(
                    candidate,
                    state,
                    profile="SMS-NTSC",
                    model_version=version,
                    input_cursor=0,
                )
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT)
                self.assertIsNone(result.artifact)
                self.assertIs(state.transactions, book)

    def test_recovered_equal_time_frontier_selection_tracks_descriptor_order(self):
        """Observe candidate ordering only; do not infer physical precedence."""
        selected = {}
        for order in (("A", "B"), ("B", "A")):
            markers = tuple(
                TxMarker(name, MarkerKind.SAMPLE, Fraction(2), False)
                for name in order
            )
            descriptor = spec(f"tx-simultaneous-{order[0]}", markers)
            failed = Transaction(
                spec=descriptor,
                state=TxState.FAILED,
                progress_common=Fraction(2),
                failure="simultaneous markers have no declared causal edge",
            )
            book = TransactionBook((failed,))
            resumed = recover(book, descriptor.identity)
            self.assertEqual(resumed.code.value, "Ok")
            reached = reach_next_marker(
                resumed.book, descriptor.identity, Fraction(2)
            )
            self.assertEqual(reached.code.value, "Ok")
            selected[order] = reached.transaction.ready_marker

        self.assertEqual(selected[("A", "B")], "A")
        self.assertEqual(selected[("B", "A")], "B")
        # This is an OBSERVATION about descriptor-order sensitivity in R3,
        # not a claim that A physically precedes B or vice versa.


if __name__ == "__main__":
    unittest.main(verbosity=2)
