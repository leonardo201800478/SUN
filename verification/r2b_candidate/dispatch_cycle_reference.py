"""R2 candidate oracle for causal dispatch, same-instant children and watermark closure.

The DeadlineBook remains the publication ledger while this module models the
pre-watermark dispatch cut separately. It is verification-only.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction
from functools import wraps
from inspect import signature

from chronos_reference import ReferenceState
from deadline_reference import (
    DeadlineBook, DeadlineCode, DeadlineStatus, _compare_phase, _find,
    _validate_book_state, _validate_reference_state, _reference_state_error_code,
    complete_deadline, dispatch_deadline, publish_deadline,
)

EventKey = tuple[str, int]
ParentLink = tuple[str, int, str, int]
EventStateRecord = tuple[str, int, "DispatchEventStatus"]
# action, identity, generation, parent identity, parent generation, token id, token generation,
# relation id, profile, revision and canonical scope/owner descriptor
DispatchRelationShape = tuple[tuple[str, ...], tuple[str, ...], tuple[str, ...]]
DispatchLogEntry = tuple[
    str, str, int, str, int, int, int, str, str, str, DispatchRelationShape | None
]


def _is_dispatch_relation_shape(value: object) -> bool:
    """Validate a canonical scope/owner descriptor captured by an emission receipt."""
    return (
        isinstance(value, tuple)
        and len(value) == 3
        and all(
            isinstance(group, tuple)
            and bool(group)
            and all(isinstance(item, str) and item.strip() for item in group)
            and group == tuple(sorted(set(group)))
            for group in value
        )
    )


def _dispatch_relation_shape(
    relation: DispatchParentChildRelation,
) -> DispatchRelationShape:
    """Return a stable, lossless binding for the relation's scopes and owner sets."""
    return (
        tuple(sorted(relation.scopes)),
        tuple(sorted(relation.parent_owners)),
        tuple(sorted(relation.child_owners)),
    )


class DispatchEventStatus(str, Enum):
    """Logical dispatch state held separately until the watermark is finalized."""
    PENDING = "Pending"
    CLAIMED = "Claimed"
    DISPATCHING = "Dispatching"
    COMPLETED = "Completed"
    CANCELLED = "Cancelled"
    FAILED = "Failed"


class DiagnosticOwnerState(str, Enum):
    """Explicitly distinguish known, unknown and inapplicable owners."""
    KNOWN = "Known"
    UNKNOWN = "Unknown"
    NOT_APPLICABLE = "NotApplicable"


@dataclass(frozen=True)
class DispatchDiagnostic:
    """Typed causal diagnostic; presentation is derived from structured fields."""
    at_common: Fraction
    operation: str
    code: DeadlineCode
    owner: str | None
    owner_state: DiagnosticOwnerState
    event_identity: str | None
    event_generation: int | None
    causal_chain: tuple[EventKey, ...]
    token_id: int | None
    cycle_generation: int | None
    explanation: str

    @property
    def presentation(self) -> str:
        owner = self.owner if self.owner_state is DiagnosticOwnerState.KNOWN else self.owner_state.value
        event = (
            f"{self.event_identity}@{self.event_generation}"
            if self.event_identity is not None else "not-applicable"
        )
        chain = " -> ".join(f"{identity}@{generation}" for identity, generation in self.causal_chain)
        context = f" at={self.at_common}; owner={owner}; event={event}"
        if chain:
            context += f"; causal_chain={chain}"
        if self.token_id is not None:
            context += f"; token={self.token_id}; cycle_generation={self.cycle_generation}"
        return f"{self.operation}/{self.code.value}{context}: {self.explanation}"


@dataclass(frozen=True)
class DispatchToken:
    """Capability bound to profile, parent, local generation and restore epoch."""
    token_id: int
    cycle_generation: int
    parent_identity: str
    parent_generation: int
    at_common: Fraction
    parent_microstep: int
    profile: str
    profile_revision: str
    restore_epoch: int = 0


@dataclass(frozen=True)
class DispatchCycle:
    """Immutable dispatch cut with local history generation and monotonic restore epoch."""
    book: DeadlineBook
    at_common: Fraction
    cycle_generation: int
    next_token_id: int
    root_events: tuple[EventKey, ...]
    event_states: tuple[EventStateRecord, ...]
    parent_links: tuple[ParentLink, ...] = ()
    active_tokens: tuple[DispatchToken, ...] = ()
    dispatch_log: tuple[DispatchLogEntry, ...] = ()
    initial_book: DeadlineBook | None = None
    authorization_state: ReferenceState | None = None
    restore_epoch: int = 0


@dataclass(frozen=True)
class DispatchSnapshot:
    """Immutable checkpoint of publication, ancestry and in-flight dispatch state."""
    cycle: DispatchCycle


@dataclass(frozen=True)
class DispatchEvaluation:
    cycle: DispatchCycle
    code: DeadlineCode
    detail: str = ""
    token: DispatchToken | None = None
    snapshot: DispatchSnapshot | None = None
    diagnostic: DispatchDiagnostic | None = None


def _diagnosed(function):
    """Attach structured causal context to every public dispatch evaluation."""
    @wraps(function)
    def wrapped(*args, **kwargs):
        params = signature(function).bind_partial(*args, **kwargs).arguments
        result = function(*args, **kwargs)
        if not isinstance(result, DispatchEvaluation) or result.diagnostic is not None:
            return result
        cycle = result.cycle
        valid_cycle = isinstance(cycle, DispatchCycle)
        token = params.get("token") or result.token
        if not isinstance(token, DispatchToken):
            token = None
        identity = params.get("identity")
        generation = params.get("generation")
        if token is not None and identity is None:
            identity, generation = token.parent_identity, token.parent_generation
        if (
            valid_cycle and identity is None
            and isinstance(cycle.active_tokens, tuple) and cycle.active_tokens
            and isinstance(cycle.active_tokens[0], DispatchToken)
        ):
            token = cycle.active_tokens[0]
            identity, generation = token.parent_identity, token.parent_generation
        if valid_cycle and identity is None and function.__name__ == "finalize_dispatch_watermark":
            try:
                unresolved = sorted(
                    (key for key, status in _state_map(cycle).items()
                     if status not in (DispatchEventStatus.COMPLETED,
                                       DispatchEventStatus.CANCELLED,
                                       DispatchEventStatus.FAILED))
                )
            except (AttributeError, TypeError, ValueError):
                unresolved = []
            if unresolved:
                identity, generation = unresolved[0]
        event = None
        if (
            valid_cycle and isinstance(identity, str)
            and isinstance(generation, int) and not isinstance(generation, bool)
        ):
            try:
                event = _find(cycle.book, identity, generation)
            except (AttributeError, TypeError):
                event = None
        owner = params.get("owner")
        if not isinstance(owner, str) or not owner.strip():
            owner = event.owner if event is not None else None
        owner_state = (
            DiagnosticOwnerState.KNOWN if owner is not None
            else DiagnosticOwnerState.UNKNOWN if identity is not None
            else DiagnosticOwnerState.NOT_APPLICABLE
        )
        chain = ()
        if (
            valid_cycle and isinstance(identity, str)
            and isinstance(generation, int) and not isinstance(generation, bool)
        ):
            try:
                target = (identity, generation)
                parent_map = _parent_map(cycle)
                reverse_chain = [target]
                current = target
                seen = {current}
                while current in parent_map and parent_map[current] not in seen:
                    current = parent_map[current]
                    reverse_chain.append(current)
                    seen.add(current)
                chain = tuple(reversed(reverse_chain))
            except (AttributeError, TypeError, ValueError):
                chain = ()
        if function.__name__ == "emit_child" and token is not None:
            parent_key = (token.parent_identity, token.parent_generation)
            child_key = (
                (identity, generation)
                if isinstance(identity, str) and isinstance(generation, int)
                and not isinstance(generation, bool) else None
            )
            if child_key is not None and child_key not in chain:
                chain = (parent_key, child_key)
        diagnostic = DispatchDiagnostic(
            at_common=(
                cycle.at_common if valid_cycle and _exact(cycle.at_common)
                else Fraction(0)
            ),
            operation=function.__name__,
            code=result.code,
            owner=owner,
            owner_state=owner_state,
            event_identity=identity if isinstance(identity, str) and identity else None,
            event_generation=generation if isinstance(generation, int) and not isinstance(generation, bool) else None,
            causal_chain=chain,
            token_id=token.token_id if token is not None else None,
            cycle_generation=(
                token.cycle_generation if token is not None
                else cycle.cycle_generation if valid_cycle else None
            ),
            explanation=result.detail,
        )
        return replace(result, diagnostic=diagnostic)
    return wrapped


