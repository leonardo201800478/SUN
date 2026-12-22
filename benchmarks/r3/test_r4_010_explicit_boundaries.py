"""R4-010 explicit irreversibility-boundary tests for the disposable R3 model."""
from __future__ import annotations

import hashlib
import unittest
from dataclasses import replace
from fractions import Fraction

from p_d_discrete_agenda import AgendaState
from p_e_sync_on_demand import SyncState
from r3_candidate_snapshots import (
    SnapshotArtifact,
    SnapshotCode,
    _canonical_payload,
    capture,
    restore,
)
from r3_transaction_core import (
    IrreversibilityBoundary,
    MarkerKind,
    Transaction,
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
    _validate_book,
)


def spec(identity="tx-boundary", *, later_marker=False):
    markers = (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),)
    if later_marker:
        markers += (TxMarker("later", MarkerKind.SAMPLE, Fraction(2)),)
    return TxSpec(
        identity, 0, "cpu", "vdp", "write", "SMS-NTSC", "payload",
        Fraction(0), Fraction(0), Fraction(3), 0, 0, markers,
        (IrreversibilityBoundary("boundary", "effect", Fraction(2)),),
    )


def committed_book(descriptor=None):
    descriptor = descriptor or spec()
    admitted = submit(TransactionBook(), descriptor)
    started = start(admitted.book, descriptor.identity)
    reached = reach_next_marker(started.book, descriptor.identity, Fraction(1))
    return commit_effect(reached.book, descriptor.identity, "effect").book


