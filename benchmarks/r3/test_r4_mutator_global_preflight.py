"""R4-011 disposition matrix for whole-book preflight versus target-local mutators.

The authorized policy requires whole-book validation for submit,
reach_next_marker and recover. Snapshot capture/restore also validate the
whole book. Other mutators validate only their target transaction and preserve
unrelated records, including an invalid sibling. Candidate-local R3 only.
"""
from __future__ import annotations

import unittest
from dataclasses import replace
from fractions import Fraction

from r3_transaction_core import (
    IrreversibilityBoundary, MarkerKind, Transaction, TransactionBook,
    TxCode, TxMarker, TxSpec, TxState, apply_irreversibility_boundary,
    cancel, commit_effect, complete, consume_base_time, consume_tw,
    enter_waiting, fail, reach_next_marker, recover, release_waiting,
    sample_marker, start, submit,
)


def make_spec(identity: str, *, markers=(), duration=0, automatic_tws=0,
              external_tws=0) -> TxSpec:
    """Create a minimal exact descriptor for one mutator scenario."""
    return TxSpec(
        identity=identity, generation=0, origin="cpu", destination="vdp",
        operation="write", profile="SMS-NTSC", payload="matrix",
        admitted_at=Fraction(0), start_at=Fraction(0),
        duration_base=Fraction(duration), automatic_tws=automatic_tws,
        external_tws=external_tws, markers=tuple(markers),
    )


def invalid_sibling() -> Transaction:
    """Return a locally invalid CANCELLED record with a residual frontier."""
    spec = make_spec(
        "invalid-sibling",
        markers=(TxMarker("sample", MarkerKind.SAMPLE, Fraction(0)),),
    )
    return Transaction(
        spec=spec, state=TxState.CANCELLED, ready_marker="sample",
    )


