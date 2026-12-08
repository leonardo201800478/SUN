"""Deterministic accepted-input and replay oracle for R2-T12."""
from __future__ import annotations
import hashlib
import json
from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction

from resource_reference import (
    ResourceCode, ResourceLedger, reserve, validate_resource_ledger,
)


class ReplayCode(str, Enum):
    OK = "Ok"
    BLOCKED = "Blocked"
    LATE_INPUT = "LateInput"
    INVALID_INPUT = "InvalidInput"
    RESOURCE_EXHAUSTED = "ResourceExhausted"
    INDETERMINATE = "IndeterminateCausalOrder"
    INVARIANT_VIOLATION = "InvariantViolation"


@dataclass(frozen=True)
class Participant:
    name: str
    progress_common: Fraction | None
    horizon_common: Fraction | None
    conversion_valid: bool = True


@dataclass(frozen=True)
class InputContract:
    input_class: str
    participants: tuple[str, ...]


@dataclass(frozen=True)
class ReplayIdentity:
    """Immutable identity binding the admission state to one replay session."""

    replay_id: str
    rom_sha256: str
    initial_state_sha256: str
    contract_version: str
    model_version: str
    profile_revision: str


@dataclass(frozen=True)
class ExternalInput:
    identity: str
    input_class: str
    owner: str
    at_common: Fraction
    payload: str
    participants: tuple[str, ...]
    logical_order: int | None = None
    commutative: bool = False


@dataclass(frozen=True)
class AcceptedInput:
    sequence: int
    event: ExternalInput


@dataclass(frozen=True)
class ReplayState:
    profile: str
    participants: tuple[Participant, ...]
    contracts: tuple[InputContract, ...]
    watermark: Fraction | None = None
    accepted: tuple[AcceptedInput, ...] = ()
    applied_ids: tuple[str, ...] = ()
    pending_obligations: tuple[Fraction, ...] = ()
    recalculate_required: tuple[str, ...] = ()
    virtual_effects: tuple[tuple[str, str], ...] = ()
    accepted_batches: tuple[tuple[str, ...], ...] = ()
    replay_identity: ReplayIdentity | None = None
    causal_line_id: str = "line-root"


@dataclass(frozen=True)
class ReplayEvaluation:
    code: ReplayCode
    state: ReplayState
    detail: str = ""
    resource_ledger: ResourceLedger | None = None


def _exact(value: object) -> bool:
    """Accept exact integer/rational time and reject floating-point coordinates."""
    return type(value) is int or type(value) is Fraction


def _validate_event(event: object) -> str | None:
    """Validate an external event before looking up its temporal admission frontier."""
    if not isinstance(event, ExternalInput):
        return "invalid input event"
    if any(type(value) is not str or not value.strip() for value in (
        event.identity, event.input_class, event.owner, event.payload
    )):
        return "invalid event identity/payload"
    if not _exact(event.at_common):
        return "invalid event time"
    if (
        type(event.participants) is not tuple
        or not event.participants
        or any(type(name) is not str or not name.strip() for name in event.participants)
        or len(set(event.participants)) != len(event.participants)
    ):
        return "invalid event participants"
    if event.logical_order is not None and (
        type(event.logical_order) is not int or event.logical_order < 0
    ):
        return "invalid logical order"
    if type(event.commutative) is not bool:
        return "invalid commutativity declaration"
    return None


def _accepted_same_time_order_error(accepted: tuple[AcceptedInput, ...]) -> str | None:
    """Reject accepted logs that cannot have a stable same-instant logical order."""
    by_time = {}
    for item in accepted:
        by_time.setdefault(item.event.at_common, []).append(item.event)
    for events in by_time.values():
        if len(events) < 2:
            continue
        if all(event.commutative for event in events):
            keys = tuple(
                (event.logical_order if event.logical_order is not None else -1, event.identity)
                for event in events
            )
            if keys != tuple(sorted(keys)):
                return "commutative accepted inputs are not in canonical same-time order"
            continue
        orders = tuple(event.logical_order for event in events)
        if (
            any(order is None for order in orders)
            or len(set(orders)) != len(orders)
            or orders != tuple(sorted(orders))
        ):
            return "noncommutative accepted inputs lack a unique ordered same-time sequence"
    return None


