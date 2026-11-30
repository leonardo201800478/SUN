"""Direct R1-derived axioms for the disposable R3 transaction model.

This suite intentionally does not import or compare against the R2 oracle or P-A.
It reduces common-mode dependence by asserting selected normative outcomes
directly from R1 v0.3.18. It is not hardware or production-runtime validation.
"""
from __future__ import annotations

import unittest
from dataclasses import replace
from fractions import Fraction

from r3_transaction_core import (
    IrreversibilityBoundary,
    MarkerKind,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    apply_irreversibility_boundary,
    cancel,
    commit_effect,
    fail,
    reach_next_marker,
    recover,
    sample_marker,
    start,
    submit,
)


def make_spec(identity: str, markers: tuple[TxMarker, ...], *, boundaries=()) -> TxSpec:
    """Build one exact, immutable descriptor for direct R1-axiom checks."""
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="r1-axiom",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(0),
        automatic_tws=0,
        external_tws=0,
        markers=markers,
        irreversibility_boundaries=tuple(boundaries),
    )


class R1AxiomaticTransactionTests(unittest.TestCase):
    """Assert normative properties without consulting another implementation."""

    def test_identical_admission_retry_is_idempotent_and_divergent_reuse_is_atomic(self):
        """R1 §7.2: same ID+descriptor is idempotent; divergent reuse is InvalidInput."""
        descriptor = make_spec(
            "tx-admission",
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
        )
        first = submit(TransactionBook(), descriptor)
        self.assertEqual(first.code, TxCode.OK)

        identical = submit(first.book, descriptor)
        self.assertEqual(identical.code, TxCode.OK)
        self.assertIs(identical.book, first.book)
        self.assertEqual(identical.transaction, first.transaction)

        divergent = submit(first.book, replace(descriptor, payload="different"))
        self.assertEqual(divergent.code, TxCode.INVALID_INPUT)
        self.assertIs(divergent.book, first.book)
        self.assertEqual(divergent.transaction, first.transaction)

    def test_sample_marker_captures_once_and_retry_returns_original_value(self):
        """R1 §7.3: a sample is captured once; retry must not resample the bus."""
        descriptor = make_spec(
            "tx-sample",
            (TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        sampled = sample_marker(
            frontier.book, descriptor.identity, "sample", "first-value"
        )
        self.assertEqual(sampled.code, TxCode.OK)
        self.assertEqual(sampled.value, "first-value")

        retry = sample_marker(
            sampled.book, descriptor.identity, "sample", "different-value"
        )
        self.assertEqual(retry.code, TxCode.OK)
        self.assertEqual(retry.value, "first-value")
        self.assertIs(retry.book, sampled.book)
        self.assertEqual(retry.transaction.sampled, (("sample", "first-value"),))

    def test_commit_effect_is_recorded_once_and_retry_does_not_duplicate(self):
        """R1 §§7.3/16.7: a committed effect is identified and exactly-once."""
        descriptor = make_spec(
            "tx-commit",
            (TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        committed = commit_effect(frontier.book, descriptor.identity, "commit")
        self.assertEqual(committed.code, TxCode.OK)
        self.assertEqual(committed.transaction.committed, ("commit",))

        retry = commit_effect(committed.book, descriptor.identity, "commit")
        self.assertEqual(retry.code, TxCode.OK)
        self.assertIs(retry.book, committed.book)
        self.assertEqual(retry.transaction.committed, ("commit",))

    def test_failure_recovery_preserves_prefix_and_resumes_only_pending_suffix(self):
        """R1 §7.4 and §16.7(4),(7): recovery preserves the committed prefix and resumes only pending markers."""
        descriptor = make_spec(
            "tx-recovery",
            (
                TxMarker("first", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("second", MarkerKind.COMMIT, Fraction(2)),
            ),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        first_frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        first_commit = commit_effect(first_frontier.book, descriptor.identity, "first")
        failed = fail(first_commit.book, descriptor.identity, "failure after first effect")
        self.assertEqual(failed.code, TxCode.OK)
        self.assertEqual(failed.transaction.committed, ("first",))

        resumed = recover(failed.book, descriptor.identity)
        self.assertEqual(resumed.code, TxCode.OK)
        self.assertEqual(resumed.transaction.state, TxState.IN_PROGRESS)
        self.assertEqual(resumed.transaction.failure, "failure after first effect")
        self.assertEqual(resumed.transaction.recoveries, 1)
        self.assertEqual(resumed.transaction.committed, ("first",))

        second_frontier = reach_next_marker(
            resumed.book, descriptor.identity, Fraction(2)
        )
        second_commit = commit_effect(
            second_frontier.book, descriptor.identity, "second"
        )
        self.assertEqual(second_commit.code, TxCode.OK)
        self.assertEqual(second_commit.transaction.committed, ("first", "second"))

        first_retry = commit_effect(
            second_commit.book, descriptor.identity, "first"
        )
        self.assertEqual(first_retry.code, TxCode.OK)
        self.assertIs(first_retry.book, second_commit.book)
        self.assertEqual(first_retry.transaction.committed, ("first", "second"))

    def test_progress_cannot_regress_after_a_marker_has_been_reached(self):
        """R1 C01/§16.12: an internal progress regression is InvariantViolation."""
        descriptor = make_spec(
            "tx-monotonic",
            (
                TxMarker("first", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("second", MarkerKind.COMMIT, Fraction(2)),
            ),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        committed = commit_effect(frontier.book, descriptor.identity, "first")

        regressive = reach_next_marker(
            committed.book, descriptor.identity, Fraction(0)
        )
        self.assertEqual(regressive.code, TxCode.INVARIANT_VIOLATION)
        self.assertIs(regressive.book, committed.book)
        self.assertEqual(regressive.transaction.progress_common, Fraction(1))

    def test_cancel_before_declared_boundary_preserves_applied_prefix(self):
        """R1 §7.3 plus authorized R4-010/C: cancel closes suffix, never erases prefix."""
        descriptor = make_spec(
            "tx-cancel-prefix",
            (
                TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("later-sample", MarkerKind.SAMPLE, Fraction(2)),
            ),
            boundaries=(
                IrreversibilityBoundary("irreversible", "commit", Fraction(3)),
            ),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        committed = commit_effect(frontier.book, descriptor.identity, "commit")

        cancelled = cancel(committed.book, descriptor.identity)
        self.assertEqual(cancelled.code, TxCode.OK)
        self.assertEqual(cancelled.transaction.state, TxState.CANCELLED)
        self.assertEqual(cancelled.transaction.committed, ("commit",))
        self.assertEqual(cancelled.transaction.sampled, ())
        self.assertEqual(cancelled.transaction.applied_irreversibility_boundaries, ())

    def test_applied_irreversibility_boundary_blocks_late_cancel_atomically(self):
        """R1 §7.3 plus R4-010/C: after the declared boundary, cancel is LateInput."""
        descriptor = make_spec(
            "tx-late-cancel",
            (TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),),
            boundaries=(
                IrreversibilityBoundary("irreversible", "commit", Fraction(2)),
            ),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        committed = commit_effect(frontier.book, descriptor.identity, "commit")
        boundary = apply_irreversibility_boundary(
            committed.book, descriptor.identity, "irreversible", Fraction(2)
        )
        self.assertEqual(boundary.code, TxCode.OK)

        late = cancel(boundary.book, descriptor.identity)
        self.assertEqual(late.code, TxCode.LATE_INPUT)
        self.assertIs(late.book, boundary.book)
        self.assertEqual(late.transaction.committed, ("commit",))
        self.assertEqual(
            late.transaction.applied_irreversibility_boundaries,
            (("irreversible", Fraction(2)),),
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
