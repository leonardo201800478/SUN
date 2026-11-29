"""Candidate-local characterization of the explicitly declared COMMIT -> SAMPLE order.

R1 §7.3 allows a transaction to require SAMPLE and COMMIT markers in different
orders. This test checks the second ordering in the independent R2 oracle and
the disposable R3 prototype. It does not infer physical simultaneity, define
COMMIT cancellation semantics, or modify either implementation.
"""
from __future__ import annotations

import sys
import unittest
from fractions import Fraction
from pathlib import Path

REFERENCE_PATH = Path(__file__).resolve().parents[2] / "verification" / "r2_reference"
sys.path.insert(0, str(REFERENCE_PATH))

from transaction_reference import (  # noqa: E402
    Marker as R2Marker,
    MarkerKind as R2MarkerKind,
    TransactionBook as R2TransactionBook,
    TransactionSpec as R2TransactionSpec,
    cancel as r2_cancel,
    fail as r2_fail,
    commit_effect as r2_commit_effect,
    complete as r2_complete,
    recover as r2_recover,
    reach_next_marker as r2_reach_next_marker,
    sample_marker as r2_sample_marker,
    start as r2_start,
    submit as r2_submit,
)
from r3_transaction_core import (  # noqa: E402
    MarkerKind as R3MarkerKind,
    TransactionBook as R3TransactionBook,
    TxMarker,
    TxSpec,
    cancel as r3_cancel,
    fail as r3_fail,
    commit_effect as r3_commit_effect,
    complete as r3_complete,
    recover as r3_recover,
    reach_next_marker as r3_reach_next_marker,
    sample_marker as r3_sample_marker,
    start as r3_start,
    submit as r3_submit,
)


def canonical_transaction(tx):
    """Project equivalent R2/R3 transaction fields without sharing code."""
    if tx is None:
        return None
    spec = tx.spec
    return (
        spec.identity,
        spec.generation,
        spec.origin,
        spec.destination,
        spec.operation,
        spec.profile,
        spec.payload,
        spec.admitted_at,
        spec.start_at,
        spec.duration_base,
        spec.automatic_tws,
        spec.external_tws,
        tuple(
            (marker.identity, marker.kind.value, marker.at_common, marker.irreversible)
            for marker in spec.markers
        ),
        tx.state.value,
        tx.progress_common,
        tx.base_consumed,
        tx.automatic_tw_consumed,
        tx.external_tw_consumed,
        tx.ready_marker,
        tx.wait_source,
        tx.sampled,
        tx.committed,
        tx.failure,
        tx.recoveries,
    )


def canonical_book(book):
    """Project the complete immutable book for R2/R3 differential comparison."""
    return tuple(canonical_transaction(tx) for tx in book.transactions)