class R4MutatorGlobalPreflightTests(unittest.TestCase):
    def test_public_mutator_global_book_preflight_matrix(self):
        """Verify the authorized preflight scope across all public mutators."""
        sample = TxMarker("sample", MarkerKind.SAMPLE, Fraction(0))
        commit = TxMarker("commit", MarkerKind.COMMIT, Fraction(0))

        scenarios = (
            ("submit", lambda: (
                TransactionBook((invalid_sibling(),)),
                lambda book: submit(book, make_spec("new-request")),
                TxCode.INVALID_INPUT,
            )),
            ("start", lambda: (
                TransactionBook((
                    Transaction(make_spec("target-start")),
                    invalid_sibling(),
                )),
                lambda book: start(book, "target-start"),
                TxCode.OK,
            )),
            ("enter_waiting", lambda: (
                TransactionBook((
                    Transaction(make_spec("target-enter"), state=TxState.IN_PROGRESS),
                    invalid_sibling(),
                )),
                lambda book: enter_waiting(book, "target-enter", "external"),
                TxCode.OK,
            )),
            ("release_waiting", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-release"), state=TxState.WAITING,
                        wait_source="external",
                    ),
                    invalid_sibling(),
                )),
                lambda book: release_waiting(book, "target-release", "external"),
                TxCode.OK,
            )),
            ("reach_next_marker", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-reach", markers=(sample,)),
                        state=TxState.IN_PROGRESS,
                    ),
                    invalid_sibling(),
                )),
                lambda book: reach_next_marker(book, "target-reach", Fraction(0)),
                TxCode.INVARIANT_VIOLATION,
            )),
            ("sample_marker", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-sample", markers=(sample,)),
                        state=TxState.READY, ready_marker="sample",
                    ),
                    invalid_sibling(),
                )),
                lambda book: sample_marker(book, "target-sample", "sample", "0x5A"),
                TxCode.OK,
            )),
            ("commit_effect", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-commit", markers=(commit,)),
                        state=TxState.READY, ready_marker="commit",
                    ),
                    invalid_sibling(),
                )),
                lambda book: commit_effect(book, "target-commit", "commit"),
                TxCode.OK,
            )),
            ("consume_base_time", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-base", duration=1),
                        state=TxState.IN_PROGRESS,
                    ),
                    invalid_sibling(),
                )),
                lambda book: consume_base_time(book, "target-base", Fraction(1)),
                TxCode.OK,
            )),
            ("consume_tw", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-tw", automatic_tws=1),
                        state=TxState.IN_PROGRESS,
                    ),
                    invalid_sibling(),
                )),
                lambda book: consume_tw(book, "target-tw", automatic=True),
                TxCode.OK,
            )),
            ("complete", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-complete"),
                        state=TxState.IN_PROGRESS,
                    ),
                    invalid_sibling(),
                )),
                lambda book: complete(book, "target-complete"),
                TxCode.OK,
            )),
            ("cancel", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-cancel"),
                        state=TxState.IN_PROGRESS,
                    ),
                    invalid_sibling(),
                )),
                lambda book: cancel(book, "target-cancel"),
                TxCode.OK,
            )),
            ("fail", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-fail"),
                        state=TxState.IN_PROGRESS,
                    ),
                    invalid_sibling(),
                )),
                lambda book: fail(book, "target-fail", "fixture failure"),
                TxCode.OK,
            )),
            ("recover", lambda: (
                TransactionBook((
                    Transaction(
                        make_spec("target-recover"),
                        state=TxState.FAILED, failure="fixture failure",
                    ),
                    invalid_sibling(),
                )),
                lambda book: recover(book, "target-recover"),
                TxCode.INVARIANT_VIOLATION,
            )),
        )

        for name, build in scenarios:
            with self.subTest(mutator=name):
                original, invoke, expected_code = build()
                result = invoke(original)
                self.assertEqual(result.code, expected_code)
                if name == "submit":
                    self.assertEqual(original.transactions, (invalid_sibling(),))
                else:
                    self.assertEqual(original.transactions[1], invalid_sibling())

                if expected_code is TxCode.OK:
                    self.assertNotEqual(result.book, original)
                    if name != "submit":
                        self.assertEqual(result.book.transactions[1], original.transactions[1])
                else:
                    self.assertEqual(result.book, original)


    def test_target_local_mutators_reject_invalid_target_without_mutation(self):
        """Every target-local mutator rejects a malformed target atomically."""
        sample = TxMarker("sample", MarkerKind.SAMPLE, Fraction(1))
        commit = TxMarker("commit", MarkerKind.COMMIT, Fraction(2))
        spec = make_spec(
            "invalid-target",
            markers=(sample, commit),
            duration=1,
            automatic_tws=1,
            external_tws=1,
        )
        duplicate_sample_ledger = (("sample", "first"), ("sample", "duplicate"))

        def target(state, **kwargs):
            return Transaction(
                spec,
                state=state,
                sampled=duplicate_sample_ledger,
                **kwargs,
            )

        cases = (
            ("start", target(TxState.IN_PROGRESS),
             lambda book: start(book, "invalid-target")),
            ("enter_waiting", target(TxState.IN_PROGRESS),
             lambda book: enter_waiting(book, "invalid-target", "external")),
            ("release_waiting", target(TxState.WAITING, wait_source="external"),
             lambda book: release_waiting(book, "invalid-target", "external")),
            ("sample_marker", target(
                TxState.READY, progress_common=Fraction(2), ready_marker="commit"
            ), lambda book: sample_marker(book, "invalid-target", "sample", "0x5A")),
            ("commit_effect", target(
                TxState.READY, progress_common=Fraction(2), ready_marker="commit"
            ), lambda book: commit_effect(book, "invalid-target", "commit")),
            ("consume_base_time", target(TxState.IN_PROGRESS),
             lambda book: consume_base_time(book, "invalid-target", Fraction(0))),
            ("consume_tw", target(TxState.IN_PROGRESS),
             lambda book: consume_tw(book, "invalid-target", automatic=True)),
            ("complete", target(TxState.IN_PROGRESS),
             lambda book: complete(book, "invalid-target")),
            ("cancel", target(TxState.IN_PROGRESS),
             lambda book: cancel(book, "invalid-target")),
            ("fail", target(TxState.IN_PROGRESS),
             lambda book: fail(book, "invalid-target", "fixture failure")),
        )

        for name, invalid_target, invoke in cases:
            with self.subTest(mutator=name):
                valid_sibling = Transaction(make_spec("valid-sibling"))
                original = TransactionBook((invalid_target, valid_sibling))
                result = invoke(original)
                self.assertEqual(result.code, TxCode.INVARIANT_VIOLATION)
                self.assertIs(result.book, original)
                self.assertEqual(result.book, original)
                self.assertEqual(result.book.transactions[1], valid_sibling)


    def test_target_local_lookup_and_store_preserve_structurally_invalid_siblings(self):
        """Malformed unrelated records cannot crash or block a valid target mutation."""
        target = Transaction(make_spec("target-with-invalid-siblings"))
        non_transaction_sibling = object()
        malformed_descriptor_sibling = Transaction(spec=object())
        original = TransactionBook((
            target,
            non_transaction_sibling,
            malformed_descriptor_sibling,
        ))

        result = start(original, "target-with-invalid-siblings")

        self.assertEqual(result.code, TxCode.OK)
        self.assertIsNot(result.book, original)
        self.assertEqual(result.book.transactions[0].state, TxState.IN_PROGRESS)
        self.assertIs(result.book.transactions[1], non_transaction_sibling)
        self.assertIs(result.book.transactions[2], malformed_descriptor_sibling)
        self.assertIs(original.transactions[0], target)
        self.assertIs(original.transactions[1], non_transaction_sibling)
        self.assertIs(original.transactions[2], malformed_descriptor_sibling)


    def test_irreversibility_boundary_is_target_local_and_atomic(self):
        """The R4-010 boundary mutator follows the authorized target-local policy."""
        commit = TxMarker("commit", MarkerKind.COMMIT, Fraction(1))
        sample = TxMarker("sample", MarkerKind.SAMPLE, Fraction(3))
        boundary = IrreversibilityBoundary("commit-boundary", "commit", Fraction(2))
        spec = replace(
            make_spec("boundary-target", markers=(commit, sample)),
            irreversibility_boundaries=(boundary,),
        )
        target = Transaction(
            spec,
            state=TxState.IN_PROGRESS,
            progress_common=Fraction(1),
            committed=("commit",),
        )

        # A valid target must proceed despite an invalid sibling.
        invalid_sibling_record = invalid_sibling()
        original = TransactionBook((target, invalid_sibling_record))
        applied = apply_irreversibility_boundary(
            original, "boundary-target", "commit-boundary", Fraction(2)
        )
        self.assertEqual(applied.code, TxCode.OK)
        self.assertEqual(
            applied.transaction.applied_irreversibility_boundaries,
            (("commit-boundary", Fraction(2)),),
        )
        self.assertIs(applied.book.transactions[1], invalid_sibling_record)
        self.assertIs(original.transactions[0], target)

        # An invalid target must be rejected atomically despite a valid sibling.
        invalid_target = replace(
            target,
            sampled=(("sample", "first"), ("sample", "duplicate")),
        )
        valid_sibling_record = Transaction(make_spec("valid-sibling"))
        invalid_book = TransactionBook((invalid_target, valid_sibling_record))
        rejected = apply_irreversibility_boundary(
            invalid_book, "boundary-target", "commit-boundary", Fraction(2)
        )
        self.assertEqual(rejected.code, TxCode.INVARIANT_VIOLATION)
        self.assertIs(rejected.book, invalid_book)
        self.assertEqual(rejected.book, invalid_book)
        self.assertIs(rejected.book.transactions[1], valid_sibling_record)

    def test_irreversibility_boundary_skips_structurally_invalid_siblings(self):
        """Malformed siblings cannot crash a target-local boundary operation."""
        commit = TxMarker("commit", MarkerKind.COMMIT, Fraction(1))
        boundary = IrreversibilityBoundary("boundary", "commit", Fraction(2))
        spec = replace(
            make_spec("boundary-target", markers=(commit,)),
            irreversibility_boundaries=(boundary,),
        )
        target = Transaction(
            spec,
            state=TxState.IN_PROGRESS,
            progress_common=Fraction(1),
            committed=("commit",),
        )
        non_transaction_sibling = object()
        malformed_descriptor_sibling = Transaction(spec=object())
        original = TransactionBook((
            target, non_transaction_sibling, malformed_descriptor_sibling,
        ))

        result = apply_irreversibility_boundary(
            original, "boundary-target", "boundary", Fraction(2)
        )

        self.assertEqual(result.code, TxCode.OK)
        self.assertEqual(
            result.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(2)),),
        )
        self.assertIs(result.book.transactions[1], non_transaction_sibling)
        self.assertIs(result.book.transactions[2], malformed_descriptor_sibling)


if __name__ == "__main__":
    unittest.main(verbosity=2)
