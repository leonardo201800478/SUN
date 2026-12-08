"""Independent, exact, serial deadline oracle for CHRONOS R2-B.

Verification-only model. It deliberately uses immutable tuples and linear scans;
it does not select a production agenda, phase model, or scheduler architecture.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction
from typing import Iterable

from chronos_reference import (
    ClockDomain, Obligation, ReferenceState, _validate_phase_registry,
)


class DeadlineStatus(str, Enum):
    SCHEDULED = "Scheduled"
    CANCEL_PENDING = "CancelPending"
    CANCELLED = "Cancelled"
    CLAIMED = "Claimed"
    DISPATCHED = "Dispatched"
    COMPLETED = "Completed"
    FAILED = "Failed"


class DeadlineCode(str, Enum):
    ACCEPTED = "Accepted"
    BLOCKED = "Blocked"
    INVALID_INPUT = "InvalidInput"
    LATE_INPUT = "LateInput"
    INDETERMINATE = "IndeterminateCausalOrder"
    RESOURCE_EXHAUSTED = "ResourceExhausted"
    INVARIANT_VIOLATION = "InvariantViolation"
    STALE_IGNORED = "StaleIgnored"


@dataclass(frozen=True)
class Deadline:
    owner: str
    identity: str
    generation: int
    at_common: Fraction
    effect_id: str
    commutative: bool = False
    phase_order: int | None = None
    phase_evidence: str | None = None
    microstep: int = 0
    status: DeadlineStatus = DeadlineStatus.SCHEDULED
    phase_relation_id: str | None = None
    phase_profile: str | None = None
    phase_profile_revision: str | None = None


@dataclass(frozen=True)
class Cancellation:
    owner: str
    identity: str
    generation: int
    at_common: Fraction
    microstep_level: int | None = None
    phase_order: int | None = None
    phase_evidence: str | None = None
    phase_relation_id: str | None = None
    phase_profile: str | None = None
    phase_profile_revision: str | None = None


@dataclass(frozen=True)
class DeadlineBook:
    deadlines: tuple[Deadline, ...] = ()
    pending_cancellations: tuple[Cancellation, ...] = ()
    watermark_common: Fraction | None = None
    max_microsteps: int = 32


@dataclass(frozen=True)
class DeadlineEvaluation:
    book: DeadlineBook
    code: DeadlineCode
    detail: str = ""
    claimed: tuple[tuple[str, int], ...] = ()


def _exact(value: object) -> bool:
    return isinstance(value, (int, Fraction)) and not isinstance(value, bool)


def _replace_deadline(book: DeadlineBook, updated: Deadline) -> DeadlineBook:
    return replace(
        book,
        deadlines=tuple(
            updated if (item.identity, item.generation) ==
            (updated.identity, updated.generation) else item
            for item in book.deadlines
        ),
    )


def _find(book: DeadlineBook, identity: str, generation: int) -> Deadline | None:
    return next(
        (item for item in book.deadlines
         if item.identity == identity and item.generation == generation),
        None,
    )


def _phase_binding_error(
    state: ReferenceState,
    *,
    relation_id: str | None,
    phase_order: int | None,
    evidence_id: str | None,
    phase_profile: str | None,
    phase_profile_revision: str | None,
    scope: str,
) -> tuple[DeadlineCode, str] | None:
    """Validate a phase observation against the profile-owned evidence registry."""
    if (
        relation_id is None and phase_order is None and evidence_id is None
        and phase_profile is None and phase_profile_revision is None
    ):
        return None
    if relation_id is None:
        return DeadlineCode.INDETERMINATE, (
            "phase order/evidence has no profile-owned relation binding"
        )
    if (
        not isinstance(relation_id, str) or not relation_id.strip()
        or not isinstance(phase_order, int) or isinstance(phase_order, bool)
        or not isinstance(evidence_id, str) or not evidence_id.strip()
        or not isinstance(phase_profile, str) or not phase_profile.strip()
        or not isinstance(phase_profile_revision, str) or not phase_profile_revision.strip()
    ):
        return DeadlineCode.INVALID_INPUT, (
            "phase relation, order, evidence, profile and revision must be supplied together"
        )
    relation = next(
        (item for item in state.phase_relations if item.relation_id == relation_id),
        None,
    )
    if relation is None:
        return DeadlineCode.INDETERMINATE, "phase relation is not registered by the profile"
    if (
        phase_profile != state.profile
        or phase_profile_revision != state.profile_revision
        or relation.profile != state.profile
        or relation.profile_revision != state.profile_revision
        or scope not in relation.scopes
        or phase_order not in relation.phases
    ):
        return DeadlineCode.INDETERMINATE, (
            "phase relation profile revision, scope or phase is incompatible"
        )
    binding = next(
        (item for item in state.phase_evidence_bindings
         if item.evidence_id == evidence_id),
        None,
    )
    if binding is None:
        return DeadlineCode.INDETERMINATE, "phase evidence is not registered"
    if (
        binding.relation_id != relation_id
        or binding.profile != state.profile
        or binding.profile_revision != state.profile_revision
        or scope not in binding.scopes
    ):
        return DeadlineCode.INDETERMINATE, (
            "phase evidence binding is incompatible with the profile relation"
        )
    return None


def _compare_phase(
    state: ReferenceState,
    *,
    left_relation_id: str | None,
    left_order: int | None,
    left_evidence: str | None,
    left_profile: str | None,
    left_profile_revision: str | None,
    right_relation_id: str | None,
    right_order: int | None,
    right_evidence: str | None,
    right_profile: str | None,
    right_profile_revision: str | None,
    scope: str,
) -> tuple[bool | None, DeadlineCode | None, str]:
    """Compare observations only through one registered profile-owned relation."""
    left_error = _phase_binding_error(
        state, relation_id=left_relation_id, phase_order=left_order,
        evidence_id=left_evidence, phase_profile=left_profile,
        phase_profile_revision=left_profile_revision, scope=scope,
    )
    if left_error is not None:
        return None, left_error[0], left_error[1]
    right_error = _phase_binding_error(
        state, relation_id=right_relation_id, phase_order=right_order,
        evidence_id=right_evidence, phase_profile=right_profile,
        phase_profile_revision=right_profile_revision, scope=scope,
    )
    if right_error is not None:
        return None, right_error[0], right_error[1]
    if (
        left_relation_id is None or right_relation_id is None
        or left_order is None or right_order is None
    ):
        return None, DeadlineCode.INDETERMINATE, (
            "profile-owned phase relation is absent for a required non-commutative pair"
        )
    if left_relation_id != right_relation_id:
        return None, DeadlineCode.INDETERMINATE, (
            "phase observations use incompatible profile relations"
        )
    relation = next(
        item for item in state.phase_relations
        if item.relation_id == left_relation_id
    )
    if (left_order, right_order) in relation.precedes:
        return True, None, "profile-owned strict phase order"
    if (right_order, left_order) in relation.precedes:
        return False, None, "profile-owned strict phase order"
    return None, DeadlineCode.INDETERMINATE, (
        "profile relation does not order this phase pair"
    )


def _cancellation_precedes_deadline(
    request: Cancellation,
    deadline: Deadline,
    state: ReferenceState | None,
) -> tuple[bool | None, DeadlineCode | None, str]:
    """Return profile-owned C=D order; numeric microsteps alone are not proof."""
    if not isinstance(state, ReferenceState):
        return None, DeadlineCode.INDETERMINATE, (
            "profile-owned relation is required for C=D arbitration"
        )
    return _compare_phase(
        state,
        left_relation_id=request.phase_relation_id,
        left_order=request.phase_order,
        left_evidence=request.phase_evidence,
        left_profile=request.phase_profile,
        left_profile_revision=request.phase_profile_revision,
        right_relation_id=deadline.phase_relation_id,
        right_order=deadline.phase_order,
        right_evidence=deadline.phase_evidence,
        right_profile=deadline.phase_profile,
        right_profile_revision=deadline.phase_profile_revision,
        scope="deadline_cancel_claim",
    )


def _validate_reference_state(state: object) -> str | None:
    """Validate all structural fields before participant or temporal evaluation."""
    if not isinstance(state, ReferenceState):
        return "reference state has an invalid type"
    if not isinstance(state.profile, str) or not state.profile.strip():
        return "reference profile must be non-empty"
    if not isinstance(state.contract_revision, str) or not state.contract_revision.strip():
        return "contract revision must be non-empty"
    phase_error = _validate_phase_registry(state)
    if phase_error is not None:
        return phase_error
    if not isinstance(state.domains, tuple) or not isinstance(state.expected_participants, frozenset):
        return "participant containers have invalid types"
    if any(not isinstance(item, ClockDomain) for item in state.domains):
        return "domain collection contains an invalid object"
    if any(not isinstance(item, str) or not item.strip()
           for item in state.expected_participants):
        return "expected participant identity is invalid"
    if not isinstance(state.input_participants, tuple):
        return "input participant declarations must be a tuple"
    input_classes: list[str] = []
    for declaration in state.input_participants:
        if (
            not isinstance(declaration, tuple) or len(declaration) != 2
            or not isinstance(declaration[0], str) or not declaration[0].strip()
            or not isinstance(declaration[1], frozenset)
            or any(not isinstance(item, str) or not item.strip()
                   for item in declaration[1])
        ):
            return "input participant declaration is invalid"
        input_classes.append(declaration[0])
        if not declaration[1].issubset(state.expected_participants):
            return "input participant set contains an undeclared machine participant"
    if len(input_classes) != len(set(input_classes)):
        return "duplicate input participant class"
    if state.watermark_common is not None and not _exact(state.watermark_common):
        return "watermark is not exact"
    if any(not isinstance(item.domain_id, str) or not item.domain_id.strip()
           for item in state.domains):
        return "participant identity is invalid"
    if len({item.domain_id for item in state.domains}) != len(state.domains):
        return "duplicate temporal participant"
    if {item.domain_id for item in state.domains} - set(state.expected_participants):
        return "unexpected temporal participant"
    for domain in state.domains:
        if not all(_exact(value) for value in (
            domain.local_to_common, domain.common_offset, domain.progress_local
        )):
            return "participant clock values are not exact"
        if domain.local_to_common <= 0:
            return "participant clock conversion is not comparable"
        if not _exact(domain.horizon_local):
            return "participant safe horizon is not exact"
        if domain.horizon_local < domain.progress_local:
            return "participant safe horizon regressed behind progress"
    if not isinstance(state.obligations, tuple) or any(
        not isinstance(item, Obligation) for item in state.obligations
    ):
        return "obligation collection contains an invalid object"
    obligation_ids = []
    for item in state.obligations:
        if (not isinstance(item.obligation_id, str) or not item.obligation_id.strip()
            or not isinstance(item.owner, str) or not item.owner.strip()
            or not _exact(item.at_common)
            or not isinstance(item.resolved, bool)
            or not isinstance(item.commutative, bool)):
            return "obligation descriptor is invalid"
        obligation_ids.append(item.obligation_id)
    if len(obligation_ids) != len(set(obligation_ids)):
        return "duplicate obligation identity"
    if state.domains:
        safe_horizon = min(domain.horizon_common() for domain in state.domains)
        known_frontier = max(
            [domain.progress_common() for domain in state.domains]
            + ([state.watermark_common] if state.watermark_common is not None else [])
        )
        if safe_horizon < known_frontier:
            return "safe horizon is behind the confirmed machine frontier"
    else:
        known_frontier = (
            state.watermark_common
            if state.watermark_common is not None else Fraction(0)
        )
    # Keep deadline admission consistent with advance(): W is a closed cut,
    # and a known participant frontier cannot lie beyond an unresolved obligation.
    if state.watermark_common is not None and any(
        not item.resolved and item.at_common <= state.watermark_common
        for item in state.obligations
    ):
        return "unresolved obligation is at or behind the confirmed watermark"
    if any(
        not item.resolved and item.at_common < known_frontier
        for item in state.obligations
    ):
        return "unresolved obligation lies behind the confirmed machine frontier"
    return None


def _reference_state_error_code(detail: str) -> DeadlineCode:
    """Map validated reference-state failures to the R1 result taxonomy."""
    if "not exact" in detail:
        return DeadlineCode.INVALID_INPUT
    if "clock conversion" in detail:
        return DeadlineCode.INDETERMINATE
    if "safe horizon" in detail or "unresolved obligation" in detail:
        return DeadlineCode.INVARIANT_VIOLATION
    return DeadlineCode.INVALID_INPUT


def _validate_book(book: object) -> str | None:
    """Reject malformed deadline-book containers and entries before dereferencing."""
    if not isinstance(book, DeadlineBook):
        return "deadline book has an invalid type"
    if not isinstance(book.deadlines, tuple) or not isinstance(book.pending_cancellations, tuple):
        return "deadline book collections must be tuples"
    if (book.watermark_common is not None and not _exact(book.watermark_common)):
        return "deadline book watermark is not exact"
    if (not isinstance(book.max_microsteps, int) or isinstance(book.max_microsteps, bool)
        or book.max_microsteps <= 0):
        return "maximum microsteps must be a positive integer"
    keys = []
    effect_ids = []
    for item in book.deadlines:
        if not isinstance(item, Deadline):
            return "deadline collection contains an invalid object"
        if (not isinstance(item.owner, str) or not item.owner.strip()
            or not isinstance(item.identity, str) or not item.identity.strip()
            or not isinstance(item.effect_id, str) or not item.effect_id.strip()
            or not isinstance(item.generation, int) or isinstance(item.generation, bool)
            or item.generation < 0 or not _exact(item.at_common)
            or not isinstance(item.commutative, bool)
            or (item.phase_order is not None and (
                not isinstance(item.phase_order, int) or isinstance(item.phase_order, bool)
            ))
            or (item.phase_evidence is not None and (
                not isinstance(item.phase_evidence, str) or not item.phase_evidence.strip()
            ))
            or ((item.phase_order is None) != (item.phase_evidence is None))
            or (item.phase_relation_id is not None and (
                not isinstance(item.phase_relation_id, str)
                or not item.phase_relation_id.strip()
            ))
            or (item.phase_profile is not None and (
                not isinstance(item.phase_profile, str) or not item.phase_profile.strip()
            ))
            or (item.phase_profile_revision is not None and (
                not isinstance(item.phase_profile_revision, str)
                or not item.phase_profile_revision.strip()
            ))
            or ((item.phase_relation_id is None) != (item.phase_profile is None))
            or ((item.phase_relation_id is None) != (item.phase_profile_revision is None))
            or (item.phase_relation_id is not None and (
                item.phase_order is None or item.phase_evidence is None
            ))
            or not isinstance(item.microstep, int) or isinstance(item.microstep, bool)
            or item.microstep < 0 or not isinstance(item.status, DeadlineStatus)):
            return "deadline entry is structurally invalid"
        if item.microstep > book.max_microsteps:
            return "deadline microstep exceeds maximum book limit"
        keys.append((item.identity, item.generation))
        effect_ids.append(item.effect_id)
    if len(keys) != len(set(keys)):
        return "deadline identity/generation pair is duplicated"
    if len(effect_ids) != len(set(effect_ids)):
        return "deadline effect identity is duplicated"
    latest_generation: dict[str, int] = {}
    for item in book.deadlines:
        latest_generation[item.identity] = max(
            latest_generation.get(item.identity, item.generation),
            item.generation,
        )
    active_states = {
        DeadlineStatus.SCHEDULED,
        DeadlineStatus.CANCEL_PENDING,
        DeadlineStatus.CLAIMED,
        DeadlineStatus.DISPATCHED,
    }
    if any(
        item.generation < latest_generation[item.identity]
        and item.status in active_states
        for item in book.deadlines
    ):
        return "older deadline generation remains active after a newer generation"
    pending_keys = []
    for item in book.pending_cancellations:
        if not isinstance(item, Cancellation):
            return "pending cancellation collection contains an invalid object"
        if (not isinstance(item.owner, str) or not item.owner.strip()
            or not isinstance(item.identity, str) or not item.identity.strip()
            or not isinstance(item.generation, int) or isinstance(item.generation, bool)
            or item.generation < 0 or not _exact(item.at_common)
            or (item.microstep_level is not None and (
                not isinstance(item.microstep_level, int)
                or isinstance(item.microstep_level, bool)
                or item.microstep_level < 0
                or item.microstep_level > book.max_microsteps
            ))
            or (item.phase_order is not None and (
                not isinstance(item.phase_order, int) or isinstance(item.phase_order, bool)
            ))
            or (item.phase_evidence is not None and (
                not isinstance(item.phase_evidence, str) or not item.phase_evidence.strip()
            ))
            or ((item.phase_order is None) != (item.phase_evidence is None))
            or (item.phase_relation_id is not None and (
                not isinstance(item.phase_relation_id, str)
                or not item.phase_relation_id.strip()
            ))
            or (item.phase_profile is not None and (
                not isinstance(item.phase_profile, str) or not item.phase_profile.strip()
            ))
            or (item.phase_profile_revision is not None and (
                not isinstance(item.phase_profile_revision, str)
                or not item.phase_profile_revision.strip()
            ))
            or ((item.phase_relation_id is None) != (item.phase_profile is None))
            or ((item.phase_relation_id is None) != (item.phase_profile_revision is None))
            or (item.phase_relation_id is not None and (
                item.phase_order is None or item.phase_evidence is None
            ))):
            return "pending cancellation entry is structurally invalid"
        key = (item.identity, item.generation)
        if key in pending_keys:
            return "pending cancellation identity/generation is duplicated"
        pending_keys.append(key)
        deadline = next(
            (entry for entry in book.deadlines
             if (entry.identity, entry.generation) == key),
            None,
        )
        if deadline is None:
            return "pending cancellation has no matching deadline generation"
        if deadline.owner != item.owner:
            return "pending cancellation owner does not match deadline owner"
        if deadline.status is not DeadlineStatus.CANCEL_PENDING:
            return "pending cancellation does not match a cancel-pending deadline"
    for item in book.deadlines:
        if (item.status is DeadlineStatus.CANCEL_PENDING
            and (item.identity, item.generation) not in pending_keys):
            return "cancel-pending deadline has no matching cancellation request"
    return None


def _validate_book_state(
    book: object,
    state: ReferenceState | None = None,
) -> tuple[DeadlineCode, str] | None:
    """Validate book structure and pending cancellation order against its profile."""
    structural_error = _validate_book(book)
    if structural_error is not None:
        return DeadlineCode.INVALID_INPUT, structural_error
    assert isinstance(book, DeadlineBook)
    if state is not None:
        state_error = _validate_reference_state(state)
        if state_error is not None:
            return _reference_state_error_code(state_error), state_error
        for deadline in book.deadlines:
            phase_error = _phase_binding_error(
                state,
                relation_id=deadline.phase_relation_id,
                phase_order=deadline.phase_order,
                evidence_id=deadline.phase_evidence,
                phase_profile=deadline.phase_profile,
                phase_profile_revision=deadline.phase_profile_revision,
                scope="deadline_watermark_group",
            )
            if phase_error is not None:
                return phase_error
        for request in book.pending_cancellations:
            phase_error = _phase_binding_error(
                state,
                relation_id=request.phase_relation_id,
                phase_order=request.phase_order,
                evidence_id=request.phase_evidence,
                phase_profile=request.phase_profile,
                phase_profile_revision=request.phase_profile_revision,
                scope="deadline_cancel_claim",
            )
            if phase_error is not None:
                return phase_error
    if book.watermark_common is not None and any(
        item.status is DeadlineStatus.SCHEDULED
        and item.at_common <= book.watermark_common
        for item in book.deadlines
    ):
        return (
            DeadlineCode.INVALID_INPUT,
            "scheduled deadline is at or behind the already closed watermark",
        )
    claimed_states = (
        DeadlineStatus.CLAIMED,
        DeadlineStatus.DISPATCHED,
        DeadlineStatus.COMPLETED,
        DeadlineStatus.FAILED,
    )
    if any(
        item.status in claimed_states
        and (
            book.watermark_common is None
            or item.at_common > book.watermark_common
        )
        for item in book.deadlines
    ):
        return (
            DeadlineCode.INVARIANT_VIOLATION,
            "claimed or processed deadline is beyond the closed watermark",
        )
    for request in book.pending_cancellations:
        deadline = _find(book, request.identity, request.generation)
        assert deadline is not None
        if request.at_common < deadline.at_common:
            if (
                book.watermark_common is not None
                and book.watermark_common >= deadline.at_common
            ):
                return (
                    DeadlineCode.INVARIANT_VIOLATION,
                    "pending C<D cancellation survived closure of W through D",
                )
            continue
        if request.at_common == deadline.at_common:
            if (
                book.watermark_common is not None
                and book.watermark_common >= deadline.at_common
            ):
                return (
                    DeadlineCode.LATE_INPUT,
                    "pending cancellation at D cannot suppress after W closed D",
                )
            precedes, phase_code, phase_detail = _cancellation_precedes_deadline(
                request, deadline, state
            )
            if phase_code is not None:
                return phase_code, phase_detail
            if precedes is True:
                continue
            if precedes is False:
                return (
                    DeadlineCode.LATE_INPUT,
                    "pending cancellation follows the profile-owned deadline claim",
                )
            return (
                DeadlineCode.INDETERMINATE,
                "pending cancellation at D has no proven profile-owned causal order",
            )
        return (
            DeadlineCode.LATE_INPUT,
            "pending cancellation after D cannot suppress the deadline",
        )
    return None


def publish_deadline(
    book: DeadlineBook,
    state: ReferenceState,
    *,
    owner: str,
    identity: str,
    generation: int,
    at_common: Fraction,
    effect_id: str,
    microstep: bool = False,
    commutative: bool = False,
    phase_order: int | None = None,
    phase_evidence: str | None = None,
    phase_relation_id: str | None = None,
    microstep_level: int | None = None,
) -> DeadlineEvaluation:
    """Admit a deadline after structural, participant, and temporal validation."""
    if (
        not isinstance(owner, str) or not owner.strip()
        or not isinstance(identity, str) or not identity.strip()
        or not isinstance(effect_id, str) or not effect_id.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
        or not _exact(at_common)
        or not isinstance(microstep, bool)
        or not isinstance(commutative, bool)
        or (phase_order is not None and (
            not isinstance(phase_order, int) or isinstance(phase_order, bool)
        ))
        or (phase_evidence is not None and (
            not isinstance(phase_evidence, str) or not phase_evidence.strip()
        ))
        or ((phase_order is None) != (phase_evidence is None))
        or (phase_relation_id is not None and (
            not isinstance(phase_relation_id, str) or not phase_relation_id.strip()
        ))
        or (phase_relation_id is not None and (
            phase_order is None or phase_evidence is None
        ))
        or (microstep_level is not None and (
            not isinstance(microstep_level, int) or isinstance(microstep_level, bool)
            or microstep_level <= 0
        ))
        or (microstep_level is not None and not microstep)
    ):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "invalid deadline descriptor")
    book_error = _validate_book(book)
    if book_error is not None:
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT, book_error)
    if any(item.effect_id == effect_id for item in book.deadlines):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT, "deadline effect identity is already used"
        )
    # R1 §16.12: generation validity is structural and must be diagnosed
    # before participant resolution or temporal admissibility.
    prior = [item for item in book.deadlines if item.identity == identity]
    if prior and generation <= max(item.generation for item in prior):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "generation must increase monotonically")
    if any(item.status in (
        DeadlineStatus.SCHEDULED, DeadlineStatus.CANCEL_PENDING,
        DeadlineStatus.CLAIMED, DeadlineStatus.DISPATCHED,
    ) for item in prior):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "prior generation is not terminal")
    if not isinstance(state, ReferenceState):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "reference state has an invalid type")
    # R1 §16.1.15: D<=W is LateInput before participant, phase or microstep checks.
    if book.watermark_common is not None and at_common <= book.watermark_common:
        return DeadlineEvaluation(book, DeadlineCode.LATE_INPUT,
                                  "deadline is at or behind the closed global cut")
    book_state_error = _validate_book_state(book, state)
    if book_state_error is not None:
        return DeadlineEvaluation(
            book, book_state_error[0], book_state_error[1]
        )
    state_error = _validate_reference_state(state)
    if state_error is not None:
        return DeadlineEvaluation(
            book, _reference_state_error_code(state_error), state_error
        )
    participants, participant_error, participant_detail = _input_class_domains(
        state, input_class="deadline_publish", owner=owner
    )
    if participant_error is not None:
        return DeadlineEvaluation(book, participant_error, participant_detail)
    assert participants is not None
    domain = next(item for item in participants if item.domain_id == owner)
    if not all(_exact(value) for value in (
        domain.local_to_common, domain.common_offset, domain.progress_local
    )) or domain.local_to_common <= 0:
        return DeadlineEvaluation(book, DeadlineCode.INDETERMINATE,
                                  "owner clock conversion is not comparable")
    if (
        (book.watermark_common is not None and not _exact(book.watermark_common))
        or (state.watermark_common is not None and not _exact(state.watermark_common))
    ):
        return DeadlineEvaluation(book, DeadlineCode.INDETERMINATE,
                                  "watermark is not exact")
    if state.watermark_common != book.watermark_common:
        return DeadlineEvaluation(book, DeadlineCode.INDETERMINATE,
                                  "deadline and reference watermarks disagree")
    # R1 C06: D may equal P_owner only under the explicit microstep rule,
    # but it must be strictly later than every non-owner participant.
    for participant in participants:
        if participant.domain_id == owner:
            continue
        if at_common <= participant.progress_common():
            return DeadlineEvaluation(
                book, DeadlineCode.LATE_INPUT,
                "deadline is at/behind a non-owner participant frontier",
            )
    progress = domain.progress_common()
    if at_common < progress or (
        book.watermark_common is not None and at_common <= book.watermark_common
    ):
        return DeadlineEvaluation(book, DeadlineCode.LATE_INPUT,
                                  "deadline is behind confirmed progress or closed W")
    if at_common == progress and not microstep:
        return DeadlineEvaluation(book, DeadlineCode.INDETERMINATE,
                                  "D=P_d requires an explicit microstep")
    # R1 §16.1.15: classify temporal admission before phase evidence and
    # microstep capacity; phase metadata is relevant only after D is admissible.
    effective_microstep = (
        microstep_level if microstep_level is not None else (1 if microstep else 0)
    )
    if effective_microstep > book.max_microsteps:
        return DeadlineEvaluation(
            book, DeadlineCode.RESOURCE_EXHAUSTED,
            "deadline microstep exceeds the finite book limit",
        )
    phase_error = _phase_binding_error(
        state, relation_id=phase_relation_id, phase_order=phase_order,
        evidence_id=phase_evidence,
        phase_profile=state.profile if phase_relation_id is not None else None,
        phase_profile_revision=(
            state.profile_revision if phase_relation_id is not None else None
        ),
        scope="deadline_watermark_group",
    )
    if phase_error is not None:
        return DeadlineEvaluation(book, phase_error[0], phase_error[1])
    prior = [item for item in book.deadlines if item.identity == identity]
    if prior and generation <= max(item.generation for item in prior):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "generation must increase monotonically")
    if any(item.status in (
        DeadlineStatus.SCHEDULED, DeadlineStatus.CANCEL_PENDING,
        DeadlineStatus.CLAIMED, DeadlineStatus.DISPATCHED,
    ) for item in prior):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "prior generation is not terminal")
    deadline = Deadline(
        owner, identity, generation, Fraction(at_common), effect_id,
        commutative, phase_order, phase_evidence,
        (microstep_level if microstep_level is not None else (1 if microstep else 0)),
        phase_relation_id=phase_relation_id,
        phase_profile=state.profile if phase_relation_id is not None else None,
        phase_profile_revision=(
            state.profile_revision if phase_relation_id is not None else None
        ),
    )
    return DeadlineEvaluation(
        replace(book, deadlines=book.deadlines + (deadline,)),
        DeadlineCode.ACCEPTED,
        "deadline admitted",
    )


def _input_class_domains(
    state: ReferenceState, *, input_class: str, owner: str
) -> tuple[tuple[ClockDomain, ...] | None, DeadlineCode | None, str]:
    """Resolve the complete profile-declared participant set for one input class."""
    declarations = dict(state.input_participants)
    expected = declarations.get(input_class)
    if expected is None:
        return None, DeadlineCode.BLOCKED, (
            f"{input_class} participant set is not declared by the profile"
        )
    if not expected:
        return None, DeadlineCode.BLOCKED, (
            f"{input_class} participant set is empty; A(E) unavailable"
        )
    if owner not in expected:
        return None, DeadlineCode.BLOCKED, (
            f"{input_class} participant set omits the direct owner; A(E) unavailable"
        )
    by_id = {domain.domain_id: domain for domain in state.domains}
    missing = expected - set(by_id)
    if missing:
        return None, DeadlineCode.BLOCKED, (
            f"{input_class} participant set incomplete; missing {sorted(missing)}"
        )
    selected = tuple(by_id[item] for item in sorted(expected))
    if any(not all(_exact(value) for value in (
        domain.local_to_common, domain.common_offset, domain.progress_local
    )) or domain.local_to_common <= 0 for domain in selected):
        return None, DeadlineCode.INDETERMINATE, (
            f"{input_class} participant clock conversion is not comparable"
        )
    return selected, None, "complete input-class participant set"


def _cancellation_admission_frontier(
    book: DeadlineBook, state: ReferenceState, *, owner: str
) -> tuple[Fraction | None, DeadlineCode | None, str]:
    """Derive A(E) from all declared participants, including the direct owner, and W."""
    book_error = _validate_book_state(book, state)
    if book_error is not None:
        return None, book_error[0], book_error[1]
    state_error = _validate_reference_state(state)
    if state_error is not None:
        return None, _reference_state_error_code(state_error), state_error
    if state.watermark_common != book.watermark_common:
        return None, DeadlineCode.INDETERMINATE, "deadline and reference watermarks disagree"

    participants, participant_error, participant_detail = _input_class_domains(
        state, input_class="deadline_cancel", owner=owner
    )
    if participant_error is not None:
        return None, participant_error, participant_detail
    assert participants is not None

    progresses: list[Fraction] = [
        Fraction(domain.progress_common()) for domain in participants
    ]
    if book.watermark_common is not None:
        progresses.append(Fraction(book.watermark_common))
    return max(progresses, default=Fraction(0)), None, "complete admission frontier"


def cancel_deadline(
    book: DeadlineBook,
    state: ReferenceState,
    *,
    owner: str,
    identity: str,
    generation: int,
    at_common: Fraction,
    microstep_level: int | None = None,
    phase_order: int | None = None,
    phase_evidence: str | None = None,
    phase_relation_id: str | None = None,
) -> DeadlineEvaluation:
    """Admit a cancellation only after deriving A(E) and any C=D order."""
    if (
        not isinstance(owner, str) or not owner.strip()
        or not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or not _exact(at_common)
        or (microstep_level is not None and (
            not isinstance(microstep_level, int) or isinstance(microstep_level, bool)
            or microstep_level < 0
        ))
        or (phase_order is not None and (
            not isinstance(phase_order, int) or isinstance(phase_order, bool)
        ))
        or (phase_evidence is not None and (
            not isinstance(phase_evidence, str) or not phase_evidence.strip()
        ))
        or ((phase_order is None) != (phase_evidence is None))
        or (phase_relation_id is not None and (
            not isinstance(phase_relation_id, str) or not phase_relation_id.strip()
        ))
        or (phase_relation_id is not None and (
            phase_order is None or phase_evidence is None
        ))
    ):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "invalid cancellation descriptor")
    book_error = _validate_book(book)
    if book_error is not None:
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT, book_error)
    deadline = _find(book, identity, generation)
    if deadline is None or deadline.owner != owner:
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "unknown owner, identity, or generation")
    admission_frontier, frontier_error, frontier_detail = (
        _cancellation_admission_frontier(book, state, owner=owner)
    )
    if frontier_error is not None:
        return DeadlineEvaluation(book, frontier_error, frontier_detail)
    assert admission_frontier is not None
    # R1 §16.1.10–11 / R2-T06: finish admission-frontier classification
    # before consulting phase evidence for the C=D causal tie.
    if at_common <= admission_frontier:
        return DeadlineEvaluation(book, DeadlineCode.LATE_INPUT,
                                  "C<=A(E) is retroactive")
    if at_common > deadline.at_common:
        return DeadlineEvaluation(book, DeadlineCode.LATE_INPUT,
                                  "C>D cannot suppress the deadline")
    if microstep_level is not None and microstep_level > book.max_microsteps:
        return DeadlineEvaluation(
            book, DeadlineCode.RESOURCE_EXHAUSTED,
            "cancellation microstep exceeds the finite book limit",
        )
    if deadline.status is not DeadlineStatus.SCHEDULED:
        return DeadlineEvaluation(book, DeadlineCode.LATE_INPUT,
                                  "deadline is no longer cancellable")
    phase_error = _phase_binding_error(
        state, relation_id=phase_relation_id, phase_order=phase_order,
        evidence_id=phase_evidence,
        phase_profile=state.profile if phase_relation_id is not None else None,
        phase_profile_revision=(
            state.profile_revision if phase_relation_id is not None else None
        ),
        scope="deadline_cancel_claim",
    )
    if phase_error is not None:
        return DeadlineEvaluation(book, phase_error[0], phase_error[1])
    if at_common == deadline.at_common:
        same_instant_request = Cancellation(
            owner, identity, generation, Fraction(at_common),
            microstep_level, phase_order, phase_evidence,
            phase_relation_id,
            state.profile if phase_relation_id is not None else None,
            state.profile_revision if phase_relation_id is not None else None,
        )
        precedes, phase_code, phase_detail = _cancellation_precedes_deadline(
            same_instant_request, deadline, state
        )
        if phase_code is not None:
            return DeadlineEvaluation(book, phase_code, phase_detail)
        if precedes is None:
            return DeadlineEvaluation(
                book, DeadlineCode.INDETERMINATE,
                "C=D requires a validated profile-owned phase relation",
            )
        if not precedes:
            return DeadlineEvaluation(
                book, DeadlineCode.LATE_INPUT,
                "same-instant cancellation follows the deadline claim",
            )
    if book.watermark_common is not None and book.watermark_common >= deadline.at_common:
        return DeadlineEvaluation(book, DeadlineCode.LATE_INPUT,
                                  "W already closed the deadline instant")
    pending = Cancellation(
        owner, identity, generation, Fraction(at_common),
        microstep_level, phase_order, phase_evidence,
        phase_relation_id,
        state.profile if phase_relation_id is not None else None,
        state.profile_revision if phase_relation_id is not None else None,
    )
    updated = replace(deadline, status=DeadlineStatus.CANCEL_PENDING)
    next_book = _replace_deadline(book, updated)
    next_book = replace(
        next_book,
        pending_cancellations=next_book.pending_cancellations + (pending,),
    )
    return DeadlineEvaluation(next_book, DeadlineCode.ACCEPTED,
                              "cancellation admitted; arbitration pending")


def arbitrate_cancellations(
    book: DeadlineBook, state: ReferenceState | None = None
) -> DeadlineEvaluation:
    """Apply only owner/identity/generation-consistent admitted cancellations."""
    book_error = _validate_book_state(book, state)
    if book_error is not None:
        return DeadlineEvaluation(book, book_error[0], book_error[1])
    next_book = book
    for request in book.pending_cancellations:
        deadline = _find(next_book, request.identity, request.generation)
        if deadline is None or deadline.status is not DeadlineStatus.CANCEL_PENDING:
            return DeadlineEvaluation(book, DeadlineCode.INDETERMINATE,
                                      "pending cancellation lost its active generation")
        next_book = _replace_deadline(
            next_book, replace(deadline, status=DeadlineStatus.CANCELLED)
        )
    next_book = replace(next_book, pending_cancellations=())
    return DeadlineEvaluation(next_book, DeadlineCode.ACCEPTED,
                              "all admitted cancellations arbitrated")


def _causal_order_error(
    group: list[Deadline], state: ReferenceState | None
) -> tuple[DeadlineCode, str] | None:
    """Require a registered profile relation for every non-commutative pair."""
    if len(group) < 2 or all(item.commutative for item in group):
        return None
    if not isinstance(state, ReferenceState):
        return (
            DeadlineCode.INDETERMINATE,
            "profile-owned phase relation is required for non-commutative events",
        )
    for index, left in enumerate(group):
        for right in group[index + 1:]:
            if left.commutative and right.commutative:
                continue
            precedes, code, detail = _compare_phase(
                state,
                left_relation_id=left.phase_relation_id,
                left_order=left.phase_order,
                left_evidence=left.phase_evidence,
                left_profile=left.phase_profile,
                left_profile_revision=left.phase_profile_revision,
                right_relation_id=right.phase_relation_id,
                right_order=right.phase_order,
                right_evidence=right.phase_evidence,
                right_profile=right.phase_profile,
                right_profile_revision=right.phase_profile_revision,
                scope="deadline_watermark_group",
            )
            if code is not None:
                return code, detail
            if precedes is None:
                return (
                    DeadlineCode.INDETERMINATE,
                    detail or "profile relation does not prove a strict event order",
                )
    return None


def _order_deadline_group(
    group: list[Deadline], state: ReferenceState | None
) -> list[Deadline] | None:
    """Topologically order strict profile edges; identity breaks commuting ties."""
    remaining = list(group)
    ordered: list[Deadline] = []
    while remaining:
        minima: list[Deadline] = []
        for candidate in remaining:
            has_predecessor = False
            for other in remaining:
                if other is candidate or (other.commutative and candidate.commutative):
                    continue
                if not isinstance(state, ReferenceState):
                    return None
                precedes, code, _ = _compare_phase(
                    state,
                    left_relation_id=other.phase_relation_id,
                    left_order=other.phase_order,
                    left_evidence=other.phase_evidence,
                    left_profile=other.phase_profile,
                    left_profile_revision=other.phase_profile_revision,
                    right_relation_id=candidate.phase_relation_id,
                    right_order=candidate.phase_order,
                    right_evidence=candidate.phase_evidence,
                    right_profile=candidate.phase_profile,
                    right_profile_revision=candidate.phase_profile_revision,
                    scope="deadline_watermark_group",
                )
                if code is not None:
                    return None
                if precedes is True:
                    has_predecessor = True
                    break
            if not has_predecessor:
                minima.append(candidate)
        if not minima:
            return None
        minima.sort(key=lambda item: item.identity)
        chosen = minima[0]
        ordered.append(chosen)
        remaining.remove(chosen)
    return ordered


def close_watermark(
    book: DeadlineBook,
    target_common: Fraction,
    state: ReferenceState | None = None,
) -> DeadlineEvaluation:
    """Close W only after cancellation arbitration and profile-owned causal ordering."""
    book_error = _validate_book_state(book, state)
    if book_error is not None:
        return DeadlineEvaluation(book, book_error[0], book_error[1])
    if state is not None:
        state_error = _validate_reference_state(state)
        if state_error is not None:
            return DeadlineEvaluation(
                book, _reference_state_error_code(state_error), state_error
            )
        if state.watermark_common != book.watermark_common:
            return DeadlineEvaluation(
                book, DeadlineCode.INDETERMINATE,
                "deadline and reference watermarks disagree",
            )
    if not _exact(target_common):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "watermark target must be exact")
    if book.watermark_common is not None and target_common < book.watermark_common:
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "watermark cannot regress")
    for request in book.pending_cancellations:
        deadline = _find(book, request.identity, request.generation)
        if deadline is not None and deadline.at_common <= target_common:
            return DeadlineEvaluation(book, DeadlineCode.BLOCKED,
                                      "admitted cancellation must be arbitrated before W closes D")
    due = [
        item for item in book.deadlines
        if item.status is DeadlineStatus.SCHEDULED and item.at_common <= target_common
    ]
    if state is None and any(
        item.phase_order is not None
        or item.phase_evidence is not None
        or item.phase_relation_id is not None
        for item in due
    ):
        return DeadlineEvaluation(
            book, DeadlineCode.INDETERMINATE,
            "phase metadata cannot be validated without its profile-owned registry",
        )
    instants = sorted({item.at_common for item in due})
    ordered: list[Deadline] = []
    for instant in instants:
        group = [item for item in due if item.at_common == instant]
        order_error = _causal_order_error(group, state)
        if order_error is not None:
            return DeadlineEvaluation(book, order_error[0], order_error[1])
        group_ordered = _order_deadline_group(group, state)
        if group_ordered is None:
            return DeadlineEvaluation(
                book, DeadlineCode.INDETERMINATE,
                "profile-owned phase relation does not provide an acyclic strict order",
            )
        ordered.extend(group_ordered)
    next_book = book
    for item in ordered:
        next_book = _replace_deadline(
            next_book, replace(item, status=DeadlineStatus.CLAIMED)
        )
    next_book = replace(next_book, watermark_common=Fraction(target_common))
    return DeadlineEvaluation(
        next_book, DeadlineCode.ACCEPTED, "watermark closed after causal claims",
        tuple((item.identity, item.generation) for item in ordered),
    )


def replace_deadline(
    book: DeadlineBook,
    state: ReferenceState,
    *,
    owner: str,
    identity: str,
    generation: int,
    cancel_at: Fraction,
    new_generation: int,
    new_at_common: Fraction,
    new_effect_id: str,
    microstep: bool = False,
    commutative: bool = False,
    cancel_phase_relation_id: str | None = None,
    cancel_phase_order: int | None = None,
    cancel_phase_evidence: str | None = None,
    new_phase_relation_id: str | None = None,
    new_phase_order: int | None = None,
    new_phase_evidence: str | None = None,
) -> DeadlineEvaluation:
    """Atomically replace a deadline using the profile's deadline_replace set."""
    if (
        not isinstance(owner, str) or not owner.strip()
        or not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
        or not isinstance(new_generation, int) or isinstance(new_generation, bool)
        or new_generation < 0
        or not _exact(cancel_at) or not _exact(new_at_common)
        or not isinstance(new_effect_id, str) or not new_effect_id.strip()
        or not isinstance(microstep, bool)
        or not isinstance(commutative, bool)
        or any(
            value is not None and (
                not isinstance(value, str) or not value.strip()
            )
            for value in (
                cancel_phase_relation_id, cancel_phase_evidence,
                new_phase_relation_id, new_phase_evidence,
            )
        )
        or any(
            value is not None and (
                not isinstance(value, int) or isinstance(value, bool)
            )
            for value in (cancel_phase_order, new_phase_order)
        )
        or ((cancel_phase_order is None) != (cancel_phase_evidence is None))
        or ((new_phase_order is None) != (new_phase_evidence is None))
        or (cancel_phase_relation_id is not None and cancel_phase_order is None)
        or (new_phase_relation_id is not None and new_phase_order is None)
    ):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT, "invalid replacement descriptor"
        )
    book_error = _validate_book(book)
    if book_error is not None:
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT, book_error)
    if any(item.effect_id == new_effect_id for item in book.deadlines):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT, "replacement effect identity is already used"
        )
    prior = [item for item in book.deadlines if item.identity == identity]
    if prior and new_generation <= max(item.generation for item in prior):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT,
            "replacement generation must increase monotonically",
        )
    if new_generation <= generation:
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT,
            "replacement generation must increase",
        )
    predecessor = _find(book, identity, generation)
    if predecessor is None or predecessor.owner != owner:
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT,
            "unknown owner, identity, or generation",
        )
    if predecessor.status is not DeadlineStatus.SCHEDULED:
        return DeadlineEvaluation(
            book, DeadlineCode.LATE_INPUT,
            "deadline is no longer replaceable",
        )
    state_error = _validate_reference_state(state)
    if state_error is not None:
        return DeadlineEvaluation(
            book, _reference_state_error_code(state_error), state_error
        )
    book_state_error = _validate_book_state(book, state)
    if book_state_error is not None:
        return DeadlineEvaluation(
            book, book_state_error[0], book_state_error[1]
        )
    if state.watermark_common != book.watermark_common:
        return DeadlineEvaluation(
            book, DeadlineCode.INDETERMINATE,
            "deadline and reference watermarks disagree",
        )
    participants, participant_error, participant_detail = _input_class_domains(
        state, input_class="deadline_replace", owner=owner
    )
    if participant_error is not None:
        return DeadlineEvaluation(book, participant_error, participant_detail)
    assert participants is not None
    frontier_values = [Fraction(item.progress_common()) for item in participants]
    if book.watermark_common is not None:
        frontier_values.append(Fraction(book.watermark_common))
    admission_frontier = max(frontier_values)
    if cancel_at <= admission_frontier:
        return DeadlineEvaluation(
            book, DeadlineCode.LATE_INPUT,
            "replacement C<=A(E_replace) is retroactive",
        )
    if cancel_at > predecessor.at_common:
        return DeadlineEvaluation(
            book, DeadlineCode.LATE_INPUT,
            "replacement cancellation is after the predecessor deadline",
        )
    if cancel_at == predecessor.at_common:
        cancel_phase_error = _phase_binding_error(
            state,
            relation_id=cancel_phase_relation_id,
            phase_order=cancel_phase_order,
            evidence_id=cancel_phase_evidence,
            phase_profile=state.profile if cancel_phase_relation_id is not None else None,
            phase_profile_revision=(
                state.profile_revision if cancel_phase_relation_id is not None else None
            ),
            scope="deadline_cancel_claim",
        )
        if cancel_phase_error is not None:
            return DeadlineEvaluation(book, cancel_phase_error[0], cancel_phase_error[1])
        request = Cancellation(
            owner, identity, generation, Fraction(cancel_at),
            None, cancel_phase_order, cancel_phase_evidence,
            cancel_phase_relation_id,
            state.profile if cancel_phase_relation_id is not None else None,
            state.profile_revision if cancel_phase_relation_id is not None else None,
        )
        precedes, phase_code, phase_detail = _cancellation_precedes_deadline(
            request, predecessor, state
        )
        if phase_code is not None:
            return DeadlineEvaluation(book, phase_code, phase_detail)
        if precedes is None:
            return DeadlineEvaluation(
                book, DeadlineCode.INDETERMINATE,
                "replacement C=D has no proven profile-owned causal order",
            )
        if not precedes:
            return DeadlineEvaluation(
                book, DeadlineCode.LATE_INPUT,
                "replacement cancellation follows the predecessor claim",
            )
    if new_at_common < cancel_at:
        return DeadlineEvaluation(
            book, DeadlineCode.LATE_INPUT,
            "replacement deadline precedes the replacement operation",
        )
    if new_at_common == cancel_at:
        return DeadlineEvaluation(
            book, DeadlineCode.INDETERMINATE,
            "replacement deadline must be strictly later than cancellation",
        )
    new_phase_error = _phase_binding_error(
        state,
        relation_id=new_phase_relation_id,
        phase_order=new_phase_order,
        evidence_id=new_phase_evidence,
        phase_profile=state.profile if new_phase_relation_id is not None else None,
        phase_profile_revision=(
            state.profile_revision if new_phase_relation_id is not None else None
        ),
        scope="deadline_watermark_group",
    )
    if new_phase_error is not None:
        return DeadlineEvaluation(book, new_phase_error[0], new_phase_error[1])
    effective_microstep = 1 if microstep else 0
    if effective_microstep > book.max_microsteps:
        return DeadlineEvaluation(
            book, DeadlineCode.RESOURCE_EXHAUSTED,
            "replacement microstep exceeds the finite book limit",
        )
    successor = Deadline(
        owner, identity, new_generation, Fraction(new_at_common),
        new_effect_id, commutative, new_phase_order, new_phase_evidence,
        effective_microstep,
        phase_relation_id=new_phase_relation_id,
        phase_profile=state.profile if new_phase_relation_id is not None else None,
        phase_profile_revision=(
            state.profile_revision if new_phase_relation_id is not None else None
        ),
    )
    # The predecessor cancellation and successor publication are one commit.
    next_book = replace(
        book,
        deadlines=tuple(
            replace(item, status=DeadlineStatus.CANCELLED)
            if (item.identity, item.generation) == (identity, generation)
            else item
            for item in book.deadlines
        ) + (successor,),
    )
    return DeadlineEvaluation(
        next_book, DeadlineCode.ACCEPTED,
        "old generation cancelled and replacement published atomically",
    )


