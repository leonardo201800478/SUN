"""R4-010 candidate-local COMMIT -> SAMPLE order and recovery regressions.

These tests validate the explicit R3 model under disposition C. R2 is kept
immutable and is not used as a normative oracle for the newly separated
irreversibility boundary.
"""
from __future__ import annotations

import unittest
from fractions import Fraction

from r3_transaction_core import (
    MarkerKind,
    TransactionBook,
    TxCode,
    TxMarker,
    TxSpec,
    TxState,
    commit_effect,
    complete,
    fail,
    reach_next_marker,
    recover,
    sample_marker,
    start,
    submit,
)


def make_spec(identity: str) -> TxSpec:
    """Build a COMMIT@1 -> SAMPLE@2 transaction without inferred irreversibility."""
    return TxSpec(
        identity=identity,
        generation=0,
        origin="cpu",
        destination="vdp",
        operation="write",
        profile="SMS-NTSC",
        payload="commit-then-sample",
        admitted_at=Fraction(0),
        start_at=Fraction(0),
        duration_base=Fraction(0),
        automatic_tws=0,
        external_tws=0,
        markers=(
            TxMarker("commit", MarkerKind.COMMIT, Fraction(1)),
            TxMarker("sample", MarkerKind.SAMPLE, Fraction(2)),
        ),
    )


class CommitThenSampleOrderTests(unittest.TestCase):
    def test_commit_then_sample_order_completes_in_declared_order(self):
        spec = make_spec("commit-then-sample")
        admitted = submit(TransactionBook(), spec)
        self.assertEqual(admitted.code, TxCode.OK)
        started = start(admitted.book, spec.identity)
        self.assertEqual(started.code, TxCode.OK)

        commit_frontier = reach_next_marker(
            started.book, spec.identity, Fraction(1)
        )
        self.assertEqual(commit_frontier.transaction.ready_marker, "commit")
        committed = commit_effect(
            commit_frontier.book, spec.identity, "commit"
        )
        self.assertEqual(committed.code, TxCode.OK)
        self.assertEqual(committed.transaction.committed, ("commit",))

        sample_frontier = reach_next_marker(
            committed.book, spec.identity, Fraction(2)
        )
        self.assertEqual(sample_frontier.transaction.ready_marker, "sample")
        sampled = sample_marker(
            sample_frontier.book, spec.identity, "sample", "0x5A"
        )
        self.assertEqual(sampled.code, TxCode.OK)
        self.assertEqual(sampled.transaction.sampled, (("sample", "0x5A"),))

        finished = complete(sampled.book, spec.identity)
        self.assertEqual(finished.code, TxCode.OK)
        self.assertEqual(finished.transaction.state, TxState.COMPLETED)
        self.assertEqual(finished.transaction.committed, ("commit",))
        self.assertEqual(finished.transaction.sampled, (("sample", "0x5A"),))

    def test_partial_failure_recovery_does_not_repeat_commit_before_sample(self):
        spec = make_spec("commit-then-sample-recovery")
        admitted = submit(TransactionBook(), spec)
        started = start(admitted.book, spec.identity)
        frontier = reach_next_marker(started.book, spec.identity, Fraction(1))
        committed = commit_effect(frontier.book, spec.identity, "commit")
        failed = fail(committed.book, spec.identity, "fixture failure")
        self.assertEqual(failed.code, TxCode.OK)
        self.assertEqual(failed.transaction.committed, ("commit",))

        resumed = recover(failed.book, spec.identity)
        self.assertEqual(resumed.code, TxCode.OK)
        self.assertEqual(resumed.transaction.failure, "fixture failure")
        retry = commit_effect(resumed.book, spec.identity, "commit")
        self.assertEqual(retry.code, TxCode.OK)
        self.assertIs(retry.book, resumed.book)
        self.assertEqual(retry.transaction.committed, ("commit",))

        sample_frontier = reach_next_marker(
            retry.book, spec.identity, Fraction(2)
        )
        sampled = sample_marker(
            sample_frontier.book, spec.identity, "sample", "0xA5"
        )
        self.assertEqual(sampled.code, TxCode.OK)
        self.assertEqual(sampled.transaction.committed, ("commit",))
        self.assertEqual(sampled.transaction.sampled, (("sample", "0xA5"),))


if __name__ == "__main__":
    unittest.main(verbosity=2)