def _exact(value: object) -> bool:
    """Accept exact integer/rational virtual coordinates, never floats or bools."""
    return isinstance(value, (int, Fraction)) and not isinstance(value, bool)


def _validation_failure(detail: str) -> tuple[DeadlineCode, str]:
    """Preserve causal indeterminacy found while replaying a persisted claim log."""
    marker = "IndeterminateCausalOrder: "
    if detail.startswith(marker):
        return DeadlineCode.INDETERMINATE, detail[len(marker):]
    return DeadlineCode.INVALID_INPUT, detail


def _state_map(cycle: DispatchCycle) -> dict[EventKey, DispatchEventStatus]:
    """Read the independent logical lifecycle ledger."""
    return {
        (identity, generation): status
        for identity, generation, status in cycle.event_states
    }


def _set_event_state(
    cycle: DispatchCycle, key: EventKey, status: DispatchEventStatus
) -> DispatchCycle:
    """Return a cycle with one event-state transition applied atomically."""
    records = [
        (identity, generation, status if (identity, generation) == key else current)
        for identity, generation, current in cycle.event_states
    ]
    return replace(cycle, event_states=tuple(sorted(records, key=lambda item: (item[0], item[1]))))


def _parent_map(cycle: DispatchCycle) -> dict[EventKey, EventKey]:
    """Build child-to-parent ancestry from persisted identity/generation links."""
    return {
        (child_id, child_generation): (parent_id, parent_generation)
        for child_id, child_generation, parent_id, parent_generation
        in cycle.parent_links
    }


def _is_ancestor(cycle: DispatchCycle, ancestor: EventKey, descendant: EventKey) -> bool:
    """Check ancestry only through explicit, generation-exact parent links."""
    parents = _parent_map(cycle)
    current = descendant
    visited: set[EventKey] = set()
    while current in parents:
        if current in visited:
            return False
        visited.add(current)
        current = parents[current]
        if current == ancestor:
            return True
    return False