def _validate_state(state: object) -> str | None:
    """Validate participant contracts, admitted sequence, and replay ledgers."""
    if not isinstance(state, ReplayState) or type(state.profile) is not str or not state.profile.strip():
        return "invalid replay state/profile"
    if type(state.causal_line_id) is not str or not state.causal_line_id.strip():
        return "invalid causal line identity"
    identity = state.replay_identity
    if identity is not None:
        if (
            not isinstance(identity, ReplayIdentity)
            or any(type(value) is not str or not value.strip() for value in (
                identity.replay_id, identity.contract_version,
                identity.model_version, identity.profile_revision,
            ))
            or any(
                type(value) is not str
                or len(value) != 64
                or any(char not in "0123456789abcdef" for char in value)
                for value in (identity.rom_sha256, identity.initial_state_sha256)
            )
        ):
            return "invalid replay identity"
    if type(state.participants) is not tuple or type(state.contracts) is not tuple or type(state.accepted) is not tuple:
        return "invalid replay collections"
    if (
        type(state.recalculate_required) is not tuple
        or type(state.pending_obligations) is not tuple
        or type(state.applied_ids) is not tuple
        or type(state.virtual_effects) is not tuple
        or type(state.accepted_batches) is not tuple
    ):
        return "invalid replay ledgers"
    if state.watermark is not None and not _exact(state.watermark):
        return "invalid watermark"
    names = set()
    for participant in state.participants:
        if (
            not isinstance(participant, Participant)
            or type(participant.name) is not str
            or not participant.name.strip()
            or participant.name in names
        ):
            return "invalid participant"
        names.add(participant.name)
        if participant.progress_common is not None and not _exact(participant.progress_common):
            return "invalid participant progress"
        if participant.horizon_common is not None and not _exact(participant.horizon_common):
            return "invalid participant horizon"
        if type(participant.conversion_valid) is not bool:
            return "invalid conversion validity"
    classes = set()
    for contract in state.contracts:
        if (
            not isinstance(contract, InputContract)
            or type(contract.input_class) is not str
            or not contract.input_class.strip()
            or contract.input_class in classes
        ):
            return "invalid input contract"
        classes.add(contract.input_class)
        if (
            type(contract.participants) is not tuple
            or not contract.participants
            or any(type(name) is not str or not name.strip() for name in contract.participants)
            or len(set(contract.participants)) != len(contract.participants)
        ):
            return "invalid contract participants"
    if any(type(name) is not str or name not in names for name in state.recalculate_required):
        return "invalid recalculation participant"
    if any(not _exact(value) for value in state.pending_obligations):
        return "invalid pending obligation"
    if any(type(identity) is not str for identity in state.applied_ids) or len(set(state.applied_ids)) != len(state.applied_ids):
        return "invalid applied input ledger"
    if any(
        not isinstance(item, AcceptedInput)
        or type(item.sequence) is not int
        or item.sequence < 1
        or _validate_event(item.event)
        for item in state.accepted
    ):
        return "invalid accepted input log"
    if tuple(item.sequence for item in state.accepted) != tuple(range(1, len(state.accepted) + 1)):
        return "non-contiguous accepted input sequence"
    if any(
        left.event.at_common > right.event.at_common
        for left, right in zip(state.accepted, state.accepted[1:])
    ):
        return "accepted input timestamps decrease"
    order_error = _accepted_same_time_order_error(state.accepted)
    if order_error is not None:
        return order_error
    contracts_by_class = {contract.input_class: contract for contract in state.contracts}
    for accepted in state.accepted:
        event = accepted.event
        contract = contracts_by_class.get(event.input_class)
        if not _event_matches_contract(event, contract):
            return "accepted input diverges from profile participant contract"
    accepted_ids = tuple(item.event.identity for item in state.accepted)
    if len(set(accepted_ids)) != len(accepted_ids) or not set(state.applied_ids).issubset(accepted_ids):
        return "invalid accepted/applied identity relation"
    flattened_batches = []
    for batch in state.accepted_batches:
        if (
            type(batch) is not tuple or not batch
            or any(type(identity) is not str or not identity.strip() for identity in batch)
            or len(set(batch)) != len(batch)
        ):
            return "invalid accepted batch boundary"
        flattened_batches.extend(batch)
    if tuple(flattened_batches) != accepted_ids:
        return "accepted batch boundaries do not partition the accepted log"
    if state.applied_ids != accepted_ids[: len(state.applied_ids)]:
        return "applied input ledger is not an accepted-log prefix"
    if any(
        type(pair) is not tuple or len(pair) != 2
        or type(pair[0]) is not str or type(pair[1]) is not str
        for pair in state.virtual_effects
    ):
        return "invalid virtual effect ledger"
    expected_virtual_effects = tuple(
        (item.event.identity, item.event.payload)
        for item in state.accepted
        if item.event.identity in set(state.applied_ids)
    )
    if state.virtual_effects != expected_virtual_effects:
        return "virtual effect ledger diverges from accepted/applied inputs"
    return None


