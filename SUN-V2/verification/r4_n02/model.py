"""Disposable R4-N02 model: compose global A(E) admission with a local effect boundary.

This module is verification-only. It does not assign physical SMS timings or
select a production architecture. All time coordinates are exact integers or
Fractions; missing evidence is represented explicitly as UNKNOWN.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction


_UNSET = object()


class Outcome(str, Enum):
    ACCEPTED = "Accepted"
    BLOCKED = "Blocked"
    LATE_INPUT = "LateInput"
    INVALID_INPUT = "InvalidInput"
    INDETERMINATE = "IndeterminateCausalOrder"
    INVARIANT_VIOLATION = "InvariantViolation"


class MarkerKind(str, Enum):
    SAMPLE = "SAMPLE"
    COMMIT = "COMMIT"


class BoundaryStatus(str, Enum):
    KNOWN_NONE = "KNOWN_NONE"
    DECLARED = "DECLARED"
    UNKNOWN = "UNKNOWN"


@dataclass(frozen=True)
class ClockDomain:
    domain_id: str
    local_to_common: Fraction
    common_offset: Fraction = Fraction(0)
    progress_local: Fraction = Fraction(0)

    def progress_common(self) -> Fraction:
        return Fraction(self.common_offset) + (
            Fraction(self.progress_local) * Fraction(self.local_to_common)
        )


@dataclass(frozen=True)
class AdmissionContext:
    profile: str
    owner: str
    expected_participants: frozenset[str]
    domains: tuple[ClockDomain, ...]
    watermark_common: Fraction | None = None


@dataclass(frozen=True)
class FrontierResult:
    code: Outcome
    frontier: Fraction | None = None
    detail: str = ""


@dataclass(frozen=True)
class EffectMarker:
    identity: str
    kind: MarkerKind
    at_common: Fraction
    boundary_status: BoundaryStatus = BoundaryStatus.UNKNOWN


@dataclass(frozen=True)
class IrreversibilityBoundary:
    identity: str
    effect_marker_identity: str
    at_common: Fraction


@dataclass(frozen=True)
class OperationState:
    identity: str
    owner: str
    profile: str
    profile_revision: str
    destination: str
    operation: str
    markers: tuple[EffectMarker, ...]
    boundaries: tuple[IrreversibilityBoundary, ...]
    progress_common: Fraction = Fraction(0)
    applied_markers: tuple[str, ...] = ()
    applied_boundaries: tuple[str, ...] = ()
    cancelled_at: Fraction | None = None


@dataclass(frozen=True)
class OperationResult:
    code: Outcome
    operation: OperationState
    frontier: Fraction | None = None
    detail: str = ""


def _exact(value: object) -> bool:
    """Accept only exact integer/rational coordinates; reject bool and float."""
    return type(value) is int or type(value) is Fraction


def compute_admission_frontier(
    context: AdmissionContext,
    *,
    book_watermark_common: object = _UNSET,
) -> FrontierResult:
    """Compute A(E)=max(W, every declared participant's exact common progress).

    The complete participant set is required. A partial maximum is never
    returned. An optional book watermark checks that the caller's ledger and
    reference state describe the same closed frontier.
    """
    if not isinstance(context, AdmissionContext):
        return FrontierResult(Outcome.INVALID_INPUT, detail="invalid admission context")
    if any(type(value) is not str or not value.strip()
           for value in (context.profile, context.owner)):
        return FrontierResult(Outcome.INVALID_INPUT, detail="invalid profile or owner")
    if type(context.expected_participants) is not frozenset or any(
        type(item) is not str or not item.strip()
        for item in context.expected_participants
    ):
        return FrontierResult(Outcome.INVALID_INPUT, detail="invalid declared participant set")
    if not context.expected_participants:
        return FrontierResult(Outcome.BLOCKED, detail="empty participant set; A(E) unavailable")
    if context.owner not in context.expected_participants:
        return FrontierResult(Outcome.BLOCKED, detail="owner omitted from declared participants")
    if type(context.domains) is not tuple or any(
        not isinstance(domain, ClockDomain) for domain in context.domains
    ):
        return FrontierResult(Outcome.INVALID_INPUT, detail="invalid clock-domain container")

    ids = [domain.domain_id for domain in context.domains]
    if any(type(item) is not str or not item.strip() for item in ids):
        return FrontierResult(Outcome.INVALID_INPUT, detail="invalid clock-domain identity")
    if len(ids) != len(set(ids)):
        return FrontierResult(Outcome.INVALID_INPUT, detail="duplicate clock-domain identity")

    missing = context.expected_participants - set(ids)
    if missing:
        return FrontierResult(
            Outcome.BLOCKED,
            detail=f"incomplete participant set; missing {sorted(missing)}",
        )

    watermark = context.watermark_common
    if watermark is not None and not _exact(watermark):
        return FrontierResult(Outcome.INVALID_INPUT, detail="non-exact watermark")
    if book_watermark_common is not _UNSET:
        if book_watermark_common is not None and not _exact(book_watermark_common):
            return FrontierResult(Outcome.INVALID_INPUT, detail="non-exact book watermark")
        if book_watermark_common != watermark:
            return FrontierResult(
                Outcome.INDETERMINATE,
                detail="book and reference watermarks disagree",
            )

    by_id = {domain.domain_id: domain for domain in context.domains}
    progresses: list[Fraction] = []
    for domain_id in sorted(context.expected_participants):
        domain = by_id[domain_id]
        if not all(_exact(value) for value in (
            domain.local_to_common, domain.common_offset, domain.progress_local
        )):
            return FrontierResult(
                Outcome.INVALID_INPUT,
                detail=f"non-exact clock conversion for {domain_id}",
            )
        if domain.local_to_common <= 0:
            return FrontierResult(
                Outcome.INDETERMINATE,
                detail=f"non-positive clock conversion for {domain_id}",
            )
        progresses.append(domain.progress_common())

    if watermark is not None:
        progresses.append(Fraction(watermark))
    return FrontierResult(
        Outcome.ACCEPTED,
        max(progresses, default=Fraction(0)),
        "complete global admission frontier",
    )


def _validate_descriptor(operation: object) -> str | None:
    """Validate immutable operation/profile/marker identity before admission."""
    if not isinstance(operation, OperationState):
        return "invalid operation descriptor"
    for value in (
        operation.identity, operation.owner, operation.profile,
        operation.profile_revision, operation.destination, operation.operation,
    ):
        if type(value) is not str or not value.strip():
            return "invalid operation/profile identity"
    if type(operation.markers) is not tuple or type(operation.boundaries) is not tuple:
        return "invalid marker/boundary container"

    marker_ids: set[str] = set()
    for marker in operation.markers:
        if not isinstance(marker, EffectMarker):
            return "invalid effect marker"
        if type(marker.identity) is not str or not marker.identity.strip():
            return "invalid marker identity"
        if marker.identity in marker_ids:
            return "duplicate marker identity"
        marker_ids.add(marker.identity)
        if marker.kind not in (MarkerKind.SAMPLE, MarkerKind.COMMIT):
            return "invalid marker kind"
        if not _exact(marker.at_common):
            return "non-exact marker time"
        if not isinstance(marker.boundary_status, BoundaryStatus):
            return "invalid boundary knowledge state"

    boundary_ids: set[str] = set()
    boundary_by_marker: dict[str, int] = {}
    marker_by_id = {marker.identity: marker for marker in operation.markers}
    for boundary in operation.boundaries:
        if not isinstance(boundary, IrreversibilityBoundary):
            return "invalid irreversibility boundary"
        if type(boundary.identity) is not str or not boundary.identity.strip():
            return "invalid boundary identity"
        if boundary.identity in boundary_ids:
            return "duplicate boundary identity"
        boundary_ids.add(boundary.identity)
        if boundary.effect_marker_identity not in marker_by_id:
            return "boundary references an unknown effect marker"
        if not _exact(boundary.at_common):
            return "non-exact boundary time"
        marker = marker_by_id[boundary.effect_marker_identity]
        if boundary.at_common < marker.at_common:
            return "irreversibility boundary precedes its effect marker"
        boundary_by_marker[boundary.effect_marker_identity] = (
            boundary_by_marker.get(boundary.effect_marker_identity, 0) + 1
        )
        if boundary_by_marker[boundary.effect_marker_identity] > 1:
            return "multiple boundaries for one effect marker are outside this model"

    for marker in operation.markers:
        count = boundary_by_marker.get(marker.identity, 0)
        if marker.boundary_status is BoundaryStatus.DECLARED and count != 1:
            return "DECLARED boundary status requires exactly one boundary"
        if marker.boundary_status is not BoundaryStatus.DECLARED and count != 0:
            return "boundary exists without DECLARED boundary status"
    return None


def _validate_state(operation: OperationState) -> str | None:
    """Reject impossible marker/boundary prefixes without mutating the state."""
    descriptor_error = _validate_descriptor(operation)
    if descriptor_error is not None:
        return descriptor_error
    if not _exact(operation.progress_common):
        return "non-exact operation progress"
    if type(operation.applied_markers) is not tuple or type(operation.applied_boundaries) is not tuple:
        return "invalid applied-marker ledger"
    if len(operation.applied_markers) != len(set(operation.applied_markers)):
        return "duplicate applied marker"
    if len(operation.applied_boundaries) != len(set(operation.applied_boundaries)):
        return "duplicate applied boundary"
    marker_by_id = {marker.identity: marker for marker in operation.markers}
    boundary_by_id = {boundary.identity: boundary for boundary in operation.boundaries}
    if not set(operation.applied_markers).issubset(marker_by_id):
        return "applied marker has no descriptor"
    if not set(operation.applied_boundaries).issubset(boundary_by_id):
        return "applied boundary has no descriptor"

    for marker in operation.markers:
        applied = marker.identity in operation.applied_markers
        if applied and marker.at_common > operation.progress_common:
            return "applied marker is ahead of operation progress"
        if not applied and marker.at_common < operation.progress_common:
            return "unapplied marker is behind operation progress"

    for boundary in operation.boundaries:
        applied = boundary.identity in operation.applied_boundaries
        marker = marker_by_id[boundary.effect_marker_identity]
        marker_applied = marker.identity in operation.applied_markers
        if applied and not marker_applied:
            return "irreversibility boundary applied before its effect"
        if applied and boundary.at_common > operation.progress_common:
            return "applied boundary is ahead of operation progress"
        if not applied and boundary.at_common < operation.progress_common:
            return "unapplied boundary is behind operation progress"
        if marker_applied and boundary.at_common == marker.at_common and not applied:
            return "coincident effect/boundary was not applied atomically"

    if operation.cancelled_at is not None:
        if not _exact(operation.cancelled_at):
            return "non-exact cancellation time"
        if operation.cancelled_at <= operation.progress_common:
            return "cancellation time is not beyond the operation progress"
        if operation.applied_boundaries:
            return "cancelled operation contains an applied irreversible boundary"
        if any(
            marker.identity in operation.applied_markers
            and marker.boundary_status is BoundaryStatus.UNKNOWN
            for marker in operation.markers
        ):
            return "cancelled operation contains an applied effect with UNKNOWN boundary"
        if any(
            marker.identity not in operation.applied_markers
            and marker.at_common <= operation.cancelled_at
            for marker in operation.markers
        ):
            return "cancelled operation has an unresolved marker at/before cancellation"
        if any(
            boundary.at_common <= operation.cancelled_at
            for boundary in operation.boundaries
        ):
            return "cancelled operation crosses a declared boundary"
    return None


def apply_marker(
    operation: OperationState, marker_identity: str, *, at_common: Fraction
) -> OperationResult:
    """Apply a SAMPLE/COMMIT; a coincident boundary is one atomic transition."""
    invalid = _validate_state(operation)
    if invalid is not None:
        return OperationResult(Outcome.INVARIANT_VIOLATION, operation, detail=invalid)
    if operation.cancelled_at is not None:
        return OperationResult(
            Outcome.INVARIANT_VIOLATION, operation, detail="cancelled suffix cannot execute",
        )
    marker = next((item for item in operation.markers
                   if item.identity == marker_identity), None)
    if marker is None:
        return OperationResult(Outcome.INVALID_INPUT, operation, detail="unknown marker")
    if marker.identity in operation.applied_markers:
        return OperationResult(Outcome.ACCEPTED, operation, detail="idempotent marker retry")
    if not _exact(at_common):
        return OperationResult(Outcome.INVALID_INPUT, operation, detail="non-exact marker time")
    if Fraction(at_common) != Fraction(marker.at_common):
        return OperationResult(Outcome.BLOCKED, operation, detail="marker must apply at its declared instant")
    if at_common < operation.progress_common:
        return OperationResult(Outcome.BLOCKED, operation, detail="marker is behind operation progress")

    pending = [
        item for item in operation.markers
        if item.identity not in operation.applied_markers
    ]
    if any(item.at_common < at_common for item in pending):
        return OperationResult(Outcome.BLOCKED, operation, detail="earlier marker remains unresolved")
    peers = [
        item for item in pending
        if item.identity != marker.identity and item.at_common == at_common
    ]
    if peers:
        return OperationResult(
            Outcome.BLOCKED, operation,
            detail="same-instant peer requires explicit causal/commutativity evidence",
        )

    applied_markers = operation.applied_markers + (marker.identity,)
    coincident = tuple(
        boundary.identity for boundary in operation.boundaries
        if boundary.effect_marker_identity == marker.identity
        and boundary.at_common == marker.at_common
    )
    updated = replace(
        operation,
        progress_common=Fraction(at_common),
        applied_markers=applied_markers,
        applied_boundaries=operation.applied_boundaries + coincident,
    )
    return OperationResult(
        Outcome.ACCEPTED, updated,
        detail="effect applied; coincident irreversibility boundary committed atomically"
        if coincident else "effect marker applied",
    )


def apply_boundary(
    operation: OperationState, boundary_identity: str, *, at_common: Fraction
) -> OperationResult:
    """Apply a later boundary only after its effect and all causal predecessors."""
    invalid = _validate_state(operation)
    if invalid is not None:
        return OperationResult(Outcome.INVARIANT_VIOLATION, operation, detail=invalid)
    boundary = next((item for item in operation.boundaries
                     if item.identity == boundary_identity), None)
    if boundary is None:
        return OperationResult(Outcome.INVALID_INPUT, operation, detail="unknown boundary")
    if operation.cancelled_at is not None:
        return OperationResult(
            Outcome.INVARIANT_VIOLATION, operation,
            detail="cancelled suffix cannot cross a later boundary",
        )
    if boundary.identity in operation.applied_boundaries:
        return OperationResult(Outcome.ACCEPTED, operation, detail="idempotent boundary retry")
    if not _exact(at_common):
        return OperationResult(Outcome.INVALID_INPUT, operation, detail="non-exact boundary time")
    if Fraction(at_common) != Fraction(boundary.at_common):
        return OperationResult(Outcome.BLOCKED, operation, detail="boundary must apply at its declared instant")
    if boundary.at_common == next(
        marker.at_common for marker in operation.markers
        if marker.identity == boundary.effect_marker_identity
    ):
        return OperationResult(
            Outcome.INVARIANT_VIOLATION, operation,
            detail="coincident boundary must be applied atomically with its effect",
        )
    if boundary.effect_marker_identity not in operation.applied_markers:
        return OperationResult(Outcome.BLOCKED, operation, detail="effect marker has not been applied")
    if boundary.at_common < operation.progress_common:
        return OperationResult(Outcome.BLOCKED, operation, detail="boundary is behind operation progress")
    pending = [
        marker for marker in operation.markers
        if marker.identity not in operation.applied_markers
        and marker.at_common <= boundary.at_common
    ]
    if pending:
        return OperationResult(
            Outcome.BLOCKED, operation,
            detail="pending marker at/before boundary; resolve causal frontier first",
        )
    updated = replace(
        operation,
        progress_common=Fraction(at_common),
        applied_boundaries=operation.applied_boundaries + (boundary.identity,),
    )
    return OperationResult(Outcome.ACCEPTED, updated, detail="later irreversibility boundary applied")


def cancel_operation(
    context: AdmissionContext,
    operation: OperationState,
    *,
    at_common: Fraction,
    book_watermark_common: object = _UNSET,
) -> OperationResult:
    """Admit globally first, then classify the local operation boundary.

    C<=A(E) is LateInput before local boundary/lifecycle inspection. If C>A(E),
    cancellation is accepted only before every declared boundary. C==B is
    Blocked while unresolved; C>B is LateInput even if dispatch has not yet
    applied B. Applied effects are preserved; no rollback is modeled.
    """
    descriptor_error = _validate_descriptor(operation)
    if descriptor_error is not None:
        return OperationResult(Outcome.INVALID_INPUT, operation, detail=descriptor_error)
    if not _exact(at_common):
        return OperationResult(Outcome.INVALID_INPUT, operation, detail="non-exact cancellation time")
    if (
        not isinstance(context, AdmissionContext)
        or operation.owner != context.owner
        or operation.profile != context.profile
    ):
        return OperationResult(Outcome.INVALID_INPUT, operation, detail="operation/admission owner or profile mismatch")

    frontier_result = compute_admission_frontier(
        context, book_watermark_common=book_watermark_common
    )
    if frontier_result.code is not Outcome.ACCEPTED:
        return OperationResult(
            frontier_result.code, operation,
            detail=f"global A(E) admission failed: {frontier_result.detail}",
        )
    assert frontier_result.frontier is not None
    frontier = frontier_result.frontier
    if Fraction(at_common) <= frontier:
        return OperationResult(
            Outcome.LATE_INPUT, operation, frontier,
            "C<=A(E) is retroactive; local boundary was not consulted",
        )

    state_error = _validate_state(operation)
    if state_error is not None:
        return OperationResult(Outcome.INVARIANT_VIOLATION, operation, frontier, state_error)
    if operation.cancelled_at is not None:
        if operation.cancelled_at == Fraction(at_common):
            return OperationResult(
                Outcome.ACCEPTED, operation, frontier, "idempotent cancellation retry",
            )
        return OperationResult(
            Outcome.INVALID_INPUT, operation, frontier,
            "cancellation retry changed its causal timestamp",
        )

    owner_domain = next(
        domain for domain in context.domains
        if domain.domain_id == operation.owner
    )
    if operation.progress_common > owner_domain.progress_common():
        return OperationResult(
            Outcome.INVARIANT_VIOLATION, operation, frontier,
            "local operation progress is ahead of its declared global participant",
        )

    applied = set(operation.applied_markers)
    if operation.applied_boundaries:
        return OperationResult(
            Outcome.LATE_INPUT, operation, frontier,
            "an irreversibility boundary has already been applied",
        )
    if any(
        marker.identity in applied
        and marker.boundary_status is BoundaryStatus.UNKNOWN
        for marker in operation.markers
    ):
        return OperationResult(
            Outcome.BLOCKED, operation, frontier,
            "an applied effect has UNKNOWN irreversibility; cancellation safety is not established",
        )

    for boundary in operation.boundaries:
        if at_common > boundary.at_common:
            return OperationResult(
                Outcome.LATE_INPUT, operation, frontier,
                "cancellation is after a declared irreversibility boundary",
            )
        if at_common == boundary.at_common:
            return OperationResult(
                Outcome.BLOCKED, operation, frontier,
                "cancellation coincides with an unresolved irreversibility boundary",
            )

    pending_due = [
        marker for marker in operation.markers
        if marker.identity not in applied and marker.at_common <= at_common
    ]
    if pending_due:
        return OperationResult(
            Outcome.BLOCKED, operation, frontier,
            "marker at/before cancellation instant remains unresolved",
        )

    updated = replace(operation, cancelled_at=Fraction(at_common))
    return OperationResult(
        Outcome.ACCEPTED, updated, frontier,
        "pending suffix cancelled; applied SAMPLE/COMMIT prefix preserved",
    )


def snapshot_operation(operation: OperationState) -> OperationState:
    """Return an immutable logical snapshot; no machine/device snapshot is implied."""
    return operation


def restore_operation(snapshot: object) -> OperationResult:
    """Restore only a valid candidate-local operation state, atomically."""
    if not isinstance(snapshot, OperationState):
        return OperationResult(
            Outcome.INVALID_INPUT, OperationState("", "", "", "", "", "", (), ()),
            detail="invalid operation snapshot type",
        )
    invalid = _validate_state(snapshot)
    if invalid is not None:
        return OperationResult(Outcome.INVARIANT_VIOLATION, snapshot, detail=invalid)
    return OperationResult(Outcome.ACCEPTED, snapshot, detail="candidate-local snapshot restored")