def _validate_cycle(cycle: object, state: ReferenceState | None = None) -> str | None:
    """Validate the cycle by replaying its persisted dispatch transition log."""
    if not isinstance(cycle, DispatchCycle):
        return "dispatch cycle has an invalid type"
    if not _exact(cycle.at_common):
        return "dispatch cycle instant must be exact"
    if (
        not isinstance(cycle.cycle_generation, int)
        or isinstance(cycle.cycle_generation, bool) or cycle.cycle_generation < 0
        or not isinstance(cycle.next_token_id, int)
        or isinstance(cycle.next_token_id, bool) or cycle.next_token_id < 1
        or not isinstance(cycle.restore_epoch, int)
        or isinstance(cycle.restore_epoch, bool) or cycle.restore_epoch < cycle.cycle_generation
        or not isinstance(cycle.root_events, tuple)
        or not isinstance(cycle.event_states, tuple)
        or not isinstance(cycle.parent_links, tuple)
        or not isinstance(cycle.active_tokens, tuple)
        or not isinstance(cycle.dispatch_log, tuple)
    ):
        return "dispatch cycle generation or collections are invalid"
    book_error = _validate_book_state(cycle.book)
    if book_error is not None:
        return book_error[1]
    if not isinstance(cycle.initial_book, DeadlineBook):
        return "dispatch cycle is missing its immutable initial publication book"
    initial_book_error = _validate_book_state(cycle.initial_book)
    if initial_book_error is not None:
        return "initial dispatch publication book is invalid: " + initial_book_error[1]
    if (
        cycle.initial_book.max_microsteps != cycle.book.max_microsteps
        or cycle.initial_book.pending_cancellations != cycle.book.pending_cancellations
        or cycle.book.watermark_common not in (
            cycle.initial_book.watermark_common, cycle.at_common,
        )
    ):
        return "dispatch book diverged from its initial publication boundary"
    effective_state = state
    if cycle.authorization_state is not None:
        stored_error = _validate_reference_state(cycle.authorization_state)
        if stored_error is not None:
            return "stored dispatch authorization state is invalid: " + stored_error
        if state is not None and state != cycle.authorization_state:
            return "dispatch authorization state changed during the cycle"
        if cycle.authorization_state.watermark_common != cycle.initial_book.watermark_common:
            return "dispatch authorization watermark differs from the initial publication watermark"
        effective_state = cycle.authorization_state
    elif any(
        isinstance(entry, tuple) and len(entry) == 11 and entry[0] == "claim"
        for entry in cycle.dispatch_log
    ):
        return "dispatch cycle with claims is missing its authorization state"
    if effective_state is not None:
        state_error = _validate_reference_state(effective_state)
        if state_error is not None:
            return state_error
        if effective_state.watermark_common != cycle.initial_book.watermark_common:
            return "dispatch reference watermark differs from the initial publication watermark"

    keys = [
        (item.identity, item.generation)
        for item in cycle.book.deadlines if item.at_common == cycle.at_common
    ]
    if len(keys) != len(set(keys)):
        return "same-instant deadline identity/generation is duplicated"
    key_set = set(keys)
    initial_keys = [
        (item.identity, item.generation)
        for item in cycle.initial_book.deadlines
        if item.at_common == cycle.at_common
    ]
    if len(initial_keys) != len(set(initial_keys)):
        return "initial same-instant deadline identity/generation is duplicated"
    initial_key_set = set(initial_keys)

    roots: set[EventKey] = set()
    for key in cycle.root_events:
        if (
            not isinstance(key, tuple) or len(key) != 2
            or not isinstance(key[0], str) or not key[0].strip()
            or not isinstance(key[1], int) or isinstance(key[1], bool)
            or key[1] < 0 or key in roots
        ):
            return "explicit root event descriptor is invalid"
        event = _find(cycle.book, *key)
        if event is None or event.at_common != cycle.at_common:
            return "root event does not belong to this dispatch instant"
        roots.add(key)

    # Reconstruct logical lifecycle and ancestry from the ordered operation log.
    event_by_key = {
        (item.identity, item.generation): item
        for item in cycle.book.deadlines if item.at_common == cycle.at_common
    }
    history_keys: set[EventKey] = set()
    emitted_parents: dict[EventKey, EventKey] = {}
    for entry in cycle.dispatch_log:
        if (
            not isinstance(entry, tuple) or len(entry) != 11
            or not isinstance(entry[0], str)
            or not isinstance(entry[1], str)
            or (not entry[1].strip() and entry[0] not in ("restore", "restore_epoch"))
            or not isinstance(entry[2], int) or isinstance(entry[2], bool) or entry[2] < 0
            or not isinstance(entry[3], str)
            or not isinstance(entry[4], int) or isinstance(entry[4], bool)
            or not isinstance(entry[5], int) or isinstance(entry[5], bool) or entry[5] < 0
            or not isinstance(entry[6], int) or isinstance(entry[6], bool) or entry[6] < 0
            or not isinstance(entry[7], str)
            or not isinstance(entry[8], str)
            or not isinstance(entry[9], str)
            or (entry[10] is not None and not _is_dispatch_relation_shape(entry[10]))
        ):
            return "dispatch transition receipt is malformed"
        action, identity, generation, parent_id, parent_generation, token_id, token_generation, relation_id, relation_profile, relation_revision, relation_shape = entry
        if action == "restore_epoch":
            if (
                identity != "" or generation != 0 or parent_id != ""
                or parent_generation != -1 or token_id != 0
                or token_generation <= 0 or relation_id != ""
                or relation_profile != "" or relation_revision != "" or relation_shape is not None
            ):
                return "dispatch restore-epoch receipt is malformed"
            continue
        if action == "restore":
            if (
                identity != "" or generation != 0 or parent_id != ""
                or parent_generation != -1 or token_id != 0
                or token_generation <= 0 or relation_id != ""
                or relation_profile != "" or relation_revision != "" or relation_shape is not None
            ):
                return "dispatch restore receipt is malformed"
            continue
        key = (identity, generation)
        if key not in key_set:
            return "dispatch transition receipt references an absent event"
        history_keys.add(key)
        if action in ("claim", "begin", "finish", "renew"):
            if (parent_id != "" or parent_generation != -1 or relation_id != ""
                or relation_profile != "" or relation_revision != "" or relation_shape is not None):
                return "non-emission transition contains parent provenance"
        elif action == "emit":
            parent_key = (parent_id, parent_generation)
            if (not relation_id.strip() or not relation_profile.strip()
                or not relation_revision.strip() or relation_shape is None):
                return "IndeterminateCausalOrder: child emission receipt is missing its profile/revision binding"
            if (
                not parent_id.strip() or parent_generation < 0
                or parent_key not in key_set or key == parent_key
                or key in emitted_parents
            ):
                return "child emission receipt has invalid or duplicate ancestry"
            emitted_parents[key] = parent_key
        else:
            return "dispatch transition receipt has an unknown action"

    if roots != initial_key_set:
        return "root event descriptors do not match the immutable initial publication book"
    if (
        set(keys) != initial_key_set | set(emitted_parents)
        or set(emitted_parents) != key_set - initial_key_set
        or initial_key_set & set(emitted_parents)
    ):
        return "every same-instant event must be an initial root or a newly emitted child"
    initial_by_key = {
        (item.identity, item.generation): item
        for item in cycle.initial_book.deadlines
    }
    final_by_key = {
        (item.identity, item.generation): item
        for item in cycle.book.deadlines
    }
    if set(initial_by_key) - set(final_by_key):
        return "dispatch cycle removed a deadline from its initial publication book"
    if set(final_by_key) - set(initial_by_key) != set(emitted_parents):
        return "dispatch cycle contains unlogged publication additions"
    for key, original in initial_by_key.items():
        final_event = final_by_key[key]
        if replace(final_event, status=original.status) != original:
            return "dispatch cycle mutated an existing deadline descriptor"
        if cycle.book.watermark_common == cycle.initial_book.watermark_common:
            if final_event.status is not original.status:
                return "open dispatch cycle changed an existing publication status"
        else:
            expected_status = (
                DeadlineStatus.COMPLETED
                if original.status is DeadlineStatus.SCHEDULED
                and original.at_common <= cycle.at_common
                else original.status
            )
            if final_event.status is not expected_status:
                return "closed dispatch cycle has an invalid reconciled publication status"
    for key in emitted_parents:
        child = final_by_key[key]
        expected_status = (
            DeadlineStatus.SCHEDULED
            if cycle.book.watermark_common == cycle.initial_book.watermark_common
            else DeadlineStatus.COMPLETED
        )
        if child.status is not expected_status:
            return "emitted child publication status does not match watermark state"
    for link in cycle.parent_links:
        if (
            not isinstance(link, tuple) or len(link) != 4
            or not isinstance(link[0], str) or not link[0].strip()
            or not isinstance(link[1], int) or isinstance(link[1], bool) or link[1] < 0
            or not isinstance(link[2], str) or not link[2].strip()
            or not isinstance(link[3], int) or isinstance(link[3], bool) or link[3] < 0
        ):
            return "parent provenance descriptor is malformed"
    if set(cycle.parent_links) != {
        (child[0], child[1], parent[0], parent[1])
        for child, parent in emitted_parents.items()
    } or len(cycle.parent_links) != len(emitted_parents):
        return "parent links do not match token-backed child emission receipts"

    for child, parent in emitted_parents.items():
        child_event, parent_event = event_by_key[child], event_by_key[parent]
        if (
            child_event.at_common != cycle.at_common
            or parent_event.at_common != cycle.at_common
            or child_event.microstep != parent_event.microstep + 1
        ):
            return "child/parent generation, instant or microstep relation is invalid"

    for child in emitted_parents:
        current, seen = child, set()
        while current in emitted_parents:
            if current in seen:
                return "causal parent graph contains a cycle"
            seen.add(current)
            current = emitted_parents[current]

    # A finalized publication book has COMPLETED statuses. Replay starts those
    # events at PENDING only when the log proves they were dispatched in this cut.
    states: dict[EventKey, DispatchEventStatus] = {}
    for key, event in event_by_key.items():
        if event.status is DeadlineStatus.SCHEDULED:
            states[key] = DispatchEventStatus.PENDING
        elif event.status is DeadlineStatus.COMPLETED:
            states[key] = (
                DispatchEventStatus.PENDING if key in history_keys
                else DispatchEventStatus.COMPLETED
            )
        elif event.status is DeadlineStatus.CANCELLED:
            states[key] = DispatchEventStatus.CANCELLED
        elif event.status is DeadlineStatus.FAILED:
            states[key] = DispatchEventStatus.FAILED
        else:
            return "deadline publication status cannot enter this dispatch cycle"

    active: dict[int, tuple[EventKey, int, int]] = {}
    used_token_ids: set[int] = set()
    replay_next_token_id = 1
    replayed_book = cycle.initial_book
    replay_generation = 0
    replay_restore_epoch = 0
    pending_restore_marker = False
    pending_renewals: set[int] = set()
    for entry in cycle.dispatch_log:
        action, identity, generation, parent_id, parent_generation, token_id, token_generation, relation_id, relation_profile, relation_revision, relation_shape = entry
        if action == "restore_epoch":
            if (
                pending_renewals or pending_restore_marker
                or token_generation <= replay_restore_epoch
            ):
                return "restore epoch must advance monotonically outside a renewal batch"
            replay_restore_epoch = token_generation
            pending_restore_marker = True
            continue
        if pending_restore_marker and action != "restore":
            return "restore epoch receipt must be immediately followed by restore receipt"
        if action == "restore":
            if not pending_restore_marker:
                return "restore receipt is missing its restore-epoch provenance"
            pending_restore_marker = False
            if pending_renewals:
                return "restore receipt interleaves with an unfinished token-renewal batch"
            if (
                identity != "" or generation != 0 or parent_id != ""
                or parent_generation != -1 or token_id != 0
                or token_generation != replay_generation + 1
                or relation_id != ""
            ):
                return "dispatch restore receipt does not advance exactly one generation"
            replay_generation = token_generation
            pending_renewals = set(active)
            continue
        if pending_renewals and action != "renew":
            return "restore receipt must renew all active tokens before another dispatch operation"
        key = (identity, generation)
        event = event_by_key[key]
        current = states[key]
        if action == "claim":
            if (
                token_id != 0 or token_generation != replay_generation
                or current is not DispatchEventStatus.PENDING
            ):
                return "claim receipt does not follow a pending event in the current generation"
            if effective_state is not None:
                authorization_error = _claim_authorization_error(
                    cycle, states, key, effective_state
                )
                if authorization_error is not None:
                    return authorization_error
            if event.status not in (DeadlineStatus.SCHEDULED, DeadlineStatus.COMPLETED):
                return "claim receipt conflicts with publication lifecycle"
            states[key] = DispatchEventStatus.CLAIMED
        elif action == "begin":
            if token_id != replay_next_token_id:
                return "begin receipt token identity is not sequential"
            if (
                token_id in used_token_ids
                or token_generation != replay_generation
                or current is not DispatchEventStatus.CLAIMED
            ):
                return "begin receipt does not follow a unique logical claim"
            used_token_ids.add(token_id)
            replay_next_token_id += 1
            active[token_id] = (key, event.microstep, token_generation, replay_restore_epoch)
            states[key] = DispatchEventStatus.DISPATCHING
        elif action == "emit":
            parent_key = (parent_id, parent_generation)
            parent = event_by_key[parent_key]
            context = active.get(token_id)
            if (
                token_id <= 0 or context is None
                or context[0] != parent_key
                or context[1] != parent.microstep
                or context[2] != token_generation
                or context[3] != replay_restore_epoch
                or token_generation != replay_generation
                or states[parent_key] is not DispatchEventStatus.DISPATCHING
                or current is not DispatchEventStatus.PENDING
                or event.microstep != parent.microstep + 1
            ):
                return "child emission lacks a matching active parent dispatch token"
            if effective_state is not None:
                if any((
                    event.phase_order is not None,
                    event.phase_evidence is not None,
                    event.phase_relation_id is not None,
                    event.phase_profile is not None,
                    event.phase_profile_revision is not None,
                )):
                    return "emitted child contains phase metadata not admitted by emit_child"
                published = publish_deadline(
                    replayed_book, effective_state, owner=event.owner,
                    identity=event.identity, generation=event.generation,
                    at_common=event.at_common, effect_id=event.effect_id,
                    microstep=True, microstep_level=event.microstep,
                    commutative=event.commutative,
                )
                if published.code is not DeadlineCode.ACCEPTED:
                    return "child emission receipt cannot be replayed through publication: " + published.detail
                replayed_event = _find(
                    published.book, event.identity, event.generation
                )
                if replayed_event != replace(event, status=DeadlineStatus.SCHEDULED):
                    return "child emission descriptor differs from replayed publication"
                replayed_book = published.book
        elif action == "renew":
            context = active.get(token_id)
            if (
                token_id <= 0 or context is None
                or token_id not in pending_renewals
                or context[0] != key
                or context[3] >= replay_restore_epoch
                or token_generation != replay_generation
                or token_generation != context[2] + 1
            ):
                return "token renewal does not follow an active pre-restore context"
            pending_renewals.remove(token_id)
            active[token_id] = (context[0], context[1], token_generation, replay_restore_epoch)
        elif action == "finish":
            context = active.get(token_id)
            if (
                token_id <= 0 or context is None
                or context[0] != key or context[2] != token_generation
                or context[3] != replay_restore_epoch
                or token_generation != replay_generation
                or current is not DispatchEventStatus.DISPATCHING
            ):
                return "finish receipt does not consume the active parent token"
            del active[token_id]
            states[key] = DispatchEventStatus.COMPLETED

    recorded_states: dict[EventKey, DispatchEventStatus] = {}
    for record in cycle.event_states:
        if (
            not isinstance(record, tuple) or len(record) != 3
            or not isinstance(record[0], str) or not record[0].strip()
            or not isinstance(record[1], int) or isinstance(record[1], bool) or record[1] < 0
            or not isinstance(record[2], DispatchEventStatus)
        ):
            return "dispatch lifecycle record is invalid"
        key = (record[0], record[1])
        if key in recorded_states or key not in key_set:
            return "dispatch lifecycle identity/generation is missing or duplicated"
        recorded_states[key] = record[2]
    if recorded_states != states:
        return "dispatch lifecycle does not match replayed transition receipts"
    if cycle.book.watermark_common != cycle.initial_book.watermark_common and any(
        status not in (
            DispatchEventStatus.COMPLETED,
            DispatchEventStatus.CANCELLED,
            DispatchEventStatus.FAILED,
        )
        for status in states.values()
    ):
        return "closed dispatch cycle contains unresolved causal obligations"

    tokens_by_id: dict[int, DispatchToken] = {}
    for token in cycle.active_tokens:
        if (
            not isinstance(token, DispatchToken)
            or not isinstance(token.token_id, int) or isinstance(token.token_id, bool)
            or token.token_id <= 0 or token.token_id >= cycle.next_token_id
            or token.token_id in tokens_by_id
            or not isinstance(token.cycle_generation, int)
            or isinstance(token.cycle_generation, bool)
            or token.cycle_generation < 0
            or token.cycle_generation != cycle.cycle_generation
            or not isinstance(token.restore_epoch, int)
            or isinstance(token.restore_epoch, bool)
            or token.restore_epoch != cycle.restore_epoch
            or not isinstance(token.parent_identity, str) or not token.parent_identity.strip()
            or not isinstance(token.parent_generation, int)
            or isinstance(token.parent_generation, bool) or token.parent_generation < 0
            or not _exact(token.at_common)
            or token.at_common != cycle.at_common
            or not isinstance(token.parent_microstep, int)
            or isinstance(token.parent_microstep, bool) or token.parent_microstep < 0
            or not isinstance(token.profile, str) or not token.profile.strip()
            or not isinstance(token.profile_revision, str) or not token.profile_revision.strip()
            or effective_state is None
            or token.profile != effective_state.profile
            or token.profile_revision != effective_state.profile_revision
        ):
            return "active dispatch token descriptor is invalid, stale or bound to another profile revision"
        tokens_by_id[token.token_id] = token

    if cycle.next_token_id != replay_next_token_id:
        return "next token identity does not match sequential begin-dispatch history"
    if set(tokens_by_id) != set(active):
        return "active dispatch tokens do not match the replayed transition log"
    for token_id, (key, microstep, _begin_generation, _begin_restore_epoch) in active.items():
        token = tokens_by_id[token_id]
        if (
            (token.parent_identity, token.parent_generation) != key
            or token.parent_microstep != microstep
            or _begin_generation != cycle.cycle_generation
            or _begin_restore_epoch != cycle.restore_epoch
            or _find(cycle.book, *key) is None
        ):
            return "active dispatch token does not match its replayed parent context"
    if any(token_id >= cycle.next_token_id for token_id in active):
        return "next token identity does not exceed every active token"
    if pending_restore_marker:
        return "restore epoch receipt is missing its restore receipt"
    if pending_renewals:
        return "restore receipt omitted one or more active-token renewals"
    if replay_generation != cycle.cycle_generation:
        return "dispatch cycle generation does not match replayed restore history"
    if replay_restore_epoch != cycle.restore_epoch:
        return "dispatch restore epoch does not match replayed restore-epoch receipts"
    if effective_state is not None:
        if cycle.book.watermark_common == cycle.initial_book.watermark_common:
            expected_book = replayed_book
        else:
            expected_book = replace(
                replayed_book,
                deadlines=tuple(
                    replace(item, status=DeadlineStatus.COMPLETED)
                    if item.status is DeadlineStatus.SCHEDULED
                    and item.at_common <= cycle.at_common else item
                    for item in replayed_book.deadlines
                ),
                watermark_common=cycle.at_common,
            )
        if expected_book != cycle.book:
            return "publication book does not match replayed root/child operations"
    return None