def _frontier(state: ReplayState, participants: tuple[str, ...]) -> tuple[ReplayCode, Fraction | None]:
    """Build A(E) only after all declared participants and conversions are available."""
    by_name = {participant.name: participant for participant in state.participants}
    if not participants or any(name not in by_name for name in participants):
        return ReplayCode.BLOCKED, None
    members = [by_name[name] for name in participants]
    if any(member.progress_common is None for member in members):
        return ReplayCode.BLOCKED, None
    if any(not member.conversion_valid for member in members):
        return ReplayCode.INDETERMINATE, None
    values = [member.progress_common for member in members]
    if state.watermark is not None:
        values.append(state.watermark)
    return ReplayCode.OK, max(values)


def _same_time_append_is_deterministic(
    accepted: tuple[AcceptedInput, ...], event: ExternalInput,
) -> bool:
    """Require an incremental same-time input to append in the batch's canonical order."""
    peers = [item.event for item in accepted if item.event.at_common == event.at_common]
    if not peers:
        return True
    group = peers + [event]
    if all(item.commutative for item in group):
        keys = [
            (item.logical_order if item.logical_order is not None else -1, item.identity)
            for item in group
        ]
        return keys[-1] == max(keys)
    orders = [item.logical_order for item in group]
    return (
        all(order is not None for order in orders)
        and len(set(orders)) == len(orders)
        and event.logical_order > max(order for order in orders[:-1] if order is not None)
    )


def accept_input(state: ReplayState, event: ExternalInput) -> ReplayEvaluation:
    """Admit an input using the complete A(E), then invalidate participant horizons."""
    invalid = _validate_state(state) or _validate_event(event)
    if invalid:
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, invalid)
    existing = next((item for item in state.accepted if item.event.identity == event.identity), None)
    if existing is not None:
        if existing.event != event:
            return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, "input ID reused with divergent descriptor")
        if (event.identity,) not in state.accepted_batches:
            return ReplayEvaluation(
                ReplayCode.INVALID_INPUT, state,
                "single-input retry does not match an accepted batch boundary",
            )
        return ReplayEvaluation(ReplayCode.OK, state)
    contract = next((item for item in state.contracts if item.input_class == event.input_class), None)
    if contract is None or event.owner not in contract.participants or set(event.participants) != set(contract.participants):
        return ReplayEvaluation(ReplayCode.BLOCKED, state, "profile participant contract is incomplete or mismatched")
    if any(item.event.at_common > event.at_common for item in state.accepted):
        return ReplayEvaluation(ReplayCode.INDETERMINATE, state, "incremental input precedes an already accepted event")
    if not _same_time_append_is_deterministic(state.accepted, event):
        return ReplayEvaluation(ReplayCode.INDETERMINATE, state, "incremental same-time input cannot append in a stable logical order")
    code, frontier = _frontier(state, contract.participants)
    if code is not ReplayCode.OK:
        return ReplayEvaluation(code, state, "complete admission frontier unavailable")
    if event.at_common <= frontier:
        return ReplayEvaluation(ReplayCode.LATE_INPUT, state, "input is at/behind A(E)")
    accepted = AcceptedInput(len(state.accepted) + 1, event)
    invalidated = tuple(sorted(set(state.recalculate_required).union(contract.participants)))
    updated = replace(
        state,
        accepted=state.accepted + (accepted,),
        recalculate_required=invalidated,
        accepted_batches=state.accepted_batches + ((event.identity,),),
    )
    return ReplayEvaluation(ReplayCode.OK, updated)


