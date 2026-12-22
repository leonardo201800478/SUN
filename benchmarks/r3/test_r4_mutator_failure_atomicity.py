"""Failure-path atomicity characterization for all public R3 transaction mutators.

The suite checks that rejected operations preserve the exact immutable input
book. It records candidate-local behavior and does not impose global-book
preflight requirements or alter R1/R2.
"""
from __future__ import annotations

import unittest
from dataclasses import replace
from fractions import Fraction

from r3_transaction_core import (
    IrreversibilityBoundary,
    MarkerKind,
    Transaction,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    cancel,
    commit_effect,
    complete,
    consume_base_time,
    consume_tw,
    enter_waiting,
    fail,
    reach_next_marker,
    recover,
    release_waiting,
    sample_marker,
    start,
    submit,
)


def make_spec(
    identity: str,
    *,
    markers: tuple[TxMarker, ...] = (),
    duration: int = 0,
    automatic_tws: int = 0,
    external_tws: int = 0,
) -> TxSpec:
    """Build a deterministic exact-time descriptor for an atomicity case."""
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="atomicity-fixture",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(duration),
        automatic_tws=automatic_tws,
        external_tws=external_tws,
        markers=markers,
    )


def assert_rejected_unchanged(test: unittest.TestCase, book, invoke, code):
    """Require a rejected mutator to return the identical, unchanged book."""
    before = book
    result = invoke(book)
    test.assertEqual(result.code, code)
    test.assertIs(result.book, before)
    test.assertEqual(result.book, before)
    return result