def dispatch_deadline(
    book: DeadlineBook, *, identity: str, generation: int
) -> DeadlineEvaluation:
    """Dispatch only a claimed current generation; repeated dispatch is idempotent."""
    book_error = _validate_book_state(book)
    if book_error is not None:
        return DeadlineEvaluation(book, book_error[0], book_error[1])
    if (
        not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
    ):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT, "invalid dispatch identity or generation"
        )
    deadline = _find(book, identity, generation)
    if deadline is None:
        return DeadlineEvaluation(book, DeadlineCode.STALE_IGNORED,
                                  "stale identity or generation ignored")
    if deadline.status in (DeadlineStatus.DISPATCHED, DeadlineStatus.COMPLETED):
        return DeadlineEvaluation(book, DeadlineCode.ACCEPTED,
                                  "dispatch already recorded; no repeated effect")
    if deadline.status is not DeadlineStatus.CLAIMED:
        return DeadlineEvaluation(book, DeadlineCode.STALE_IGNORED,
                                  "deadline is not claimed; no effect dispatched")
    next_book = _replace_deadline(
        book, replace(deadline, status=DeadlineStatus.DISPATCHED)
    )
    return DeadlineEvaluation(next_book, DeadlineCode.ACCEPTED,
                              "claimed deadline dispatched exactly once")