def _accept_batch_without_resources(state: ReplayState, events: tuple[ExternalInput, ...]) -> ReplayEvaluation:
    """Atomically admit a complete batch; never publish a durable prefix."""
    invalid = _validate_state(state)
    if invalid:
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, invalid)
    if type(events) is not tuple or any(_validate_event(event) for event in events):
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, "invalid event batch")
    if len(events) > 1:
        by_time = {}
        for event in events:
            by_time.setdefault(event.at_common, []).append(event)
        for same_time in by_time.values():
            if len(same_time) > 1:
                orders = [event.logical_order for event in same_time]
                if all(order is not None for order in orders) and len(set(orders)) != len(orders):
                    if not all(event.commutative for event in same_time):
                        return ReplayEvaluation(ReplayCode.INDETERMINATE, state, "simultaneous inputs have conflicting logical order")
                if not all(order is not None for order in orders) and not all(event.commutative for event in same_time):
                    return ReplayEvaluation(ReplayCode.INDETERMINATE, state, "simultaneous concurrent inputs lack logical order")
        ordered = tuple(sorted(
            events,
            key=lambda event: (
                event.at_common,
                event.logical_order if event.logical_order is not None else -1,
                event.identity,
            ),
        ))
    else:
        ordered = events

    # An atomic retry is either the whole already-accepted batch or nothing.
    # Mixing existing identities with new entries is a partial retry and fails.
    existing_by_id = {
        item.event.identity: item.event for item in state.accepted
    }
    existing_count = sum(event.identity in existing_by_id for event in ordered)
    if existing_count:
        # _prevalidate_batch_structure has already validated the complete retry descriptor.
        return ReplayEvaluation(ReplayCode.OK, state)

    current = state
    for event in ordered:
        result = accept_input(current, event)
        if result.code is not ReplayCode.OK:
            # Discard every tentative transition and return the exact pre-batch state.
            return ReplayEvaluation(result.code, state, result.detail)
        current = result.state
    if ordered:
        current = replace(
            current,
            accepted_batches=state.accepted_batches + (
                tuple(event.identity for event in ordered),
            ),
        )
    return ReplayEvaluation(ReplayCode.OK, current)


def _event_matches_contract(event: ExternalInput, contract: InputContract | None) -> bool:
    """Check the complete declared participant contract for one batch event."""
    return (
        contract is not None
        and event.owner in contract.participants
        and set(event.participants) == set(contract.participants)
    )


def _prevalidate_batch_structure(
    state: ReplayState, events: tuple[ExternalInput, ...],
) -> ReplayEvaluation | None:
    """Validate batch shape, identities, participant contracts and conversions.

    This deliberately stops before comparing event timestamps with A(E), so
    resource descriptors/capacity can be checked before temporal admission.
    """
    invalid = _validate_state(state)
    if invalid:
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, invalid)
    if type(events) is not tuple or any(_validate_event(event) for event in events):
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, "invalid event batch")
    if len({event.identity for event in events}) != len(events):
        return ReplayEvaluation(
            ReplayCode.INVALID_INPUT, state,
            "duplicate input identity inside atomic batch",
        )

    ordered = tuple(sorted(
        events,
        key=lambda event: (
            event.at_common,
            event.logical_order if event.logical_order is not None else -1,
            event.identity,
        ),
    )) if len(events) > 1 else events
    if len(ordered) > 1:
        by_time = {}
        for event in ordered:
            by_time.setdefault(event.at_common, []).append(event)
        for same_time in by_time.values():
            if len(same_time) > 1:
                orders = [event.logical_order for event in same_time]
                if all(order is not None for order in orders) and len(set(orders)) != len(orders):
                    if not all(event.commutative for event in same_time):
                        return ReplayEvaluation(
                            ReplayCode.INDETERMINATE, state,
                            "simultaneous inputs have conflicting logical order",
                        )
                if not all(order is not None for order in orders) and not all(
                    event.commutative for event in same_time
                ):
                    return ReplayEvaluation(
                        ReplayCode.INDETERMINATE, state,
                        "simultaneous concurrent inputs lack logical order",
                    )

    existing_by_id = {item.event.identity: item.event for item in state.accepted}
    existing_count = sum(event.identity in existing_by_id for event in ordered)
    if existing_count:
        batch_ids = tuple(event.identity for event in ordered)
        if (
            existing_count != len(ordered)
            or any(existing_by_id.get(event.identity) != event for event in ordered)
            or batch_ids not in state.accepted_batches
        ):
            return ReplayEvaluation(
                ReplayCode.INVALID_INPUT, state,
                "batch retry is partial, crosses batch boundaries, or has a divergent descriptor",
            )
        return None

    if state.accepted and ordered and ordered[0].at_common < state.accepted[-1].event.at_common:
        return ReplayEvaluation(
            ReplayCode.INDETERMINATE, state,
            "incremental batch precedes an already accepted event",
        )
    tentative = state.accepted + tuple(
        AcceptedInput(len(state.accepted) + index + 1, event)
        for index, event in enumerate(ordered)
    )
    order_error = _accepted_same_time_order_error(tentative)
    if order_error is not None:
        return ReplayEvaluation(ReplayCode.INDETERMINATE, state, order_error)
    for event in ordered:
        contract = next(
            (item for item in state.contracts if item.input_class == event.input_class),
            None,
        )
        if not _event_matches_contract(event, contract):
            return ReplayEvaluation(
                ReplayCode.BLOCKED, state,
                "profile participant contract is incomplete or mismatched",
            )
        code, _ = _frontier(state, contract.participants)
        if code is not ReplayCode.OK:
            return ReplayEvaluation(
                code, state, "complete admission frontier unavailable",
            )
    return None