class CommitThenSampleOrderTests(unittest.TestCase):
    def test_commit_then_sample_order_is_supported_by_r2_and_r3(self):
        """Apply COMMIT@1 before SAMPLE@2, then verify retry and completion."""
        identity = "tx-commit-then-sample"
        r2_spec = R2TransactionSpec(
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
                R2Marker("commit", R2MarkerKind.COMMIT, Fraction(1), True),
                R2Marker("sample", R2MarkerKind.SAMPLE, Fraction(2), False),
            ),
        )
        r3_spec = TxSpec(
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
                TxMarker("commit", R3MarkerKind.COMMIT, Fraction(1), True),
                TxMarker("sample", R3MarkerKind.SAMPLE, Fraction(2), False),
            ),
        )

        r2_book = R2TransactionBook()
        r3_book = R3TransactionBook()

        def apply(r2_operation, r3_operation, *args):
            nonlocal r2_book, r3_book
            r2_result = r2_operation(r2_book, *args)
            r3_result = r3_operation(r3_book, *args)
            self.assertEqual(r2_result.code.value, r3_result.code.value)
            self.assertEqual(canonical_book(r2_result.book), canonical_book(r3_result.book))
            self.assertEqual(
                canonical_transaction(r2_result.transaction),
                canonical_transaction(r3_result.transaction),
            )
            self.assertEqual(r2_result.value, r3_result.value)
            r2_book = r2_result.book
            r3_book = r3_result.book
            return r2_result, r3_result

        r2_admitted = r2_submit(r2_book, r2_spec)
        r3_admitted = r3_submit(r3_book, r3_spec)
        self.assertEqual(r2_admitted.code.value, r3_admitted.code.value)
        self.assertEqual(canonical_book(r2_admitted.book), canonical_book(r3_admitted.book))
        r2_book = r2_admitted.book
        r3_book = r3_admitted.book

        apply(r2_start, r3_start, identity)
        apply(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(1))
        committed, _ = apply(r2_commit_effect, r3_commit_effect, identity, "commit")
        self.assertEqual(committed.transaction.committed, ("commit",))

        # Retry the applied COMMIT: the ledger must not gain a duplicate.
        retried_commit, _ = apply(r2_commit_effect, r3_commit_effect, identity, "commit")
        self.assertEqual(retried_commit.transaction.committed, ("commit",))

        apply(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(2))
        sampled, _ = apply(
            r2_sample_marker, r3_sample_marker, identity, "sample", "0xA5"
        )
        self.assertEqual(sampled.transaction.sampled, (("sample", "0xA5"),))

        # A repeated SAMPLE returns the first captured value without re-sampling.
        retried_sample, _ = apply(
            r2_sample_marker, r3_sample_marker, identity, "sample", "0x5A"
        )
        self.assertEqual(retried_sample.value, "0xA5")
        self.assertEqual(retried_sample.transaction.sampled, (("sample", "0xA5"),))

        completed, _ = apply(r2_complete, r3_complete, identity)
        self.assertEqual(completed.transaction.state.value, "Completed")
        self.assertEqual(completed.transaction.committed, ("commit",))
        self.assertEqual(completed.transaction.sampled, (("sample", "0xA5"),))

    def test_commit_then_sample_partial_failure_recovers_exactly_once(self):
        """Preserve an applied COMMIT prefix while recovering the pending SAMPLE suffix."""
        identity = "tx-commit-then-sample-recovery"
        r2_spec = R2TransactionSpec(
            identity=identity,
            generation=0,
            origin="cpu",
            destination="vdp",
            operation="write",
            profile="SMS-NTSC",
            payload="commit-prefix-recovery",
            admitted_at=Fraction(0),
            start_at=Fraction(0),
            duration_base=Fraction(0),
            automatic_tws=0,
            external_tws=0,
            markers=(
                R2Marker("commit", R2MarkerKind.COMMIT, Fraction(1), False),
                R2Marker("sample", R2MarkerKind.SAMPLE, Fraction(2), False),
            ),
        )
        r3_spec = TxSpec(
            identity=identity,
            generation=0,
            origin="cpu",
            destination="vdp",
            operation="write",
            profile="SMS-NTSC",
            payload="commit-prefix-recovery",
            admitted_at=Fraction(0),
            start_at=Fraction(0),
            duration_base=Fraction(0),
            automatic_tws=0,
            external_tws=0,
            markers=(
                TxMarker("commit", R3MarkerKind.COMMIT, Fraction(1), False),
                TxMarker("sample", R3MarkerKind.SAMPLE, Fraction(2), False),
            ),
        )
        r2_book = R2TransactionBook()
        r3_book = R3TransactionBook()
        r2_admitted = r2_submit(r2_book, r2_spec)
        r3_admitted = r3_submit(r3_book, r3_spec)
        self.assertEqual(r2_admitted.code.value, r3_admitted.code.value)
        self.assertEqual(canonical_book(r2_admitted.book), canonical_book(r3_admitted.book))
        r2_book, r3_book = r2_admitted.book, r3_admitted.book

        def apply_pair(r2_operation, r3_operation, *args):
            nonlocal r2_book, r3_book
            r2_result = r2_operation(r2_book, *args)
            r3_result = r3_operation(r3_book, *args)
            self.assertEqual(r2_result.code.value, r3_result.code.value)
            self.assertEqual(canonical_book(r2_result.book), canonical_book(r3_result.book))
            self.assertEqual(
                canonical_transaction(r2_result.transaction),
                canonical_transaction(r3_result.transaction),
            )
            r2_book, r3_book = r2_result.book, r3_result.book
            return r2_result

        apply_pair(r2_start, r3_start, identity)
        apply_pair(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(1))
        committed = apply_pair(r2_commit_effect, r3_commit_effect, identity, "commit")
        self.assertEqual(committed.transaction.committed, ("commit",))

        failed = apply_pair(r2_fail, r3_fail, identity, "transient failure")
        self.assertEqual(failed.transaction.state.value, "Failed")
        self.assertEqual(failed.transaction.committed, ("commit",))

        resumed = apply_pair(r2_recover, r3_recover, identity)
        self.assertEqual(resumed.transaction.state.value, "InProgress")
        self.assertEqual(resumed.transaction.committed, ("commit",))

        # Retrying the applied prefix must not duplicate it after recovery.
        retried = apply_pair(r2_commit_effect, r3_commit_effect, identity, "commit")
        self.assertEqual(retried.transaction.committed, ("commit",))

        apply_pair(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(2))
        sampled = apply_pair(r2_sample_marker, r3_sample_marker, identity, "sample", "0xA5")
        self.assertEqual(sampled.transaction.sampled, (("sample", "0xA5"),))
        completed = apply_pair(r2_complete, r3_complete, identity)
        self.assertEqual(completed.transaction.state.value, "Completed")
        self.assertEqual(completed.transaction.committed, ("commit",))
        self.assertEqual(completed.transaction.sampled, (("sample", "0xA5"),))

    def test_commit_false_with_pending_suffix_sample_blocks_cancel_in_current_models(self):
        """Characterize T-R4-010-DISC-01 without selecting its normative outcome."""
        identity = "tx-commit-false-pending-suffix"
        r2_spec = R2TransactionSpec(
            identity=identity,
            generation=0,
            origin="cpu",
            destination="vdp",
            operation="write",
            profile="SMS-NTSC",
            payload="commit-false-with-suffix",
            admitted_at=Fraction(0),
            start_at=Fraction(0),
            duration_base=Fraction(0),
            automatic_tws=0,
            external_tws=0,
            markers=(
                R2Marker("sample-before", R2MarkerKind.SAMPLE, Fraction(1), False),
                R2Marker("commit", R2MarkerKind.COMMIT, Fraction(2), False),
                R2Marker("sample-after", R2MarkerKind.SAMPLE, Fraction(3), False),
            ),
        )
        r3_spec = TxSpec(
            identity=identity,
            generation=0,
            origin="cpu",
            destination="vdp",
            operation="write",
            profile="SMS-NTSC",
            payload="commit-false-with-suffix",
            admitted_at=Fraction(0),
            start_at=Fraction(0),
            duration_base=Fraction(0),
            automatic_tws=0,
            external_tws=0,
            markers=(
                TxMarker("sample-before", R3MarkerKind.SAMPLE, Fraction(1), False),
                TxMarker("commit", R3MarkerKind.COMMIT, Fraction(2), False),
                TxMarker("sample-after", R3MarkerKind.SAMPLE, Fraction(3), False),
            ),
        )
        r2_book = R2TransactionBook()
        r3_book = R3TransactionBook()
        r2_admitted = r2_submit(r2_book, r2_spec)
        r3_admitted = r3_submit(r3_book, r3_spec)
        self.assertEqual(r2_admitted.code.value, r3_admitted.code.value)
        self.assertEqual(canonical_book(r2_admitted.book), canonical_book(r3_admitted.book))
        r2_book, r3_book = r2_admitted.book, r3_admitted.book

        def apply_pair(r2_operation, r3_operation, *args):
            nonlocal r2_book, r3_book
            r2_result = r2_operation(r2_book, *args)
            r3_result = r3_operation(r3_book, *args)
            self.assertEqual(r2_result.code.value, r3_result.code.value)
            self.assertEqual(canonical_book(r2_result.book), canonical_book(r3_result.book))
            self.assertEqual(
                canonical_transaction(r2_result.transaction),
                canonical_transaction(r3_result.transaction),
            )
            r2_book, r3_book = r2_result.book, r3_result.book
            return r2_result

        apply_pair(r2_start, r3_start, identity)
        apply_pair(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(1))
        apply_pair(r2_sample_marker, r3_sample_marker, identity, "sample-before", "0x11")
        apply_pair(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(2))
        committed = apply_pair(r2_commit_effect, r3_commit_effect, identity, "commit")
        self.assertEqual(committed.transaction.committed, ("commit",))

        # The suffix SAMPLE@3 remains pending because current cancel() is blocked.
        before_cancel_r2, before_cancel_r3 = r2_book, r3_book
        cancelled = apply_pair(r2_cancel, r3_cancel, identity)
        self.assertEqual(cancelled.code.value, "LateInput")
        self.assertIs(r2_book, before_cancel_r2)
        self.assertIs(r3_book, before_cancel_r3)
        self.assertEqual(cancelled.transaction.sampled, (("sample-before", "0x11"),))
        self.assertEqual(cancelled.transaction.committed, ("commit",))
        self.assertEqual(cancelled.transaction.state.value, "InProgress")

    def test_current_models_allow_cancel_before_commit_application_for_both_flags(self):
        """Characterize current behavior only; this does not decide R4-010 semantics."""
        for irreversible in (False, True):
            identity = f"tx-cancel-before-commit-{irreversible}"
            r2_spec = R2TransactionSpec(
                identity=identity,
                generation=0,
                origin="cpu",
                destination="vdp",
                operation="write",
                profile="SMS-NTSC",
                payload="pending-commit",
                admitted_at=Fraction(0),
                start_at=Fraction(0),
                duration_base=Fraction(0),
                automatic_tws=0,
                external_tws=0,
                markers=(
                    R2Marker(
                        "commit", R2MarkerKind.COMMIT, Fraction(1), irreversible
                    ),
                ),
            )
            r3_spec = TxSpec(
                identity=identity,
                generation=0,
                origin="cpu",
                destination="vdp",
                operation="write",
                profile="SMS-NTSC",
                payload="pending-commit",
                admitted_at=Fraction(0),
                start_at=Fraction(0),
                duration_base=Fraction(0),
                automatic_tws=0,
                external_tws=0,
                markers=(
                    TxMarker("commit", R3MarkerKind.COMMIT, Fraction(1), irreversible),
                ),
            )
            r2_book = R2TransactionBook()
            r3_book = R3TransactionBook()

            def apply_pair(r2_operation, r3_operation, *args):
                nonlocal r2_book, r3_book
                r2_result = r2_operation(r2_book, *args)
                r3_result = r3_operation(r3_book, *args)
                self.assertEqual(r2_result.code.value, r3_result.code.value)
                self.assertEqual(
                    canonical_book(r2_result.book), canonical_book(r3_result.book)
                )
                self.assertEqual(
                    canonical_transaction(r2_result.transaction),
                    canonical_transaction(r3_result.transaction),
                )
                r2_book = r2_result.book
                r3_book = r3_result.book
                return r2_result

            r2_admitted = r2_submit(r2_book, r2_spec)
            r3_admitted = r3_submit(r3_book, r3_spec)
            self.assertEqual(r2_admitted.code.value, r3_admitted.code.value)
            self.assertEqual(
                canonical_book(r2_admitted.book), canonical_book(r3_admitted.book)
            )
            r2_book = r2_admitted.book
            r3_book = r3_admitted.book
            self.assertEqual(r2_admitted.code.value, "Ok")
            apply_pair(r2_start, r3_start, identity)
            apply_pair(r2_reach_next_marker, r3_reach_next_marker, identity, Fraction(1))
            cancelled = apply_pair(r2_cancel, r3_cancel, identity)

            self.assertEqual(cancelled.code.value, "Ok")
            self.assertEqual(cancelled.transaction.state.value, "Cancelled")
            self.assertEqual(cancelled.transaction.committed, ())
            self.assertIsNone(cancelled.transaction.ready_marker)