class ExplicitIrreversibilityBoundaryTests(unittest.TestCase):
    def test_applied_effect_remains_cancellable_before_boundary(self):
        book = committed_book()
        result = cancel(book, "tx-boundary")
        self.assertEqual(result.code, TxCode.OK)
        self.assertEqual(result.transaction.state, TxState.CANCELLED)
        self.assertEqual(result.transaction.committed, ("effect",))
        self.assertEqual(result.transaction.applied_irreversibility_boundaries, ())

    def test_boundary_is_separate_exact_ledger_and_blocks_cancel(self):
        book = committed_book()
        applied = apply_irreversibility_boundary(
            book, "tx-boundary", "boundary", Fraction(2)
        )
        self.assertEqual(applied.code, TxCode.OK)
        self.assertEqual(applied.transaction.committed, ("effect",))
        self.assertEqual(applied.transaction.progress_common, Fraction(2))
        self.assertEqual(
            applied.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(2)),),
        )
        retried = apply_irreversibility_boundary(
            applied.book, "tx-boundary", "boundary", Fraction(2)
        )
        self.assertEqual(retried.code, TxCode.OK)
        self.assertEqual(retried.book, applied.book)
        cancelled = cancel(applied.book, "tx-boundary")
        self.assertEqual(cancelled.code, TxCode.LATE_INPUT)
        self.assertIs(cancelled.book, applied.book)

    def test_boundary_at_declared_instant_blocks_until_effect_is_applied(self):
        descriptor = spec()
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        blocked = apply_irreversibility_boundary(
            active.book, descriptor.identity, "boundary", Fraction(2)
        )
        self.assertEqual(blocked.code, TxCode.BLOCKED)
        self.assertIn("target effect has not been applied", blocked.detail)
        self.assertIs(blocked.book, active.book)

    def test_divergent_retry_after_applied_boundary_is_rejected_atomically(self):
        book = committed_book()
        applied = apply_irreversibility_boundary(
            book, "tx-boundary", "boundary", Fraction(2)
        )
        divergent = apply_irreversibility_boundary(
            applied.book, "tx-boundary", "boundary", Fraction(3)
        )
        self.assertEqual(divergent.code, TxCode.INVALID_INPUT)
        self.assertIs(divergent.book, applied.book)
        self.assertEqual(
            divergent.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(2)),),
        )

    def test_failure_recovery_preserves_applied_boundary_and_cancel_remains_late(self):
        book = committed_book()
        applied = apply_irreversibility_boundary(
            book, "tx-boundary", "boundary", Fraction(2)
        )
        failed = fail(applied.book, "tx-boundary", "failure after boundary")
        recovered = recover(failed.book, "tx-boundary")
        cancelled = cancel(recovered.book, "tx-boundary")

        self.assertEqual(failed.code, TxCode.OK)
        self.assertEqual(recovered.code, TxCode.OK)
        self.assertEqual(cancelled.code, TxCode.LATE_INPUT)
        self.assertEqual(
            recovered.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(2)),),
        )
        self.assertEqual(recovered.transaction.committed, ("effect",))
        self.assertIs(cancelled.book, recovered.book)

    def test_boundary_cannot_precede_effect_or_be_unknown(self):
        book = committed_book()
        early = apply_irreversibility_boundary(
            book, "tx-boundary", "boundary", Fraction(3, 2)
        )
        unknown = apply_irreversibility_boundary(
            book, "tx-boundary", "missing", Fraction(2)
        )
        self.assertEqual(early.code, TxCode.BLOCKED)
        self.assertEqual(unknown.code, TxCode.INVALID_INPUT)
        self.assertIs(early.book, book)
        self.assertIs(unknown.book, book)

    def test_coincident_commit_and_irreversibility_are_one_atomic_transition(self):
        descriptor = TxSpec(
            "tx-coincident-commit", 0, "cpu", "vdp", "write", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
            (IrreversibilityBoundary("boundary", "effect", Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        self.assertEqual(admitted.code, TxCode.OK)
        active = start(admitted.book, descriptor.identity)
        reached = reach_next_marker(active.book, descriptor.identity, Fraction(1))

        committed = commit_effect(reached.book, descriptor.identity, "effect")
        tx = committed.transaction
        self.assertEqual(committed.code, TxCode.OK)
        self.assertEqual(tx.committed, ("effect",))
        self.assertEqual(
            tx.applied_irreversibility_boundaries,
            (("boundary", Fraction(1)),),
        )
        self.assertIsNone(_validate_book(committed.book))

        # Retry is idempotent and cannot expose a commit-only intermediate.
        retried = commit_effect(committed.book, descriptor.identity, "effect")
        self.assertEqual(retried.code, TxCode.OK)
        self.assertIs(retried.book, committed.book)
        cancelled = cancel(committed.book, descriptor.identity)
        self.assertEqual(cancelled.code, TxCode.LATE_INPUT)
        self.assertIs(cancelled.book, committed.book)

        # The explicit boundary API is an idempotent view of the same marker.
        boundary_retry = apply_irreversibility_boundary(
            committed.book, descriptor.identity, "boundary", Fraction(1)
        )
        self.assertEqual(boundary_retry.code, TxCode.OK)
        self.assertIs(boundary_retry.book, committed.book)

    def test_coincident_sample_and_irreversibility_are_one_atomic_transition(self):
        descriptor = TxSpec(
            "tx-coincident-sample", 0, "cpu", "vdp", "read", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),),
            (IrreversibilityBoundary("boundary", "sample", Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        reached = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        sampled = sample_marker(
            reached.book, descriptor.identity, "sample", "0x5A"
        )
        self.assertEqual(sampled.code, TxCode.OK)
        self.assertEqual(sampled.value, "0x5A")
        self.assertEqual(sampled.transaction.sampled, (("sample", "0x5A"),))
        self.assertEqual(
            sampled.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(1)),),
        )
        retry = sample_marker(
            sampled.book, descriptor.identity, "sample", "different"
        )
        self.assertEqual(retry.code, TxCode.OK)
        self.assertEqual(retry.value, "0x5A")
        self.assertIs(retry.book, sampled.book)
        cancelled = cancel(sampled.book, descriptor.identity)
        self.assertEqual(cancelled.code, TxCode.LATE_INPUT)

    def test_reversible_commit_without_boundary_remains_cancellable(self):
        descriptor = TxSpec(
            "tx-reversible-commit", 0, "cpu", "vdp", "write", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        reached = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        committed = commit_effect(reached.book, descriptor.identity, "effect")
        cancelled = cancel(committed.book, descriptor.identity)
        self.assertEqual(committed.code, TxCode.OK)
        self.assertEqual(cancelled.code, TxCode.OK)
        self.assertEqual(cancelled.transaction.state, TxState.CANCELLED)
        self.assertEqual(cancelled.transaction.committed, ("effect",))
        self.assertEqual(cancelled.transaction.applied_irreversibility_boundaries, ())

    def test_reversible_sample_without_boundary_remains_cancellable(self):
        descriptor = TxSpec(
            "tx-reversible-sample", 0, "cpu", "vdp", "read", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("sample", MarkerKind.SAMPLE, Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        reached = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        sampled = sample_marker(
            reached.book, descriptor.identity, "sample", "0x5A"
        )
        cancelled = cancel(sampled.book, descriptor.identity)
        self.assertEqual(cancelled.code, TxCode.OK)
        self.assertEqual(cancelled.transaction.sampled, (("sample", "0x5A"),))
        self.assertEqual(cancelled.transaction.applied_irreversibility_boundaries, ())

    def test_coincident_boundary_rejects_unordered_peer_marker_at_same_instant(self):
        descriptor = TxSpec(
            "tx-coincident-peer", 0, "cpu", "vdp", "write", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (
                TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("peer", MarkerKind.SAMPLE, Fraction(1)),
            ),
            (IrreversibilityBoundary("boundary", "effect", Fraction(1)),),
        )
        result = submit(TransactionBook(), descriptor)
        self.assertEqual(result.code, TxCode.INVALID_INPUT)
        self.assertEqual(result.book, TransactionBook())

    def test_coincident_boundary_survives_failure_recovery_without_duplicate_effect(self):
        descriptor = TxSpec(
            "tx-coincident-recovery", 0, "cpu", "vdp", "write", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
            (IrreversibilityBoundary("boundary", "effect", Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        reached = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        committed = commit_effect(reached.book, descriptor.identity, "effect")
        failed = fail(committed.book, descriptor.identity, "failure after atomic commit")
        recovered = recover(failed.book, descriptor.identity)
        retried = commit_effect(recovered.book, descriptor.identity, "effect")
        self.assertEqual(failed.code, TxCode.OK)
        self.assertEqual(recovered.code, TxCode.OK)
        self.assertEqual(retried.code, TxCode.OK)
        self.assertIs(retried.book, recovered.book)
        self.assertEqual(retried.transaction.committed, ("effect",))
        self.assertEqual(
            retried.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(1)),),
        )

    def test_coincident_boundary_snapshot_before_and_after_commit_has_no_intermediate_cut(self):
        descriptor = TxSpec(
            "tx-coincident-snapshot", 0, "cpu", "vdp", "write", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
            (IrreversibilityBoundary("boundary", "effect", Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)

        candidates = (
            (
                "P-D",
                AgendaState(transactions=active.book),
                "P-D-R3-W09-1",
                AgendaState(),
            ),
            (
                "P-E",
                SyncState((), (), transactions=active.book),
                "P-E-R3-W09-1",
                SyncState((), ()),
            ),
        )
        for candidate, before_state, version, empty_state in candidates:
            with self.subTest(candidate=candidate):
                before = capture(
                    candidate, before_state, profile="SMS-NTSC",
                    model_version=version, input_cursor=0,
                )
                self.assertEqual(before.code, SnapshotCode.OK)
                restored_before = restore(
                    empty_state, before.artifact,
                    expected_candidate=candidate, expected_profile="SMS-NTSC",
                    expected_version=version,
                )
                self.assertEqual(restored_before.code, SnapshotCode.OK)
                self.assertEqual(restored_before.restored_state, before_state)

                reached = reach_next_marker(
                    restored_before.restored_state.transactions,
                    descriptor.identity, Fraction(1),
                )
                committed = commit_effect(reached.book, descriptor.identity, "effect")
                self.assertEqual(committed.transaction.committed, ("effect",))
                self.assertEqual(
                    committed.transaction.applied_irreversibility_boundaries,
                    (("boundary", Fraction(1)),),
                )
                after_state = (
                    AgendaState(transactions=committed.book)
                    if candidate == "P-D"
                    else SyncState((), (), transactions=committed.book)
                )
                after = capture(
                    candidate, after_state, profile="SMS-NTSC",
                    model_version=version, input_cursor=1,
                )
                self.assertEqual(after.code, SnapshotCode.OK)
                restored_after = restore(
                    empty_state, after.artifact,
                    expected_candidate=candidate, expected_profile="SMS-NTSC",
                    expected_version=version,
                )
                self.assertEqual(restored_after.code, SnapshotCode.OK)
                self.assertEqual(restored_after.restored_state, after_state)

    def test_validator_rejects_commit_only_or_sample_only_coincident_intermediate(self):
        for marker_kind in (MarkerKind.COMMIT, MarkerKind.SAMPLE):
            with self.subTest(marker_kind=marker_kind):
                identity = f"tx-forged-coincident-{marker_kind.value}"
                descriptor = TxSpec(
                    identity, 0, "cpu", "vdp",
                    "write" if marker_kind == MarkerKind.COMMIT else "read",
                    "SMS-NTSC", "payload", Fraction(0), Fraction(0), Fraction(2),
                    0, 0,
                    (TxMarker("effect", marker_kind, Fraction(1)),),
                    (IrreversibilityBoundary("boundary", "effect", Fraction(1)),),
                )
                admitted = submit(TransactionBook(), descriptor)
                active = start(admitted.book, identity)
                reached = reach_next_marker(active.book, identity, Fraction(1))
                if marker_kind == MarkerKind.COMMIT:
                    intermediate_tx = replace(
                        reached.transaction,
                        state=TxState.IN_PROGRESS,
                        ready_marker=None,
                        committed=("effect",),
                    )
                else:
                    intermediate_tx = replace(
                        reached.transaction,
                        state=TxState.IN_PROGRESS,
                        ready_marker=None,
                        sampled=(("effect", "0x5A"),),
                    )
                intermediate_book = TransactionBook((intermediate_tx,))
                self.assertIsNotNone(_validate_book(intermediate_book))
                rejected = cancel(intermediate_book, identity)
                self.assertEqual(rejected.code, TxCode.INVARIANT_VIOLATION)
                self.assertIs(rejected.book, intermediate_book)

    def test_cancel_at_coincident_boundary_frontier_is_blocked_until_atomic_effect(self):
        for marker_kind in (MarkerKind.COMMIT, MarkerKind.SAMPLE):
            with self.subTest(marker_kind=marker_kind):
                marker_id = "effect"
                descriptor = TxSpec(
                    f"tx-coincident-cancel-{marker_kind.value}", 0, "cpu", "vdp",
                    "write" if marker_kind == MarkerKind.COMMIT else "read",
                    "SMS-NTSC", "payload", Fraction(0), Fraction(0), Fraction(2),
                    0, 0,
                    (TxMarker(marker_id, marker_kind, Fraction(1)),),
                    (IrreversibilityBoundary("boundary", marker_id, Fraction(1)),),
                )
                admitted = submit(TransactionBook(), descriptor)
                active = start(admitted.book, descriptor.identity)
                reached = reach_next_marker(
                    active.book, descriptor.identity, Fraction(1)
                )
                blocked = cancel(reached.book, descriptor.identity)
                self.assertEqual(blocked.code, TxCode.BLOCKED)
                self.assertIs(blocked.book, reached.book)

                if marker_kind == MarkerKind.COMMIT:
                    applied = commit_effect(
                        reached.book, descriptor.identity, marker_id
                    )
                else:
                    applied = sample_marker(
                        reached.book, descriptor.identity, marker_id, "0x5A"
                    )
                self.assertEqual(applied.code, TxCode.OK)
                self.assertEqual(
                    applied.transaction.applied_irreversibility_boundaries,
                    (("boundary", Fraction(1)),),
                )
                late = cancel(applied.book, descriptor.identity)
                self.assertEqual(late.code, TxCode.LATE_INPUT)
                self.assertIs(late.book, applied.book)

    def test_coincident_boundary_may_not_be_applied_before_its_effect(self):
        descriptor = TxSpec(
            "tx-coincident-not-early", 0, "cpu", "vdp", "write", "SMS-NTSC",
            "payload", Fraction(0), Fraction(0), Fraction(2), 0, 0,
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
            (IrreversibilityBoundary("boundary", "effect", Fraction(1)),),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        blocked = apply_irreversibility_boundary(
            active.book, descriptor.identity, "boundary", Fraction(1)
        )
        self.assertEqual(blocked.code, TxCode.BLOCKED)
        self.assertIs(blocked.book, active.book)
        self.assertEqual(blocked.transaction.committed, ())
        self.assertEqual(blocked.transaction.applied_irreversibility_boundaries, ())

    def test_boundary_descriptor_must_not_precede_target_effect(self):
        """Earlier boundaries are invalid; equality is covered by atomicity tests."""
        original = spec()
        for boundary_at in (Fraction(1, 2),):
            with self.subTest(boundary_at=boundary_at):
                invalid = replace(
                    original,
                    irreversibility_boundaries=(
                        IrreversibilityBoundary("boundary", "effect", boundary_at),
                    ),
                )
                initial = TransactionBook()
                result = submit(initial, invalid)
                self.assertEqual(result.code, TxCode.INVALID_INPUT)
                self.assertIs(result.book, initial)

    def test_boundary_cannot_be_applied_after_its_declared_instant(self):
        book = committed_book()
        late = apply_irreversibility_boundary(
            book, "tx-boundary", "boundary", Fraction(3)
        )
        self.assertEqual(late.code, TxCode.BLOCKED)
        self.assertIn("declared instant", late.detail)
        self.assertIs(late.book, book)

    def test_pending_marker_at_boundary_blocks_without_insertion_precedence(self):
        descriptor = spec(later_marker=True)
        book = committed_book(descriptor)
        blocked = apply_irreversibility_boundary(
            book, descriptor.identity, "boundary", Fraction(2)
        )
        self.assertEqual(blocked.code, TxCode.BLOCKED)
        self.assertIn("pending marker", blocked.detail)
        self.assertIs(blocked.book, book)

    def test_validator_rejects_forged_boundary_crossing_pending_marker(self):
        descriptor = spec(later_marker=True)
        book = committed_book(descriptor)
        tx = book.transactions[0]
        forged = replace(
            tx,
            applied_irreversibility_boundaries=(("boundary", Fraction(2)),),
        )
        self.assertIn(
            "invalid applied irreversibility ledger",
            _validate_book(TransactionBook((forged,))),
        )

    def test_validator_rejects_regressive_multi_boundary_ledger(self):
        descriptor = TxSpec(
            "tx-multiple-boundaries", 0, "cpu", "vdp", "write",
            "SMS-NTSC", "payload", Fraction(0), Fraction(0), Fraction(4),
            0, 0,
            (
                TxMarker("effect-earlier", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("effect-later", MarkerKind.COMMIT, Fraction(2)),
            ),
            (
                IrreversibilityBoundary("boundary-earlier", "effect-earlier", Fraction(3)),
                IrreversibilityBoundary("boundary-later", "effect-later", Fraction(4)),
            ),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        first = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        first_commit = commit_effect(first.book, descriptor.identity, "effect-earlier")
        second = reach_next_marker(first_commit.book, descriptor.identity, Fraction(2))
        second_commit = commit_effect(second.book, descriptor.identity, "effect-later")
        first_boundary = apply_irreversibility_boundary(
            second_commit.book, descriptor.identity, "boundary-earlier", Fraction(3)
        )
        second_boundary = apply_irreversibility_boundary(
            first_boundary.book, descriptor.identity, "boundary-later", Fraction(4)
        )
        self.assertEqual(second_boundary.code, TxCode.OK)

        transaction = second_boundary.book.transactions[0]
        forged = replace(
            transaction,
            applied_irreversibility_boundaries=(
                ("boundary-later", Fraction(4)),
                ("boundary-earlier", Fraction(3)),
            ),
        )
        self.assertIn(
            "invalid applied irreversibility ledger",
            _validate_book(TransactionBook((forged,))),
        )

    def test_validator_rejects_duplicate_boundary_identity(self):
        descriptor = TxSpec(
            "tx-duplicate-boundary-id", 0, "cpu", "vdp", "write",
            "SMS-NTSC", "payload", Fraction(0), Fraction(0), Fraction(4),
            0, 0,
            (
                TxMarker("effect-a", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("effect-b", MarkerKind.COMMIT, Fraction(2)),
            ),
            (
                IrreversibilityBoundary("same-boundary", "effect-a", Fraction(3)),
                IrreversibilityBoundary("same-boundary", "effect-b", Fraction(4)),
            ),
        )
        self.assertIn("invalid irreversibility boundary descriptor", __import__(
            "r3_transaction_core"
        )._validate_spec(descriptor))

    def test_validator_rejects_multiple_boundaries_for_one_effect(self):
        descriptor = TxSpec(
            "tx-multiple-boundaries-one-effect", 0, "cpu", "vdp", "write",
            "SMS-NTSC", "payload", Fraction(0), Fraction(0), Fraction(4),
            0, 0,
            (TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),),
            (
                IrreversibilityBoundary("boundary-a", "effect", Fraction(2)),
                IrreversibilityBoundary("boundary-b", "effect", Fraction(3)),
            ),
        )
        self.assertEqual(
            __import__("r3_transaction_core")._validate_spec(descriptor),
            "multiple irreversibility boundaries target one effect",
        )

    def test_distinct_boundaries_at_same_instant_are_valid_and_applicable(self):
        descriptor = TxSpec(
            "tx-simultaneous-boundaries", 0, "cpu", "vdp", "write",
            "SMS-NTSC", "payload", Fraction(0), Fraction(0), Fraction(3),
            0, 0,
            (
                TxMarker("effect-a", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("effect-b", MarkerKind.COMMIT, Fraction(1)),
            ),
            (
                IrreversibilityBoundary("boundary-a", "effect-a", Fraction(2)),
                IrreversibilityBoundary("boundary-b", "effect-b", Fraction(2)),
            ),
        )
        admitted = submit(TransactionBook(), descriptor)
        active = start(admitted.book, descriptor.identity)
        first_frontier = reach_next_marker(active.book, descriptor.identity, Fraction(1))
        first_commit = commit_effect(first_frontier.book, descriptor.identity, "effect-a")
        second_frontier = reach_next_marker(first_commit.book, descriptor.identity, Fraction(1))
        second_commit = commit_effect(second_frontier.book, descriptor.identity, "effect-b")
        first_boundary = apply_irreversibility_boundary(
            second_commit.book, descriptor.identity, "boundary-a", Fraction(2)
        )
        second_boundary = apply_irreversibility_boundary(
            first_boundary.book, descriptor.identity, "boundary-b", Fraction(2)
        )

        self.assertEqual(first_boundary.code, TxCode.OK)
        self.assertEqual(second_boundary.code, TxCode.OK)
        self.assertEqual(
            second_boundary.transaction.applied_irreversibility_boundaries,
            (("boundary-a", Fraction(2)), ("boundary-b", Fraction(2))),
        )
        self.assertIsNone(_validate_book(second_boundary.book))

    def test_snapshot_roundtrip_preserves_applied_boundary(self):
        book = committed_book()
        applied = apply_irreversibility_boundary(
            book, "tx-boundary", "boundary", Fraction(2)
        )
        cases = (
            ("P-D", AgendaState(transactions=applied.book), "P-D-R3-W09-1", AgendaState()),
            ("P-E", SyncState((), (), transactions=applied.book), "P-E-R3-W09-1", SyncState((), ())),
        )
        for candidate, state, version, active in cases:
            with self.subTest(candidate=candidate):
                captured = capture(
                    candidate, state, profile="SMS-NTSC",
                    model_version=version, input_cursor=1,
                )
                self.assertEqual(captured.code, SnapshotCode.OK)
                restored = restore(
                    active, captured.artifact,
                    expected_candidate=candidate, expected_profile="SMS-NTSC",
                    expected_version=version,
                )
                self.assertEqual(restored.code, SnapshotCode.OK)
                self.assertEqual(restored.restored_state, state)


    def test_reach_next_marker_cannot_skip_an_eligible_pending_boundary(self):
        """A later marker cannot advance progress beyond an unapplied boundary."""
        descriptor = replace(
            spec(later_marker=True),
            markers=(
                TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("later", MarkerKind.SAMPLE, Fraction(3)),
            ),
        )
        book = committed_book(descriptor)

        skipped = reach_next_marker(book, descriptor.identity, Fraction(3))
        self.assertEqual(skipped.code, TxCode.BLOCKED)
        self.assertIs(skipped.book, book)
        self.assertEqual(skipped.transaction.progress_common, Fraction(1))

        boundary = apply_irreversibility_boundary(
            book, descriptor.identity, "boundary", Fraction(2)
        )
        self.assertEqual(boundary.code, TxCode.OK)
        reached = reach_next_marker(
            boundary.book, descriptor.identity, Fraction(3)
        )
        self.assertEqual(reached.code, TxCode.OK)
        self.assertEqual(reached.transaction.ready_marker, "later")

    def test_marker_at_boundary_instant_remains_reachable_before_boundary_apply(self):
        """Equality at the boundary instant is valid; no insertion precedence is inferred."""
        descriptor = spec(later_marker=True)
        book = committed_book(descriptor)

        reached = reach_next_marker(book, descriptor.identity, Fraction(2))
        self.assertEqual(reached.code, TxCode.OK)
        self.assertEqual(reached.transaction.ready_marker, "later")
        sampled = sample_marker(
            reached.book, descriptor.identity, "later", "0x5A"
        )
        self.assertEqual(sampled.code, TxCode.OK)
        boundary = apply_irreversibility_boundary(
            sampled.book, descriptor.identity, "boundary", Fraction(2)
        )
        self.assertEqual(boundary.code, TxCode.OK)
        self.assertEqual(
            boundary.transaction.applied_irreversibility_boundaries,
            (("boundary", Fraction(2)),),
        )

    def test_snapshot_capture_and_restore_reject_progress_past_pending_boundary(self):
        """P-D/P-E must not persist or restore a skipped, still-pending boundary."""
        descriptor = replace(
            spec(later_marker=True),
            markers=(
                TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("later", MarkerKind.SAMPLE, Fraction(3)),
            ),
        )
        skipped = TransactionBook((
            Transaction(
                descriptor,
                state=TxState.IN_PROGRESS,
                progress_common=Fraction(3),
                committed=("effect",),
            ),
        ))
        cases = (
            ("P-D", AgendaState(transactions=skipped), "P-D-R3-W09-1", AgendaState()),
            ("P-E", SyncState((), (), transactions=skipped), "P-E-R3-W09-1", SyncState((), ())),
        )
        for candidate, state, version, active in cases:
            with self.subTest(candidate=candidate):
                captured = capture(
                    candidate, state, profile="SMS-NTSC",
                    model_version=version, input_cursor=0,
                )
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT)
                self.assertIsNone(captured.artifact)

                payload = _canonical_payload(
                    candidate, "SMS-NTSC", version, 0, state
                )
                artifact = SnapshotArtifact(
                    candidate, "SMS-NTSC", version, 0, payload,
                    hashlib.sha256(payload).hexdigest(),
                )
                restored = restore(
                    active, artifact, expected_candidate=candidate,
                    expected_profile="SMS-NTSC", expected_version=version,
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertIs(restored.active_state, active)
                self.assertIsNone(restored.restored_state)


    def test_snapshot_roundtrip_preserves_pending_boundary_at_exact_progress(self):
        """A pending boundary at progress equality remains restorable and applicable."""
        descriptor = replace(
            spec(later_marker=True),
            markers=(
                TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("later", MarkerKind.SAMPLE, Fraction(3)),
            ),
        )
        committed = committed_book(descriptor)
        tx = replace(committed.transactions[0], progress_common=Fraction(2))
        book = TransactionBook((tx,))
        cases = (
            ("P-D", AgendaState(transactions=book), "P-D-R3-W09-1", AgendaState()),
            ("P-E", SyncState((), (), transactions=book), "P-E-R3-W09-1", SyncState((), ())),
        )
        for candidate, state, version, active in cases:
            with self.subTest(candidate=candidate):
                captured = capture(
                    candidate, state, profile="SMS-NTSC",
                    model_version=version, input_cursor=4,
                )
                self.assertEqual(captured.code, SnapshotCode.OK)
                restored = restore(
                    active, captured.artifact, expected_candidate=candidate,
                    expected_profile="SMS-NTSC", expected_version=version,
                )
                self.assertEqual(restored.code, SnapshotCode.OK)
                self.assertEqual(
                    restored.restored_state.transactions.transactions[0].progress_common,
                    Fraction(2),
                )
                applied = apply_irreversibility_boundary(
                    restored.restored_state.transactions,
                    descriptor.identity, "boundary", Fraction(2),
                )
                self.assertEqual(applied.code, TxCode.OK)


    def test_cancel_at_unresolved_boundary_instant_is_blocked_until_resolution(self):
        """An exact-time tie does not silently order cancel before the boundary."""
        descriptor = replace(
            spec(later_marker=True),
            markers=(
                TxMarker("effect", MarkerKind.COMMIT, Fraction(1)),
                TxMarker("later", MarkerKind.SAMPLE, Fraction(3)),
            ),
        )
        committed = committed_book(descriptor)
        at_boundary = replace(
            committed.transactions[0], progress_common=Fraction(2)
        )
        book = TransactionBook((at_boundary,))

        blocked = cancel(book, descriptor.identity)
        self.assertEqual(blocked.code, TxCode.BLOCKED)
        self.assertIs(blocked.book, book)

        applied = apply_irreversibility_boundary(
            book, descriptor.identity, "boundary", Fraction(2)
        )
        self.assertEqual(applied.code, TxCode.OK)
        late = cancel(applied.book, descriptor.identity)
        self.assertEqual(late.code, TxCode.LATE_INPUT)
        self.assertIs(late.book, applied.book)


if __name__ == "__main__":
    unittest.main(verbosity=2)