def _key_exists(book: DeadlineBook, key: EventKey) -> bool:
    """Check whether an identity/generation pair exists in the publication book."""
    return _find(book, key[0], key[1]) is not None


@_diagnosed
def new_dispatch_cycle(book: DeadlineBook, *, at_common: Fraction) -> DispatchEvaluation:
    """Create a cycle and explicitly classify every event at its instant as a root."""
    book_error = _validate_book_state(book)
    if book_error is not None:
        return DispatchEvaluation(DispatchCycle(book, Fraction(0), 0, 1, (), ()),
                                  book_error[0], book_error[1])
    if not _exact(at_common):
        return DispatchEvaluation(DispatchCycle(book, Fraction(0), 0, 1, (), ()),
                                  DeadlineCode.INVALID_INPUT, "dispatch instant must be exact")
    if book.watermark_common is not None and at_common <= book.watermark_common:
        return DispatchEvaluation(
            DispatchCycle(book, Fraction(at_common), 0, 1, (), ()),
            DeadlineCode.LATE_INPUT, "dispatch instant is at or behind the closed watermark",
        )
    earlier_open = [
        item for item in book.deadlines
        if item.at_common < at_common and item.status not in (
            DeadlineStatus.COMPLETED, DeadlineStatus.CANCELLED, DeadlineStatus.FAILED,
        )
    ]
    if earlier_open:
        return DispatchEvaluation(
            DispatchCycle(book, Fraction(at_common), 0, 1, (), ()),
            DeadlineCode.BLOCKED, "earlier deadline obligations must be resolved before this cycle",
        )
    roots = tuple(sorted(
        (item.identity, item.generation)
        for item in book.deadlines if item.at_common == at_common
    ))
    states = []
    for key in roots:
        item = _find(book, *key)
        if item.status is DeadlineStatus.SCHEDULED:
            status = DispatchEventStatus.PENDING
        elif item.status is DeadlineStatus.COMPLETED:
            status = DispatchEventStatus.COMPLETED
        elif item.status is DeadlineStatus.CANCELLED:
            status = DispatchEventStatus.CANCELLED
        elif item.status is DeadlineStatus.FAILED:
            status = DispatchEventStatus.FAILED
        else:
            return DispatchEvaluation(
                DispatchCycle(book, Fraction(at_common), 0, 1, roots, ()),
                DeadlineCode.INVALID_INPUT, "deadline lifecycle cannot enter a new open dispatch cycle",
            )
        states.append((key[0], key[1], status))
    cycle = DispatchCycle(
        book, Fraction(at_common), 0, 1, roots, tuple(states),
        initial_book=book,
    )
    return DispatchEvaluation(cycle, DeadlineCode.ACCEPTED,
                              "dispatch cycle created with explicit roots")


