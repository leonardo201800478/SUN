"""Deterministic R4-N02 composition tests; R2 is used only as a differential oracle."""
from __future__ import annotations

import itertools
import sys
import unittest
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "r2_reference"))

from chronos_reference import (  # noqa: E402
    ClockDomain as R2ClockDomain,
    make_state as r2_make_state,
)
from deadline_reference import (  # noqa: E402
    DeadlineBook as R2DeadlineBook,
    DeadlineCode as R2DeadlineCode,
    _cancellation_admission_frontier,
)

from model import (  # noqa: E402
    AdmissionContext,
    BoundaryStatus,
    ClockDomain,
    EffectMarker,
    IrreversibilityBoundary,
    MarkerKind,
    OperationState,
    Outcome,
    apply_boundary,
    apply_marker,
    cancel_operation,
    compute_admission_frontier,
    restore_operation,
    snapshot_operation,
)


def context(
    *,
    cpu: Fraction = Fraction(3),
    vdp: Fraction = Fraction(2),
    watermark: Fraction | None = None,
    expected: frozenset[str] = frozenset({"cpu", "vdp"}),
    domains: tuple[ClockDomain, ...] | None = None,
    profile: str = "SMS1-ABSTRACT-FIXTURE",
) -> AdmissionContext:
    if domains is None:
        domains = (
            ClockDomain("cpu", Fraction(1), Fraction(0), cpu),
            ClockDomain("vdp", Fraction(1), Fraction(0), vdp),
        )
    return AdmissionContext(profile, "cpu", expected, domains, watermark)


def operation(
    *,
    markers: tuple[EffectMarker, ...] = (),
    boundaries: tuple[IrreversibilityBoundary, ...] = (),
    progress: Fraction = Fraction(0),
    applied_markers: tuple[str, ...] = (),
    applied_boundaries: tuple[str, ...] = (),
    profile: str = "SMS1-ABSTRACT-FIXTURE",
    owner: str = "cpu",
) -> OperationState:
    return OperationState(
        identity="tx-1",
        owner=owner,
        profile=profile,
        profile_revision="fixture-r1",
        destination="fixture-device",
        operation="fixture-write",
        markers=markers,
        boundaries=boundaries,
        progress_common=progress,
        applied_markers=applied_markers,
        applied_boundaries=applied_boundaries,
    )


def r2_frontier(ctx: AdmissionContext, *, book_watermark: object = None):
    """Run the independent R2 A(E) function on an equivalent reference state."""
    r2_domains = tuple(
        R2ClockDomain(
            domain.domain_id,
            domain.local_to_common,
            domain.common_offset,
            domain.progress_local,
            Fraction(100),  # valid synthetic horizon required by the R2 state validator
        )
        for domain in ctx.domains
    )
    state = r2_make_state(
        profile=ctx.profile,
        domains=r2_domains,
        expected_participants=ctx.expected_participants,
        watermark_common=ctx.watermark_common,
    )
    book = R2DeadlineBook(watermark_common=book_watermark)
    return _cancellation_admission_frontier(book, state, owner=ctx.owner)