def _batch_reservation_identity(profile: str, events: tuple[ExternalInput, ...]) -> str:
    """Bind a reservation to the profile and the complete canonical batch descriptor."""
    descriptor = [
        profile,
        [
            [
                event.identity, event.input_class, event.owner, str(event.at_common),
                event.payload, list(event.participants), event.logical_order, event.commutative,
            ]
            for event in events
        ],
    ]
    material = json.dumps(descriptor, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    return "replay-batch:" + hashlib.sha256(material).hexdigest()

def _resource_reservation_present(ledger: ResourceLedger, identity: str) -> bool | None:
    """Return presence, or None when the reservation ledger shape is malformed."""
    if type(ledger.reservations) is not tuple:
        return None
    found = False
    for item in ledger.reservations:
        if (
            type(item) is not tuple or len(item) != 3
            or type(item[0]) is not str or not item[0].strip()
            or type(item[1]) is not int or item[1] <= 0
            or type(item[2]) is not tuple
            or any(type(effect) is not str or not effect.strip() for effect in item[2])
            or len(set(item[2])) != len(item[2])
        ):
            return None
        found = found or item[0] == identity
    return found


def accept_batch(
    state: ReplayState,
    events: tuple[ExternalInput, ...],
    *,
    resource_ledger: ResourceLedger | None = None,
    resource_amount: int | None = None,
) -> ReplayEvaluation:
    """Atomically admit a whole batch and preflight any required reservation.

    Resource structure and capacity are checked before temporal LateInput
    classification. The preflight ledger is immutable and is published only
    when the complete temporal batch is accepted.
    """
    if (resource_ledger is None) != (resource_amount is None):
        return ReplayEvaluation(
            ReplayCode.INVALID_INPUT, state,
            "resource_ledger and resource_amount must be supplied together",
            resource_ledger,
        )

    structural = _prevalidate_batch_structure(state, events)
    if structural is not None:
        return replace(structural, resource_ledger=resource_ledger)

    if resource_ledger is None:
        return _accept_batch_without_resources(state, events)

    ledger_error = validate_resource_ledger(resource_ledger)
    if ledger_error is not None:
        return ReplayEvaluation(
            ReplayCode.INVALID_INPUT, state,
            "invalid resource reservation ledger: " + ledger_error,
            resource_ledger,
        )
    if not events:
        return ReplayEvaluation(
            ReplayCode.INVALID_INPUT, state,
            "resource reservation requires a non-empty batch",
            resource_ledger,
        )

    ordered = tuple(sorted(
        events,
        key=lambda event: (
            event.at_common,
            event.logical_order if event.logical_order is not None else -1,
            event.identity,
        ),
    )) if len(events) > 1 else events
    batch_ids = tuple(event.identity for event in ordered)
    reservation_id = _batch_reservation_identity(state.profile, ordered)
    already_accepted = batch_ids in state.accepted_batches
    prior_reservation = _resource_reservation_present(resource_ledger, reservation_id)
    if prior_reservation is None:
        return ReplayEvaluation(
            ReplayCode.INVALID_INPUT, state,
            "invalid resource reservation ledger", resource_ledger,
        )
    if already_accepted != prior_reservation:
        return ReplayEvaluation(
            ReplayCode.INVARIANT_VIOLATION, state,
            "accepted batch and resource reservation ledger disagree", resource_ledger,
        )

    effects = tuple(f"replay-input:{state.profile}:{identity}" for identity in batch_ids)
    reservation = reserve(resource_ledger, reservation_id, resource_amount, effects)
    if reservation.code is not ResourceCode.OK:
        code = {
            ResourceCode.INVALID_INPUT: ReplayCode.INVALID_INPUT,
            ResourceCode.RESOURCE_EXHAUSTED: ReplayCode.RESOURCE_EXHAUSTED,
            ResourceCode.INVARIANT_VIOLATION: ReplayCode.INVARIANT_VIOLATION,
        }.get(reservation.code, ReplayCode.INVARIANT_VIOLATION)
        return ReplayEvaluation(code, state, reservation.detail, resource_ledger)

    candidate = _accept_batch_without_resources(state, events)
    if candidate.code is not ReplayCode.OK:
        return replace(candidate, resource_ledger=resource_ledger)
    return ReplayEvaluation(
        ReplayCode.OK, candidate.state, resource_ledger=reservation.ledger
    )


def recalculate_horizon(state: ReplayState, participant_name: str, horizon: Fraction) -> ReplayEvaluation:
    """Republish one participant's safe horizon after an accepted input invalidates it."""
    invalid = _validate_state(state)
    if invalid or type(participant_name) is not str or not _exact(horizon):
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, invalid or "invalid horizon update")
    if participant_name not in state.recalculate_required:
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, "participant has no invalidated horizon")
    participant = next(item for item in state.participants if item.name == participant_name)
    if participant.progress_common is not None and horizon < participant.progress_common:
        return ReplayEvaluation(ReplayCode.INVARIANT_VIOLATION, state, "safe horizon is behind participant progress")
    updated_participants = tuple(
        replace(participant, horizon_common=horizon) if participant.name == participant_name else participant
        for participant in state.participants
    )
    required = tuple(name for name in state.recalculate_required if name != participant_name)
    return ReplayEvaluation(ReplayCode.OK, replace(state, participants=updated_participants, recalculate_required=required))