def _parent_child_protocol_error(
    cycle: DispatchCycle, left, right, state: ReferenceState
):
    """Authenticate each ancestry edge against its token-backed emit log and profile."""
    left_key = (left.identity, left.generation)
    right_key = (right.identity, right.generation)
    if _is_ancestor(cycle, left_key, right_key):
        ancestor, descendant = left_key, right_key
    elif _is_ancestor(cycle, right_key, left_key):
        ancestor, descendant = right_key, left_key
    else:
        return None
    parents = _parent_map(cycle)
    current = descendant
    while current != ancestor:
        parent_key = parents.get(current)
        if parent_key is None:
            return (DeadlineCode.INDETERMINATE, "ancestry chain is incomplete")
        emission = next((
            entry for entry in cycle.dispatch_log
            if entry[0] == "emit" and (entry[1], entry[2]) == current
        ), None)
        if (
            emission is None or not emission[7].strip()
            or (emission[3], emission[4]) != parent_key
        ):
            return (
                DeadlineCode.INDETERMINATE,
                "ancestry edge lacks a profile-owned token-backed emission receipt",
            )
        parent_event = _find(cycle.book, *parent_key)
        child_event = _find(cycle.book, *current)
        if parent_event is None or child_event is None:
            return (DeadlineCode.INVALID_INPUT, "receipt ancestry event is missing")
        applicable_relations = [
            item for item in state.dispatch_parent_child_relations
            if "deadline_watermark_group" in item.scopes
            and parent_event.owner in item.parent_owners
            and child_event.owner in item.child_owners
        ]
        if len(applicable_relations) != 1:
            return (
                DeadlineCode.INDETERMINATE,
                "ancestry receipt requires exactly one applicable profile-owned parent/child declaration",
            )
        relation = applicable_relations[0]
        if relation.relation_id != emission[7]:
            return (
                DeadlineCode.INDETERMINATE,
                "ancestry receipt does not identify the unique applicable parent/child declaration",
            )
        if relation.profile != state.profile or relation.profile_revision != state.profile_revision:
            return (
                DeadlineCode.INVALID_INPUT,
                "dispatch parent/child declaration belongs to another profile revision",
            )
        if relation.profile != emission[8] or relation.profile_revision != emission[9]:
            return (
                DeadlineCode.INDETERMINATE,
                "ancestry receipt profile/revision differs from its recorded emission binding",
            )
        if _dispatch_relation_shape(relation) != emission[10]:
            return (
                DeadlineCode.INDETERMINATE,
                "ancestry receipt relation descriptor differs from its recorded scope/owner binding",
            )
        current = parent_key
    return None