class AdmissionFrontierTests(unittest.TestCase):
    def assert_matches_r2(self, ctx: AdmissionContext, *, book_watermark=None):
        ours = compute_admission_frontier(
            ctx, book_watermark_common=book_watermark
        )
        theirs, error, _detail = r2_frontier(ctx, book_watermark=book_watermark)
        mapping = {
            R2DeadlineCode.BLOCKED: Outcome.BLOCKED,
            R2DeadlineCode.INDETERMINATE: Outcome.INDETERMINATE,
            R2DeadlineCode.INVALID_INPUT: Outcome.INVALID_INPUT,
        }
        if error is None:
            self.assertEqual(ours.code, Outcome.ACCEPTED)
            self.assertEqual(ours.frontier, theirs)
        else:
            self.assertEqual(ours.code, mapping[error])
            self.assertIsNone(ours.frontier)
        return ours

    def test_exact_rational_frontier_includes_all_participants_and_watermark(self):
        ctx = AdmissionContext(
            profile="SMS-NTSC-ABSTRACT",
            owner="cpu",
            expected_participants=frozenset({"cpu", "vdp"}),
            domains=(
                ClockDomain("cpu", Fraction(2), Fraction(1, 3), Fraction(1, 2)),
                ClockDomain("vdp", Fraction(3, 2), Fraction(0), Fraction(2, 3)),
            ),
            watermark_common=Fraction(5, 4),
        )
        result = self.assert_matches_r2(ctx, book_watermark=Fraction(5, 4))
        self.assertEqual(result.frontier, Fraction(4, 3))

    def test_frontier_is_invariant_under_participant_order_permutations(self):
        domains = (
            ClockDomain("cpu", Fraction(2), Fraction(1, 4), Fraction(3, 2)),
            ClockDomain("vdp", Fraction(3, 2), Fraction(0), Fraction(2)),
        )
        values = set()
        for order in itertools.permutations(domains):
            ctx = context(domains=order, watermark=Fraction(7, 4))
            result = self.assert_matches_r2(ctx, book_watermark=Fraction(7, 4))
            values.add(result.frontier)
        self.assertEqual(values, {Fraction(13, 4)})

    def test_missing_participant_blocks_without_returning_partial_maximum(self):
        ctx = context(
            cpu=Fraction(100),
            expected=frozenset({"cpu", "vdp"}),
            domains=(ClockDomain("cpu", Fraction(1), progress_local=Fraction(100)),),
        )
        result = self.assert_matches_r2(ctx, book_watermark=None)
        self.assertEqual(result.code, Outcome.BLOCKED)
        self.assertIsNone(result.frontier)

    def test_empty_or_owner_omitted_participant_set_blocks(self):
        empty = context(expected=frozenset(), domains=())
        omitted = context(
            expected=frozenset({"vdp"}),
            domains=(ClockDomain("vdp", Fraction(1)),),
        )
        self.assertEqual(self.assert_matches_r2(empty).code, Outcome.BLOCKED)
        self.assertEqual(self.assert_matches_r2(omitted).code, Outcome.BLOCKED)

    def test_non_positive_clock_conversion_is_indeterminate(self):
        ctx = context(
            domains=(
                ClockDomain("cpu", Fraction(1)),
                ClockDomain("vdp", Fraction(0)),
            )
        )
        result = self.assert_matches_r2(ctx, book_watermark=None)
        self.assertEqual(result.code, Outcome.INDETERMINATE)

    def test_non_exact_clock_coordinate_is_invalid_input(self):
        ctx = context(
            domains=(
                ClockDomain("cpu", Fraction(1)),
                ClockDomain("vdp", 1.5),  # deliberately invalid; no float time truth
            )
        )
        result = self.assert_matches_r2(ctx, book_watermark=None)
        self.assertEqual(result.code, Outcome.INVALID_INPUT)

    def test_disagreeing_book_and_reference_watermarks_are_indeterminate(self):
        ctx = context(watermark=Fraction(2))
        result = self.assert_matches_r2(ctx, book_watermark=Fraction(3))
        self.assertEqual(result.code, Outcome.INDETERMINATE)