def advance_to(state: ReplayState, target: Fraction) -> ReplayEvaluation:
    """Apply accepted inputs in recorded order after all affected horizons are republished."""
    invalid = _validate_state(state)
    if invalid or not _exact(target):
        return ReplayEvaluation(ReplayCode.INVALID_INPUT, state, invalid or "invalid target")
    if state.recalculate_required:
        return ReplayEvaluation(ReplayCode.BLOCKED, state, "participant horizons require recalculation")
    if not state.participants or any(
        participant.progress_common is None
        or participant.horizon_common is None
        or not participant.conversion_valid
        for participant in state.participants
    ):
        return ReplayEvaluation(ReplayCode.BLOCKED, state, "participant progress/horizon incomplete")
    frontier = max(
        [participant.progress_common for participant in state.participants]
        + ([state.watermark] if state.watermark is not None else [])
    )
    if target < frontier:
        return ReplayEvaluation(ReplayCode.LATE_INPUT, state, "advance target behind confirmed frontier")
    if target == frontier:
        if any(obligation <= target for obligation in state.pending_obligations):
            return ReplayEvaluation(ReplayCode.BLOCKED, state, "obligation remains at idempotent frontier")
        return ReplayEvaluation(ReplayCode.OK, state)
    if any(obligation <= target for obligation in state.pending_obligations):
        return ReplayEvaluation(ReplayCode.BLOCKED, state, "advance would cross an unresolved obligation")
    horizon = min(participant.horizon_common for participant in state.participants)
    if target > horizon:
        return ReplayEvaluation(ReplayCode.BLOCKED, state, "target exceeds global safe horizon")
    due = [
        item for item in state.accepted
        if item.event.identity not in state.applied_ids and item.event.at_common <= target
    ]
    effects = state.virtual_effects + tuple((item.event.identity, item.event.payload) for item in due)
    applied = state.applied_ids + tuple(item.event.identity for item in due)
    participants = tuple(replace(participant, progress_common=target) for participant in state.participants)
    return ReplayEvaluation(
        ReplayCode.OK,
        replace(
            state,
            participants=participants,
            watermark=target,
            applied_ids=applied,
            virtual_effects=effects,
        ),
    )


def replay(initial: ReplayState, inputs: tuple[ExternalInput, ...], *, target: Fraction) -> ReplayEvaluation:
    """Replay an ordered input sequence through the same admission and advancement rules."""
    admitted = accept_batch(initial, inputs)
    if admitted.code is not ReplayCode.OK:
        return admitted
    current = admitted.state
    for name in tuple(current.recalculate_required):
        participant = next(item for item in current.participants if item.name == name)
        if participant.horizon_common is None:
            return ReplayEvaluation(ReplayCode.BLOCKED, current, "participant has no replacement safe horizon")
        recalculated = recalculate_horizon(current, name, participant.horizon_common)
        if recalculated.code is not ReplayCode.OK:
            return recalculated
        current = recalculated.state
    return advance_to(current, target)
