"""Regression tests for R4-011/S10 in the disposable R3 transaction model.

These tests enforce candidate-local invariants only. They do not change R1/R2
or establish physical SMS timing/precedence.
"""
from __future__ import annotations

import hashlib
import unittest
from dataclasses import replace
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_candidate_snapshots import (
    SnapshotCode,
    _canonical_payload,
    capture,
    restore,
)
from r3_transaction_core import (
    MarkerKind,
    Transaction,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    _validate_book,
    commit_effect,
    reach_next_marker,
    recover,
    sample_marker,
    start,
    submit,
)


def make_spec(identity: str = "tx-s10") -> TxSpec:
    """Create the ordered SAMPLE@1 -> COMMIT@2 discriminant."""
    return TxSpec(
        identity=identity,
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
            TxMarker("sample", MarkerKind.SAMPLE, Fraction(1), False),
            TxMarker("commit", MarkerKind.COMMIT, Fraction(2), True),
        ),
    )


def invalid_s10_book(state: TxState = TxState.FAILED) -> TransactionBook:
    """Forge COMMIT@2 as applied while predecessor SAMPLE@1 remains pending."""
    spec = make_spec()
    tx = Transaction(
        spec=spec,
        state=state,
        progress_common=Fraction(2),
        committed=("commit",),
        failure="synthetic failure" if state is TxState.FAILED else None,
    )
    return TransactionBook((tx,))


class R4S10CorrectionTests(unittest.TestCase):
    def test_validator_rejects_skipped_predecessor(self):
        self.assertIn("completed marker skips", _validate_book(invalid_s10_book()))

    def test_validator_rejects_pending_marker_behind_progress(self):
        spec = make_spec()
        tx = Transaction(
            spec=spec,
            state=TxState.FAILED,
            progress_common=Fraction(2),
            failure="synthetic failure",
        )
        self.assertIn("pending marker precedes", _validate_book(TransactionBook((tx,))))

    def test_recovery_rejects_invalid_book_without_mutation(self):
        book = invalid_s10_book()
        result = recover(book, "tx-s10")
        self.assertEqual(result.code, TxCode.INVARIANT_VIOLATION)
        self.assertIs(result.book, book)
        self.assertEqual(book.transactions[0].state, TxState.FAILED)
        self.assertEqual(book.transactions[0].progress_common, Fraction(2))
        self.assertEqual(book.transactions[0].committed, ("commit",))

    def test_reach_next_marker_rejects_invalid_book_without_regression(self):
        book = invalid_s10_book(TxState.IN_PROGRESS)
        result = reach_next_marker(book, "tx-s10", Fraction(2))
        self.assertEqual(result.code, TxCode.INVARIANT_VIOLATION)
        self.assertIs(result.book, book)
        self.assertEqual(book.transactions[0].progress_common, Fraction(2))

    def test_equal_progress_boundary_is_valid(self):
        spec = make_spec()
        tx = Transaction(
            spec=spec,
            state=TxState.IN_PROGRESS,
            progress_common=Fraction(1),
        )
        book = TransactionBook((tx,))
        self.assertIsNone(_validate_book(book))
        reached = reach_next_marker(book, "tx-s10", Fraction(1))
        self.assertEqual(reached.code, TxCode.OK)
        self.assertEqual(reached.transaction.ready_marker, "sample")
        self.assertEqual(reached.transaction.progress_common, Fraction(1))

    def test_valid_ordered_prefix_recovers_and_commits_exactly_once(self):
        spec = make_spec()
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        reached_sample = reach_next_marker(started.book, spec.identity, Fraction(1))
        sampled = sample_marker(reached_sample.book, spec.identity, "sample", "0x5A")
        failed_tx = replace(
            sampled.transaction,
            state=TxState.FAILED,
            failure="transient failure",
        )
        failed_book = TransactionBook((failed_tx,))
        self.assertIsNone(_validate_book(failed_book))

        resumed = recover(failed_book, spec.identity)
        self.assertEqual(resumed.code, TxCode.OK)
        self.assertEqual(resumed.transaction.sampled, (("sample", "0x5A"),))
        reached_commit = reach_next_marker(resumed.book, spec.identity, Fraction(2))
        committed = commit_effect(reached_commit.book, spec.identity, "commit")
        retried = commit_effect(committed.book, spec.identity, "commit")
        self.assertEqual(committed.code, TxCode.OK)
        self.assertEqual(retried.code, TxCode.OK)
        self.assertEqual(retried.transaction.committed, ("commit",))
        self.assertEqual(retried.book, committed.book)

    def test_same_instant_markers_do_not_gain_insertion_order_precedence(self):
        spec = replace(
            make_spec(),
            markers=(
                TxMarker("sample", MarkerKind.SAMPLE, Fraction(1), False),
                TxMarker("commit", MarkerKind.COMMIT, Fraction(1), True),
            ),
        )
        tx = Transaction(
            spec=spec,
            state=TxState.FAILED,
            progress_common=Fraction(1),
            committed=("commit",),
            failure="simultaneous markers have no declared causal edge",
        )
        # Equal-time marker order remains UNKNOWN; only strictly later
        # completed effects are rejected as skipping an earlier frontier.
        self.assertIsNone(_validate_book(TransactionBook((tx,))))

    def test_pd_and_pe_capture_reject_the_same_invalid_ledger(self):
        book = invalid_s10_book()
        pd_state = AgendaState(transactions=book)
        pe_state = SyncState((), (), transactions=book)
        for candidate, state, version in (
            ("P-D", pd_state, "P-D-R3-W09-1"),
            ("P-E", pe_state, "P-E-R3-W09-1"),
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

    def test_pd_and_pe_restore_reject_invalid_ledger_atomically(self):
        book = invalid_s10_book()
        for candidate, state, version in (
            ("P-D", AgendaState(transactions=book), "P-D-R3-W09-1"),
            ("P-E", SyncState((), (), transactions=book), "P-E-R3-W09-1"),
        ):
            with self.subTest(candidate=candidate):
                payload = _canonical_payload(
                    candidate, "SMS-NTSC", version, 0, state
                )
                from r3_candidate_snapshots import SnapshotArtifact
                artifact = SnapshotArtifact(
                    candidate, "SMS-NTSC", version, 0,
                    payload, hashlib.sha256(payload).hexdigest(),
                )
                active = AgendaState() if candidate == "P-D" else SyncState((), ())
                restored = restore(
                    active,
                    artifact,
                    expected_candidate=candidate,
                    expected_profile="SMS-NTSC",
                    expected_version=version,
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertIs(restored.active_state, active)
                self.assertIsNone(restored.restored_state)


if __name__ == "__main__":
    unittest.main(verbosity=2)