class LocalBoundaryCompositionTests(unittest.TestCase):
    def test_preexisting_internal_invariant_precedes_retrograde_time(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(2),
                                  BoundaryStatus.KNOWN_NONE),),
            progress=Fraction(3),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(3))
        self.assertEqual(result.code, Outcome.INVARIANT_VIOLATION)
        self.assertEqual(result.operation, op)
        self.assertIn("unapplied marker is behind operation progress", result.detail)

    def test_global_frontier_rejects_before_local_boundary_is_consulted(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(2),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(5)),),
            progress=Fraction(2),
            applied_markers=("write",),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(3))
        self.assertEqual(result.code, Outcome.LATE_INPUT)
        self.assertEqual(result.operation, op)
        self.assertEqual(result.frontier, Fraction(3))
        self.assertIn("local boundary was not consulted", result.detail)

    def test_cancel_before_later_boundary_preserves_applied_commit_prefix(self):
        ctx = context(cpu=Fraction(5), vdp=Fraction(4))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(5),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(8)),),
            progress=Fraction(5),
            applied_markers=("write",),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(6))
        self.assertEqual(result.code, Outcome.ACCEPTED)
        self.assertEqual(result.operation.applied_markers, ("write",))
        self.assertEqual(result.operation.applied_boundaries, ())
        self.assertEqual(result.operation.cancelled_at, Fraction(6))

    def test_cancel_after_boundary_is_late_even_if_boundary_not_dispatched(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(4),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(5)),),
            progress=Fraction(3),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(6))
        self.assertEqual(result.code, Outcome.LATE_INPUT)
        self.assertEqual(result.operation, op)
        self.assertIn("after a declared irreversibility boundary", result.detail)

    def test_cancel_exactly_at_unresolved_boundary_is_blocked(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(4),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(5)),),
            progress=Fraction(3),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(5))
        self.assertEqual(result.code, Outcome.BLOCKED)
        self.assertEqual(result.operation, op)

    def test_unknown_applied_effect_blocks_instead_of_becoming_reversible(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("read", MarkerKind.SAMPLE, Fraction(2),
                                  BoundaryStatus.UNKNOWN),),
            progress=Fraction(2),
            applied_markers=("read",),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(4))
        self.assertEqual(result.code, Outcome.BLOCKED)
        self.assertEqual(result.operation, op)
        self.assertIn("UNKNOWN irreversibility", result.detail)

    def test_known_no_boundary_allows_cancel_after_global_admission(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(2),
                                  BoundaryStatus.KNOWN_NONE),),
            progress=Fraction(2),
            applied_markers=("write",),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(4))
        self.assertEqual(result.code, Outcome.ACCEPTED)
        self.assertEqual(result.operation.applied_markers, ("write",))

    def test_pending_marker_at_or_before_cancel_time_blocks(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("read", MarkerKind.SAMPLE, Fraction(4),
                                  BoundaryStatus.KNOWN_NONE),),
            progress=Fraction(3),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(5))
        self.assertEqual(result.code, Outcome.BLOCKED)
        self.assertEqual(result.operation, op)

    def test_pending_marker_after_cancel_time_is_cancelled_as_suffix(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("read", MarkerKind.SAMPLE, Fraction(6),
                                  BoundaryStatus.UNKNOWN),),
            progress=Fraction(3),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(5))
        self.assertEqual(result.code, Outcome.ACCEPTED)
        self.assertEqual(result.operation.cancelled_at, Fraction(5))
        self.assertEqual(result.operation.applied_markers, ())

    def test_coincident_sample_or_commit_and_boundary_is_one_transition(self):
        for kind in (MarkerKind.SAMPLE, MarkerKind.COMMIT):
            with self.subTest(kind=kind):
                op = operation(
                    markers=(EffectMarker("effect", kind, Fraction(5),
                                          BoundaryStatus.DECLARED),),
                    boundaries=(IrreversibilityBoundary("b1", "effect", Fraction(5)),),
                    progress=Fraction(3),
                )
                result = apply_marker(op, "effect", at_common=Fraction(5))
                self.assertEqual(result.code, Outcome.ACCEPTED)
                self.assertEqual(result.operation.applied_markers, ("effect",))
                self.assertEqual(result.operation.applied_boundaries, ("b1",))
                self.assertEqual(result.operation.progress_common, Fraction(5))

    def test_later_boundary_is_separate_and_applied_after_effect(self):
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(5),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(8)),),
            progress=Fraction(3),
        )
        committed = apply_marker(op, "write", at_common=Fraction(5))
        self.assertEqual(committed.code, Outcome.ACCEPTED)
        self.assertEqual(committed.operation.applied_markers, ("write",))
        self.assertEqual(committed.operation.applied_boundaries, ())
        boundary = apply_boundary(
            committed.operation, "b1", at_common=Fraction(8)
        )
        self.assertEqual(boundary.code, Outcome.ACCEPTED)
        self.assertEqual(boundary.operation.applied_boundaries, ("b1",))

    def test_coincident_boundary_cannot_be_restored_as_intermediate_state(self):
        impossible = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(5),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(5)),),
            progress=Fraction(5),
            applied_markers=("write",),
            applied_boundaries=(),
        )
        restored = restore_operation(snapshot_operation(impossible))
        self.assertEqual(restored.code, Outcome.INVARIANT_VIOLATION)
        self.assertEqual(restored.operation, impossible)

    def test_snapshot_restore_preserves_pending_and_applied_boundaries(self):
        before = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(5),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(8)),),
            progress=Fraction(3),
        )
        self.assertEqual(restore_operation(snapshot_operation(before)).operation, before)
        committed = apply_marker(before, "write", at_common=Fraction(5)).operation
        self.assertEqual(restore_operation(snapshot_operation(committed)).operation, committed)
        after = apply_boundary(committed, "b1", at_common=Fraction(8)).operation
        self.assertEqual(restore_operation(snapshot_operation(after)).operation, after)

    def test_cancelled_suffix_cannot_apply_a_later_boundary(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(2),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(8)),),
            progress=Fraction(2),
            applied_markers=("write",),
        )
        cancelled = cancel_operation(ctx, op, at_common=Fraction(4))
        self.assertEqual(cancelled.code, Outcome.ACCEPTED)
        after = apply_boundary(
            cancelled.operation, "b1", at_common=Fraction(8)
        )
        self.assertEqual(after.code, Outcome.INVARIANT_VIOLATION)
        self.assertEqual(after.operation, cancelled.operation)

    def test_invalid_global_conversion_blocks_before_local_boundary(self):
        ctx = context(
            domains=(
                ClockDomain("cpu", Fraction(1), progress_local=Fraction(3)),
                ClockDomain("vdp", Fraction(0)),
            )
        )
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(2),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(2)),),
            progress=Fraction(2),
            applied_markers=("write",),
            applied_boundaries=("b1",),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(100))
        self.assertEqual(result.code, Outcome.INDETERMINATE)
        self.assertEqual(result.operation, op)

    def test_same_instant_unordered_peer_does_not_gain_insertion_precedence(self):
        op = operation(
            markers=(
                EffectMarker("left", MarkerKind.COMMIT, Fraction(5),
                             BoundaryStatus.KNOWN_NONE),
                EffectMarker("right", MarkerKind.SAMPLE, Fraction(5),
                             BoundaryStatus.KNOWN_NONE),
            ),
            progress=Fraction(3),
        )
        result = apply_marker(op, "left", at_common=Fraction(5))
        self.assertEqual(result.code, Outcome.BLOCKED)
        self.assertEqual(result.operation, op)

    def test_local_operation_cannot_advance_ahead_of_its_global_participant(self):
        ctx = context(cpu=Fraction(3), vdp=Fraction(2))
        op = operation(progress=Fraction(4))
        result = cancel_operation(ctx, op, at_common=Fraction(5))
        self.assertEqual(result.code, Outcome.INVARIANT_VIOLATION)
        self.assertEqual(result.operation, op)

    def test_same_marker_retry_is_idempotent_but_distinct_same_time_peer_blocks(self):
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(5),
                                  BoundaryStatus.KNOWN_NONE),),
            progress=Fraction(3),
        )
        first = apply_marker(op, "write", at_common=Fraction(5))
        self.assertEqual(first.code, Outcome.ACCEPTED)
        retry = apply_marker(first.operation, "write", at_common=Fraction(5))
        self.assertEqual(retry.code, Outcome.ACCEPTED)
        self.assertEqual(retry.operation, first.operation)

    def test_incomplete_global_frontier_precedes_local_applied_boundary(self):
        ctx = context(
            expected=frozenset({"cpu", "vdp"}),
            domains=(ClockDomain("cpu", Fraction(1), progress_local=Fraction(3)),),
        )
        op = operation(
            markers=(EffectMarker("write", MarkerKind.COMMIT, Fraction(2),
                                  BoundaryStatus.DECLARED),),
            boundaries=(IrreversibilityBoundary("b1", "write", Fraction(2)),),
            progress=Fraction(2),
            applied_markers=("write",),
            applied_boundaries=("b1",),
        )
        result = cancel_operation(ctx, op, at_common=Fraction(100))
        self.assertEqual(result.code, Outcome.BLOCKED)
        self.assertEqual(result.operation, op)

    def test_profile_mismatch_is_rejected_before_frontier(self):
        ctx = context(
            profile="profile-a",
            expected=frozenset({"cpu", "vdp"}),
            domains=(ClockDomain("cpu", Fraction(1)),),
        )
        op = operation(profile="profile-b")
        result = cancel_operation(ctx, op, at_common=Fraction(10))
        self.assertEqual(result.code, Outcome.INVALID_INPUT)
        self.assertEqual(result.operation, op)


if __name__ == "__main__":
    unittest.main()