class R3MutatorFailureAtomicityTests(unittest.TestCase):
    def test_submit_rejections_preserve_book(self):
        book = TransactionBook()
        invalid = make_spec("bad-time")
        invalid = TxSpec(
            **{
                **invalid.__dict__,
                "start_at": Fraction(-1),
            }
        )
        assert_rejected_unchanged(
            self, book, lambda value: submit(value, invalid), TxCode.INVALID_INPUT
        )

        admitted = submit(book, make_spec("existing"))
        divergent = make_spec("existing", duration=1)
        assert_rejected_unchanged(
            self,
            admitted.book,
            lambda value: submit(value, divergent),
            TxCode.INVALID_INPUT,
        )

    def test_start_rejections_preserve_book(self):
        book = TransactionBook((Transaction(make_spec("created")),))
        assert_rejected_unchanged(
            self, book, lambda value: start(value, "missing"), TxCode.INVALID_INPUT
        )
        terminal = Transaction(
            make_spec("terminal"), state=TxState.CANCELLED
        )
        book = TransactionBook((terminal,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: start(value, "terminal"),
            TxCode.INVARIANT_VIOLATION,
        )

    def test_enter_waiting_rejections_preserve_book(self):
        tx = Transaction(make_spec("active"), state=TxState.IN_PROGRESS)
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: enter_waiting(value, "active", "unknown"),
            TxCode.INVALID_INPUT,
        )
        created = Transaction(make_spec("created"))
        book = TransactionBook((created,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: enter_waiting(value, "created", "external"),
            TxCode.INVARIANT_VIOLATION,
        )

    def test_release_waiting_rejections_preserve_book(self):
        tx = Transaction(
            make_spec("waiting"),
            state=TxState.WAITING,
            wait_source="external",
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: release_waiting(value, "waiting", "fixture"),
            TxCode.INVARIANT_VIOLATION,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: release_waiting(value, "missing", "external"),
            TxCode.INVALID_INPUT,
        )

    def test_reach_next_marker_rejections_preserve_book(self):
        marker = TxMarker("sample", MarkerKind.SAMPLE, Fraction(2))
        tx = Transaction(
            make_spec("active", markers=(marker,)),
            state=TxState.IN_PROGRESS,
            progress_common=Fraction(1),
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: reach_next_marker(value, "active", 1.5),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: reach_next_marker(value, "active", Fraction(0)),
            TxCode.INVARIANT_VIOLATION,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: reach_next_marker(value, "missing", Fraction(2)),
            TxCode.INVALID_INPUT,
        )

    def test_sample_marker_rejections_preserve_book(self):
        marker = TxMarker("sample", MarkerKind.SAMPLE, Fraction(1))
        tx = Transaction(
            make_spec("ready", markers=(marker,)),
            state=TxState.READY,
            progress_common=Fraction(1),
            ready_marker="sample",
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: sample_marker(value, "ready", "unknown", "0x5A"),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: sample_marker(value, "ready", "sample", None),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: sample_marker(value, "missing", "sample", "0x5A"),
            TxCode.INVALID_INPUT,
        )

    def test_commit_effect_rejections_preserve_book(self):
        marker = TxMarker("commit", MarkerKind.COMMIT, Fraction(1))
        tx = Transaction(
            make_spec("ready", markers=(marker,)),
            state=TxState.READY,
            progress_common=Fraction(1),
            ready_marker="commit",
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: commit_effect(value, "ready", "unknown"),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: commit_effect(value, "missing", "commit"),
            TxCode.INVALID_INPUT,
        )

    def test_consume_base_time_rejections_preserve_book(self):
        tx = Transaction(
            make_spec("active", duration=1),
            state=TxState.IN_PROGRESS,
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: consume_base_time(value, "active", -1),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: consume_base_time(value, "active", Fraction(2)),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: consume_base_time(value, "missing", Fraction(1)),
            TxCode.INVALID_INPUT,
        )

    def test_consume_tw_rejections_preserve_book(self):
        tx = Transaction(
            make_spec("active", automatic_tws=1),
            state=TxState.IN_PROGRESS,
            automatic_tw_consumed=1,
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: consume_tw(value, "active", automatic=1),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: consume_tw(value, "active", automatic=True),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: consume_tw(value, "missing", automatic=True),
            TxCode.INVALID_INPUT,
        )

    def test_complete_blocked_and_invalid_rejections_preserve_book(self):
        tx = Transaction(
            make_spec("incomplete", duration=1),
            state=TxState.IN_PROGRESS,
        )
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: complete(value, "incomplete"),
            TxCode.BLOCKED,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: complete(value, "missing"),
            TxCode.INVALID_INPUT,
        )

    def test_cancel_late_and_terminal_rejections_preserve_book(self):
        marker = TxMarker("commit", MarkerKind.COMMIT, Fraction(1))
        boundary = IrreversibilityBoundary("commit-boundary", "commit", Fraction(2))
        committed = Transaction(
            replace(
                make_spec("committed", markers=(marker,)),
                irreversibility_boundaries=(boundary,),
            ),
            state=TxState.IN_PROGRESS,
            progress_common=Fraction(2),
            committed=("commit",),
            applied_irreversibility_boundaries=(("commit-boundary", Fraction(2)),),
        )
        book = TransactionBook((committed,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: cancel(value, "committed"),
            TxCode.LATE_INPUT,
        )
        terminal = Transaction(
            make_spec("terminal"), state=TxState.FAILED, failure="failure"
        )
        book = TransactionBook((terminal,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: cancel(value, "terminal"),
            TxCode.INVARIANT_VIOLATION,
        )

    def test_fail_invalid_and_terminal_rejections_preserve_book(self):
        active = Transaction(
            make_spec("active"), state=TxState.IN_PROGRESS
        )
        book = TransactionBook((active,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: fail(value, "active", "   "),
            TxCode.INVALID_INPUT,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: fail(value, "missing", "failure"),
            TxCode.INVALID_INPUT,
        )
        terminal = Transaction(
            make_spec("terminal"), state=TxState.COMPLETED
        )
        book = TransactionBook((terminal,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: fail(value, "terminal", "failure"),
            TxCode.INVARIANT_VIOLATION,
        )

    def test_recover_non_failed_rejection_preserves_book(self):
        tx = Transaction(make_spec("active"), state=TxState.IN_PROGRESS)
        book = TransactionBook((tx,))
        assert_rejected_unchanged(
            self,
            book,
            lambda value: recover(value, "active"),
            TxCode.INVARIANT_VIOLATION,
        )
        assert_rejected_unchanged(
            self,
            book,
            lambda value: recover(value, "missing"),
            TxCode.INVALID_INPUT,
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