def _pair_order_error(cycle: DispatchCycle, left, right, state: ReferenceState):
    """Require authenticated ancestry, commutativity, or profile-owned phase order."""
    left_key, right_key = (left.identity, left.generation), (right.identity, right.generation)
    if _is_ancestor(cycle, left_key, right_key) or _is_ancestor(cycle, right_key, left_key):
        return _parent_child_protocol_error(cycle, left, right, state)
    if left.commutative and right.commutative:
        return None
    precedes, code, detail = _compare_phase(
        state,
        left_relation_id=left.phase_relation_id, left_order=left.phase_order,
        left_evidence=left.phase_evidence, left_profile=left.phase_profile,
        left_profile_revision=left.phase_profile_revision,
        right_relation_id=right.phase_relation_id, right_order=right.phase_order,
        right_evidence=right.phase_evidence, right_profile=right.phase_profile,
        right_profile_revision=right.phase_profile_revision,
        scope="deadline_watermark_group",
    )
    if code is not None:
        return code, detail
    if precedes is None:
        return DeadlineCode.INDETERMINATE, detail
    return None


def _claim_authorization_error(
    cycle: DispatchCycle,
    states: dict[EventKey, DispatchEventStatus],
    key: EventKey,
    state: ReferenceState,
) -> str | None:
    """Recheck every claim's causal and profile-order preconditions during replay."""
    deadline = _find(cycle.book, *key)
    if deadline is None:
        return "claim receipt references an absent deadline"
    for other in cycle.book.deadlines:
        other_key = (other.identity, other.generation)
        if (
            other_key == key or other.at_common != cycle.at_common
            or other.status in (DeadlineStatus.CANCELLED, DeadlineStatus.FAILED)
        ):
            continue
        pair_error = _pair_order_error(cycle, other, deadline, state)
        if pair_error is not None:
            detail = "claim receipt bypasses causal/profile ordering: " + pair_error[1]
            if (
                pair_error[0] is DeadlineCode.INDETERMINATE
                and (
                    _is_ancestor(cycle, other_key, key)
                    or _is_ancestor(cycle, key, other_key)
                )
            ):
                return "IndeterminateCausalOrder: " + detail
            return detail
        other_state = states.get(other_key)
        if _is_ancestor(cycle, other_key, key):
            if other_state is not DispatchEventStatus.COMPLETED:
                return "claim receipt precedes completion of its causal parent"
        elif _is_ancestor(cycle, key, other_key):
            if other_state is DispatchEventStatus.COMPLETED:
                return "claim receipt follows completion of its causal child"
        else:
            precedes, code, detail = _compare_phase(
                state,
                left_relation_id=other.phase_relation_id, left_order=other.phase_order,
                left_evidence=other.phase_evidence, left_profile=other.phase_profile,
                left_profile_revision=other.phase_profile_revision,
                right_relation_id=deadline.phase_relation_id, right_order=deadline.phase_order,
                right_evidence=deadline.phase_evidence, right_profile=deadline.phase_profile,
                right_profile_revision=deadline.phase_profile_revision,
                scope="deadline_watermark_group",
            )
            if code is DeadlineCode.INVALID_INPUT:
                return "claim receipt has invalid profile-order evidence: " + detail
            if code is not None or precedes is None:
                if other.commutative and deadline.commutative:
                    continue
                return "claim receipt has indeterminate independent-event order: " + detail
            if precedes and other_state is not DispatchEventStatus.COMPLETED:
                return "claim receipt precedes an unfinished profile-ordered event"
            if not precedes and other_state is DispatchEventStatus.COMPLETED:
                return "claim receipt follows a completed profile-ordered successor"
    return None


@_diagnosed
def claim_dispatch_event(
    cycle: DispatchCycle, state: ReferenceState, *, identity: str, generation: int
) -> DispatchEvaluation:
    """Claim one event in the separate ledger while the global watermark stays open."""
    invalid = _validate_cycle(cycle, state)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(cycle, code, detail)
    book_error = _validate_book_state(cycle.book, state)
    if book_error is not None:
        return DispatchEvaluation(cycle, book_error[0], book_error[1])
    state_error = _validate_reference_state(state)
    if state_error is not None:
        return DispatchEvaluation(cycle, _reference_state_error_code(state_error), state_error)
    if (
        not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool) or generation < 0
    ):
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, "invalid claim identity or generation")
    key = (identity, generation)
    deadline = _find(cycle.book, *key)
    if deadline is None:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "unknown deadline generation")
    if deadline.at_common != cycle.at_common:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, "claim target is outside this cycle")
    if _state_map(cycle).get(key) is not DispatchEventStatus.PENDING:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "event is not pending in the dispatch ledger")
    for other in cycle.book.deadlines:
        other_key = (other.identity, other.generation)
        if (
            other_key == key or other.at_common != cycle.at_common
            or other.status in (DeadlineStatus.CANCELLED, DeadlineStatus.FAILED)
        ):
            continue
        pair_error = _pair_order_error(cycle, other, deadline, state)
        if pair_error is not None:
            return DispatchEvaluation(cycle, pair_error[0], pair_error[1])
        states = _state_map(cycle)
        if _is_ancestor(cycle, other_key, key):
            if states.get(other_key) is not DispatchEventStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                          "causal parent must finish before its child is claimed")
        elif _is_ancestor(cycle, key, other_key):
            if states.get(other_key) is DispatchEventStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.INVARIANT_VIOLATION,
                                          "child completed before its causal parent")
        else:
            precedes, code, detail = _compare_phase(
                state,
                left_relation_id=other.phase_relation_id, left_order=other.phase_order,
                left_evidence=other.phase_evidence, left_profile=other.phase_profile,
                left_profile_revision=other.phase_profile_revision,
                right_relation_id=deadline.phase_relation_id, right_order=deadline.phase_order,
                right_evidence=deadline.phase_evidence, right_profile=deadline.phase_profile,
                right_profile_revision=deadline.phase_profile_revision,
                scope="deadline_watermark_group",
            )
            if code is DeadlineCode.INVALID_INPUT:
                return DispatchEvaluation(cycle, code, detail)
            if code is not None or precedes is None:
                if other.commutative and deadline.commutative:
                    continue
                return DispatchEvaluation(cycle, DeadlineCode.INDETERMINATE, detail)
            other_state = states.get(other_key)
            if precedes and other_state is not DispatchEventStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                          "profile-ordered predecessor has not completed")
            if not precedes and other_state is DispatchEventStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.INVARIANT_VIOLATION,
                                          "profile-ordered successor completed before its predecessor")
    updated = _set_event_state(cycle, key, DispatchEventStatus.CLAIMED)
    updated = replace(
        updated,
        authorization_state=state,
        dispatch_log=updated.dispatch_log + ((
            "claim", identity, generation, "", -1, 0, cycle.cycle_generation, "", "", "", None,
        ),),
    )
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED,
                              "logical claim recorded; DeadlineBook and watermark remain open")