def complete_deadline(
    book: DeadlineBook, *, identity: str, generation: int
) -> DeadlineEvaluation:
    """Record completion without allowing a second dispatch."""
    book_error = _validate_book_state(book)
    if book_error is not None:
        return DeadlineEvaluation(book, book_error[0], book_error[1])
    if (
        not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
    ):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT, "invalid completion identity or generation"
        )
    deadline = _find(book, identity, generation)
    if deadline is None or deadline.status is not DeadlineStatus.DISPATCHED:
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "only a dispatched generation can complete")
    next_book = _replace_deadline(
        book, replace(deadline, status=DeadlineStatus.COMPLETED)
    )
    return DeadlineEvaluation(next_book, DeadlineCode.ACCEPTED,
                              "deadline completed")


def schedule_microstep(
    book: DeadlineBook,
    *,
    owner: str,
    identity: str,
    generation: int,
    at_common: Fraction,
    effect_id: str,
    current_microstep: int,
    commutative: bool = False,
) -> DeadlineEvaluation:
    """Admit a same-instant child only with finite, strictly increasing microstep."""
    book_error = _validate_book_state(book)
    if book_error is not None:
        return DeadlineEvaluation(book, book_error[0], book_error[1])
    if (
        not isinstance(owner, str) or not owner.strip()
        or not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
        or not isinstance(effect_id, str) or not effect_id.strip()
        or not isinstance(commutative, bool)
        or not _exact(at_common)
        or not isinstance(current_microstep, int)
        or isinstance(current_microstep, bool)
        or current_microstep < 0
    ):
        return DeadlineEvaluation(
            book, DeadlineCode.INVALID_INPUT, "invalid microstep descriptor"
        )
    if current_microstep >= book.max_microsteps:
        return DeadlineEvaluation(
            book, DeadlineCode.RESOURCE_EXHAUSTED, "microstep limit exhausted"
        )
    if any(item.at_common == at_common and item.microstep > current_microstep
           for item in book.deadlines):
        return DeadlineEvaluation(book, DeadlineCode.INVALID_INPUT,
                                  "microstep progression must be serialized")
    # The synthetic profile state has no authority to assert a physical phase.
    # The explicit microstep is a logical delta-cycle only.
    from chronos_reference import ClockDomain, make_state
    state = make_state(
        profile="ABSTRACT-R2-MICROSTEP",
        domains=[ClockDomain(owner, Fraction(1), progress_local=Fraction(at_common),
                             horizon_local=Fraction(at_common))],
        expected_participants=[owner],
        watermark_common=book.watermark_common,
    )
    return publish_deadline(
        book, state, owner=owner, identity=identity, generation=generation,
        at_common=at_common, effect_id=effect_id, microstep=True,
        microstep_level=current_microstep + 1, commutative=commutative,
    )


def active_deadlines(book: DeadlineBook) -> tuple[Deadline, ...]:
    """Return a stable identity-sorted view of nonterminal deadline generations."""
    terminal = {DeadlineStatus.CANCELLED, DeadlineStatus.COMPLETED, DeadlineStatus.FAILED}
    return tuple(sorted(
        (item for item in book.deadlines if item.status not in terminal),
        key=lambda item: (item.at_common, item.identity, item.generation),
    ))