@_diagnosed
def begin_dispatch(cycle: DispatchCycle, *, identity: str, generation: int) -> DispatchEvaluation:
    """Open a dispatch context only for an event claimed in the logical ledger."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(cycle, code, detail)
    if (
        not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
    ):
        return DispatchEvaluation(
            cycle, DeadlineCode.INVALID_INPUT, "invalid dispatch identity or generation"
        )
    key = (identity, generation)
    parent = _find(cycle.book, *key)
    if parent is None:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch parent generation does not exist")
    if _state_map(cycle).get(key) is not DispatchEventStatus.CLAIMED:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch parent is not logically claimed")
    if any((item.parent_identity, item.parent_generation) == key for item in cycle.active_tokens):
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED, "parent already has an active dispatch context")
    authorization = cycle.authorization_state
    if not isinstance(authorization, ReferenceState):
        return DispatchEvaluation(
            cycle, DeadlineCode.INVALID_INPUT,
            "dispatch token requires the persisted profile authorization state",
        )
    token = DispatchToken(
        cycle.next_token_id, cycle.cycle_generation, identity, generation,
        cycle.at_common, parent.microstep,
        authorization.profile, authorization.profile_revision,
        cycle.restore_epoch,
    )
    updated = _set_event_state(cycle, key, DispatchEventStatus.DISPATCHING)
    updated = replace(
        updated, next_token_id=cycle.next_token_id + 1,
        active_tokens=updated.active_tokens + (token,),
        dispatch_log=updated.dispatch_log + ((
            "begin", identity, generation, "", -1,
            token.token_id, token.cycle_generation, "", "", "", None,
        ),),
    )
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED, "dispatch context opened", token=token)


def active_dispatch_token(
    cycle: DispatchCycle, *, identity: str, generation: int
) -> DispatchToken | None:
    """Return the current capability for a parent after snapshot restoration."""
    if (
        not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool)
        or generation < 0
    ):
        return None
    return next((item for item in cycle.active_tokens
                 if (item.parent_identity, item.parent_generation) == (identity, generation)), None)

def _is_active_token(cycle: DispatchCycle, token: object) -> bool:
    """Match a supplied capability only after rejecting bool/int equality aliases."""
    if (
        not isinstance(token, DispatchToken)
        or not isinstance(token.token_id, int) or isinstance(token.token_id, bool)
        or token.token_id <= 0
        or not isinstance(token.cycle_generation, int)
        or isinstance(token.cycle_generation, bool) or token.cycle_generation < 0
        or not isinstance(token.restore_epoch, int)
        or isinstance(token.restore_epoch, bool) or token.restore_epoch < 0
        or not isinstance(token.parent_identity, str) or not token.parent_identity.strip()
        or not isinstance(token.parent_generation, int)
        or isinstance(token.parent_generation, bool) or token.parent_generation < 0
        or not _exact(token.at_common)
        or not isinstance(token.parent_microstep, int)
        or isinstance(token.parent_microstep, bool) or token.parent_microstep < 0
        or not isinstance(token.profile, str) or not token.profile.strip()
        or not isinstance(token.profile_revision, str) or not token.profile_revision.strip()
    ):
        return False
    return any(
        active.token_id == token.token_id
        and active.cycle_generation == token.cycle_generation
        and active.restore_epoch == token.restore_epoch
        and active.parent_identity == token.parent_identity
        and active.parent_generation == token.parent_generation
        and active.at_common == token.at_common
        and active.parent_microstep == token.parent_microstep
        and active.profile == token.profile
        and active.profile_revision == token.profile_revision
        for active in cycle.active_tokens
    )


@_diagnosed
def emit_child(
    cycle: DispatchCycle, token: DispatchToken, state: ReferenceState, *,
    owner: str, identity: str, generation: int, effect_id: str,
    commutative: bool = False,
) -> DispatchEvaluation:
    """Publish a child at parent.microstep+1 only inside its active dispatch context."""
    invalid = _validate_cycle(cycle, state)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(cycle, code, detail)
    book_error = _validate_book_state(cycle.book, state)
    if book_error is not None:
        return DispatchEvaluation(cycle, book_error[0], book_error[1])
    if not _is_active_token(cycle, token):
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED,
                                  "dispatch token is absent, malformed, reused or belongs to an old restore generation")
    if (
        not isinstance(owner, str) or not owner.strip()
        or not isinstance(identity, str) or not identity.strip()
        or not isinstance(generation, int) or isinstance(generation, bool) or generation < 0
        or not isinstance(effect_id, str) or not effect_id.strip()
        or not isinstance(commutative, bool)
    ):
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, "invalid child deadline descriptor")
    parent_key = (token.parent_identity, token.parent_generation)
    parent = _find(cycle.book, *parent_key)
    if (
        token.cycle_generation != cycle.cycle_generation
        or token.at_common != cycle.at_common
        or parent is None or _state_map(cycle).get(parent_key) is not DispatchEventStatus.DISPATCHING
        or parent.microstep != token.parent_microstep
    ):
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch token parent or generation is stale")
    child_microstep = parent.microstep + 1
    if child_microstep > cycle.book.max_microsteps:
        return DispatchEvaluation(cycle, DeadlineCode.RESOURCE_EXHAUSTED,
                                  "child exceeds the finite microstep limit")
    applicable_relations = [
        relation for relation in state.dispatch_parent_child_relations
        if "deadline_watermark_group" in relation.scopes
        and parent.owner in relation.parent_owners
        and owner in relation.child_owners
    ]
    if len(applicable_relations) != 1:
        return DispatchEvaluation(
            cycle, DeadlineCode.INDETERMINATE,
            "child emission requires exactly one applicable profile-owned parent/child declaration",
        )
    relation = applicable_relations[0]
    published = publish_deadline(
        cycle.book, state, owner=owner, identity=identity, generation=generation,
        at_common=cycle.at_common, effect_id=effect_id, microstep=True,
        microstep_level=child_microstep, commutative=commutative,
    )
    if published.code is not DeadlineCode.ACCEPTED:
        return DispatchEvaluation(cycle, published.code, published.detail)
    link: ParentLink = (identity, generation, token.parent_identity, token.parent_generation)
    next_cycle = replace(
        cycle, book=published.book,
        event_states=tuple(sorted(
            cycle.event_states + ((identity, generation, DispatchEventStatus.PENDING),),
            key=lambda item: (item[0], item[1]),
        )),
        parent_links=tuple(sorted(cycle.parent_links + (link,))),
        dispatch_log=cycle.dispatch_log + ((
            "emit", identity, generation, token.parent_identity,
            token.parent_generation, token.token_id, token.cycle_generation,
            relation.relation_id, relation.profile, relation.profile_revision,
            _dispatch_relation_shape(relation),
        ),),
    )
    return DispatchEvaluation(next_cycle, DeadlineCode.ACCEPTED,
                              "same-instant child admitted with persisted parent provenance")


@_diagnosed
def finish_dispatch(cycle: DispatchCycle, token: DispatchToken) -> DispatchEvaluation:
    """Complete the logical parent dispatch and consume its active token exactly once."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(cycle, code, detail)
    if not _is_active_token(cycle, token):
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED,
                                  "dispatch token is absent, malformed, already consumed or stale")
    key = (token.parent_identity, token.parent_generation)
    if _state_map(cycle).get(key) is not DispatchEventStatus.DISPATCHING:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "parent is not dispatching")
    updated = _set_event_state(cycle, key, DispatchEventStatus.COMPLETED)
    updated = replace(
        updated,
        active_tokens=tuple(item for item in updated.active_tokens if item != token),
        dispatch_log=updated.dispatch_log + ((
            "finish", token.parent_identity, token.parent_generation, "", -1,
            token.token_id, token.cycle_generation, "", "", "", None,
        ),),
    )
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED,
                              "logical dispatch completed; publication book remains unclaimed until W closes")


@_diagnosed
def finalize_dispatch_watermark(
    cycle: DispatchCycle, state: ReferenceState, *, target_common: Fraction
) -> DispatchEvaluation:
    """Close W only after the entire same-instant causal set is logically resolved."""
    invalid = _validate_cycle(cycle, state)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(cycle, code, detail)
    if not _exact(target_common) or target_common != cycle.at_common:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT,
                                  "this dispatch-cycle finalizer closes exactly its represented instant")
    if cycle.active_tokens:
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                  "watermark cannot close while a dispatch context is active")
    states = _state_map(cycle)
    if any(status not in (
        DispatchEventStatus.COMPLETED, DispatchEventStatus.CANCELLED, DispatchEventStatus.FAILED,
    ) for status in states.values()):
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                  "watermark cannot close with unresolved causal obligations")
    earlier_open = [
        item for item in cycle.book.deadlines
        if item.at_common < target_common and item.status not in (
            DeadlineStatus.COMPLETED, DeadlineStatus.CANCELLED, DeadlineStatus.FAILED,
        )
    ]
    if earlier_open:
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                  "earlier deadline obligations remain unresolved")
    book_error = _validate_book_state(cycle.book, state)
    if book_error is not None:
        return DispatchEvaluation(cycle, book_error[0], book_error[1])
    state_error = _validate_reference_state(state)
    if state_error is not None:
        return DispatchEvaluation(cycle, _reference_state_error_code(state_error), state_error)
    if state.watermark_common != cycle.book.watermark_common:
        return DispatchEvaluation(cycle, DeadlineCode.INDETERMINATE,
                                  "reference and deadline watermarks disagree")
    if (
        cycle.book.watermark_common is not None
        and target_common < cycle.book.watermark_common
    ):
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT,
                                  "watermark cannot regress")
    for request in cycle.book.pending_cancellations:
        deadline = _find(cycle.book, request.identity, request.generation)
        if deadline is not None and deadline.at_common <= target_common:
            return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                      "admitted cancellation must be arbitrated before W closes")
    due = [
        item for item in cycle.book.deadlines
        if item.status is DeadlineStatus.SCHEDULED and item.at_common <= target_common
    ]
    due_keys = {(item.identity, item.generation) for item in due}
    if any(states.get(key) is not DispatchEventStatus.COMPLETED for key in due_keys):
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                  "every due publication must complete in the causal dispatch ledger")
    # Do not delegate ordering to DeadlineBook's legacy microstep sorter here:
    # claim_dispatch_event already validated ancestry/profile order pairwise.
    # Commit the closed cut and all claims as one immutable value.
    book = replace(
        cycle.book,
        deadlines=tuple(
            replace(item, status=DeadlineStatus.CLAIMED)
            if (item.identity, item.generation) in due_keys else item
            for item in cycle.book.deadlines
        ),
        watermark_common=Fraction(target_common),
    )
    book_error = _validate_book_state(book)
    if book_error is not None:
        return DispatchEvaluation(cycle, book_error[0], book_error[1])
    # This is bookkeeping reconciliation after logical dispatch is complete;
    # identity order here does not assert causal or physical precedence.
    ordered_keys = sorted(due_keys, key=lambda key: (key[0], key[1]))
    for key in ordered_keys:
        dispatched = dispatch_deadline(book, identity=key[0], generation=key[1])
        if dispatched.code is not DeadlineCode.ACCEPTED:
            return DispatchEvaluation(cycle, dispatched.code, dispatched.detail)
        completed = complete_deadline(dispatched.book, identity=key[0], generation=key[1])
        if completed.code is not DeadlineCode.ACCEPTED:
            return DispatchEvaluation(cycle, completed.code, completed.detail)
        book = completed.book
    return DispatchEvaluation(replace(cycle, book=book), DeadlineCode.ACCEPTED,
                              "watermark and completed deadline lifecycle committed atomically")


@_diagnosed
def snapshot_dispatch_cycle(cycle: DispatchCycle) -> DispatchEvaluation:
    """Capture publication book, event lifecycle, ancestry and active token atomically."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(cycle, code, detail)
    return DispatchEvaluation(cycle, DeadlineCode.ACCEPTED, "dispatch cycle snapshot captured",
                              snapshot=DispatchSnapshot(cycle))


@_diagnosed
def restore_dispatch_cycle(
    snapshot: DispatchSnapshot, *, active_cycle: DispatchCycle
) -> DispatchEvaluation:
    """Restore an older cut while fencing tokens against the active cycle epoch."""
    if not isinstance(active_cycle, DispatchCycle):
        return DispatchEvaluation(active_cycle, DeadlineCode.INVALID_INPUT, "active dispatch cycle has an invalid type")
    if not isinstance(snapshot, DispatchSnapshot):
        return DispatchEvaluation(active_cycle, DeadlineCode.INVALID_INPUT, "dispatch snapshot has an invalid type")
    invalid = _validate_cycle(snapshot.cycle)
    if invalid is not None:
        code, detail = _validation_failure(invalid)
        return DispatchEvaluation(active_cycle, code, detail)
    active_invalid = _validate_cycle(active_cycle)
    if active_invalid is not None:
        code, detail = _validation_failure(active_invalid)
        return DispatchEvaluation(active_cycle, code, "active dispatch cycle is invalid: " + detail)
    if (
        active_cycle.restore_epoch < snapshot.cycle.restore_epoch
        or active_cycle.at_common != snapshot.cycle.at_common
        or active_cycle.initial_book != snapshot.cycle.initial_book
        or active_cycle.authorization_state != snapshot.cycle.authorization_state
    ):
        return DispatchEvaluation(
            active_cycle, DeadlineCode.INCOMPATIBLE,
            "snapshot belongs to a different dispatch cycle or authorization context",
        )
    generation = snapshot.cycle.cycle_generation + 1
    restore_epoch = active_cycle.restore_epoch + 1
    tokens = tuple(
        replace(item, cycle_generation=generation, restore_epoch=restore_epoch)
        for item in snapshot.cycle.active_tokens
    )
    renewals = tuple(
        (
            "renew", token.parent_identity, token.parent_generation, "", -1,
            token.token_id, generation, "", "", "", None,
        )
        for token in snapshot.cycle.active_tokens
    )
    restore_epoch_receipt: DispatchLogEntry = (
        "restore_epoch", "", 0, "", -1, 0, restore_epoch, "", "", "", None,
    )
    restore_receipt: DispatchLogEntry = (
        "restore", "", 0, "", -1, 0, generation, "", "", "", None,
    )
    restored = replace(
        snapshot.cycle, cycle_generation=generation, restore_epoch=restore_epoch,
        active_tokens=tokens,
        dispatch_log=(
            snapshot.cycle.dispatch_log + (restore_epoch_receipt, restore_receipt) + renewals
        ),
    )
    return DispatchEvaluation(restored, DeadlineCode.ACCEPTED,
                              "snapshot restored; prior restore-epoch tokens invalidated")
