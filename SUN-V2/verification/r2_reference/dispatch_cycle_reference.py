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


class DiagnosticOwnerState(str, Enum):
    """Explicitly distinguish known, unknown and inapplicable owners."""
    KNOWN = "Known"
    UNKNOWN = "Unknown"
    NOT_APPLICABLE = "NotApplicable"


@dataclass(frozen=True)
class ParentChildReceipt:
    """Persisted record created atomically when emit_child consumes a token."""
    child_identity: str
    child_generation: int
    parent_identity: str
    parent_generation: int
    at_common: Fraction
    parent_microstep: int
    child_microstep: int
    relation_id: str
    token_id: int
    token_cycle_generation: int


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


class DispatchEventStatus(str, Enum):
    """Logical dispatch state held separately until the watermark is finalized."""
    PENDING = "Pending"
    CLAIMED = "Claimed"
    DISPATCHING = "Dispatching"
    COMPLETED = "Completed"
    CANCELLED = "Cancelled"
    FAILED = "Failed"


@dataclass(frozen=True)
class DispatchToken:
    """Value capability bound to one claimed parent and dispatch generation."""
    token_id: int
    cycle_generation: int
    parent_identity: str
    parent_generation: int
    at_common: Fraction
    parent_microstep: int


@dataclass(frozen=True)
class DispatchCycle:
    """Immutable same-instant dispatch cut layered over a published DeadlineBook."""
    book: DeadlineBook
    at_common: Fraction
    cycle_generation: int
    next_token_id: int
    root_events: tuple[EventKey, ...]
    event_states: tuple[EventStateRecord, ...]
    parent_links: tuple[ParentLink, ...] = ()
    active_tokens: tuple[DispatchToken, ...] = ()
    parent_receipts: tuple[ParentChildReceipt, ...] = ()
    issued_tokens: tuple[DispatchToken, ...] = ()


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
    """Attach mandatory structured causal context to each public evaluation."""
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


def _validate_cycle(cycle: object) -> str | None:
    """Validate the publication book, lifecycle ledger, roots, ancestry and tokens."""
    if not isinstance(cycle, DispatchCycle):
        return "dispatch cycle has an invalid type"
    if not _exact(cycle.at_common):
        return "dispatch cycle instant must be exact"
    if (
        not isinstance(cycle.cycle_generation, int)
        or isinstance(cycle.cycle_generation, bool) or cycle.cycle_generation < 0
        or not isinstance(cycle.next_token_id, int)
        or isinstance(cycle.next_token_id, bool) or cycle.next_token_id < 1
        or not isinstance(cycle.root_events, tuple)
        or not isinstance(cycle.event_states, tuple)
        or not isinstance(cycle.parent_links, tuple)
        or not isinstance(cycle.active_tokens, tuple)
        or not isinstance(cycle.parent_receipts, tuple)
        or not isinstance(cycle.issued_tokens, tuple)
    ):
        return "dispatch cycle generation or collections are invalid"
    book_error = _validate_book_state(cycle.book)
    if book_error is not None:
        return book_error[1]
    keys = [
        (item.identity, item.generation)
        for item in cycle.book.deadlines if item.at_common == cycle.at_common
    ]
    if len(keys) != len(set(keys)):
        return "same-instant deadline identity/generation is duplicated"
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
    parents: dict[EventKey, EventKey] = {}
    for link in cycle.parent_links:
        if (
            not isinstance(link, tuple) or len(link) != 4
            or not isinstance(link[0], str) or not link[0].strip()
            or not isinstance(link[1], int) or isinstance(link[1], bool) or link[1] < 0
            or not isinstance(link[2], str) or not link[2].strip()
            or not isinstance(link[3], int) or isinstance(link[3], bool) or link[3] < 0
        ):
            return "parent provenance descriptor is invalid"
        child, parent = (link[0], link[1]), (link[2], link[3])
        child_event, parent_event = _find(cycle.book, *child), _find(cycle.book, *parent)
        if child in parents or child in roots or child == parent:
            return "child provenance is duplicated or conflicts with a root"
        if (
            child_event is None or parent_event is None
            or child_event.at_common != cycle.at_common
            or parent_event.at_common != cycle.at_common
            or child_event.microstep != parent_event.microstep + 1
        ):
            return "child/parent generation, instant or microstep relation is invalid"
        parents[child] = parent
    for child in parents:
        current, seen = child, set()
        while current in parents:
            if current in seen:
                return "causal parent graph contains a cycle"
            seen.add(current)
            current = parents[current]
    if set(keys) != roots | set(parents):
        return "every same-instant event must be explicitly a root or a proven child"
    issued_token_keys: set[tuple[int, int]] = set()
    for token in cycle.issued_tokens:
        if (
            not isinstance(token, DispatchToken)
            or not isinstance(token.token_id, int) or isinstance(token.token_id, bool)
            or token.token_id <= 0 or token.token_id >= cycle.next_token_id
            or not isinstance(token.cycle_generation, int)
            or isinstance(token.cycle_generation, bool)
            or not 0 <= token.cycle_generation <= cycle.cycle_generation
            or not isinstance(token.parent_identity, str) or not token.parent_identity.strip()
            or not isinstance(token.parent_generation, int)
            or isinstance(token.parent_generation, bool) or token.parent_generation < 0
            or not _exact(token.at_common) or token.at_common != cycle.at_common
            or not isinstance(token.parent_microstep, int)
            or isinstance(token.parent_microstep, bool) or token.parent_microstep < 0
        ):
            return "issued dispatch token descriptor is invalid"
        token_key = (token.token_id, token.cycle_generation)
        parent = _find(cycle.book, token.parent_identity, token.parent_generation)
        if token_key in issued_token_keys or parent is None or parent.at_common != token.at_common or parent.microstep != token.parent_microstep:
            return "issued dispatch token provenance is duplicated or does not match its parent"
        issued_token_keys.add(token_key)
    receipt_children: set[EventKey] = set()
    for receipt in cycle.parent_receipts:
        if (
            not isinstance(receipt, ParentChildReceipt)
            or not isinstance(receipt.child_identity, str) or not receipt.child_identity.strip()
            or not isinstance(receipt.child_generation, int) or isinstance(receipt.child_generation, bool) or receipt.child_generation < 0
            or not isinstance(receipt.parent_identity, str) or not receipt.parent_identity.strip()
            or not isinstance(receipt.parent_generation, int) or isinstance(receipt.parent_generation, bool) or receipt.parent_generation < 0
            or not _exact(receipt.at_common)
            or not isinstance(receipt.parent_microstep, int) or isinstance(receipt.parent_microstep, bool) or receipt.parent_microstep < 0
            or not isinstance(receipt.child_microstep, int) or isinstance(receipt.child_microstep, bool) or receipt.child_microstep != receipt.parent_microstep + 1
            or not isinstance(receipt.relation_id, str) or not receipt.relation_id.strip()
            or not isinstance(receipt.token_id, int) or isinstance(receipt.token_id, bool) or not 0 < receipt.token_id < cycle.next_token_id
            or not isinstance(receipt.token_cycle_generation, int) or isinstance(receipt.token_cycle_generation, bool)
            or not 0 <= receipt.token_cycle_generation <= cycle.cycle_generation
        ):
            return "parent/child token receipt descriptor is invalid"
        child_key = (receipt.child_identity, receipt.child_generation)
        parent_key = (receipt.parent_identity, receipt.parent_generation)
        child_event, parent_event = _find(cycle.book, *child_key), _find(cycle.book, *parent_key)
        if (
            child_key in receipt_children
            or parents.get(child_key) != parent_key
            or child_event is None or parent_event is None
            or child_event.at_common != receipt.at_common
            or parent_event.at_common != receipt.at_common
            or receipt.at_common != cycle.at_common
            or child_event.microstep != receipt.child_microstep
            or parent_event.microstep != receipt.parent_microstep
        ):
            return "parent/child token receipt does not match persisted ancestry"
        receipt_token = next((
            item for item in cycle.issued_tokens
            if item.token_id == receipt.token_id
            and item.cycle_generation == receipt.token_cycle_generation
        ), None)
        if (
            receipt_token is None
            or receipt_token.parent_identity != receipt.parent_identity
            or receipt_token.parent_generation != receipt.parent_generation
            or receipt_token.at_common != receipt.at_common
            or receipt_token.parent_microstep != receipt.parent_microstep
        ):
            return "parent/child receipt has no matching issued dispatch token"
        receipt_children.add(child_key)
    state_keys: list[EventKey] = []
    states: dict[EventKey, DispatchEventStatus] = {}
    for record in cycle.event_states:
        if (
            not isinstance(record, tuple) or len(record) != 3
            or not isinstance(record[0], str) or not record[0].strip()
            or not isinstance(record[1], int) or isinstance(record[1], bool) or record[1] < 0
            or not isinstance(record[2], DispatchEventStatus)
        ):
            return "dispatch lifecycle record is invalid"
        key = (record[0], record[1])
        if key in states or not _key_exists(cycle.book, key):
            return "dispatch lifecycle identity/generation is missing or duplicated"
        event = _find(cycle.book, *key)
        if event is None or event.at_common != cycle.at_common:
            return "dispatch lifecycle record is outside the cycle instant"
        if record[2] in (
            DispatchEventStatus.PENDING, DispatchEventStatus.CLAIMED,
            DispatchEventStatus.DISPATCHING,
        ) and event.status is not DeadlineStatus.SCHEDULED:
            return "open dispatch lifecycle must remain in the published Scheduled state"
        if record[2] is DispatchEventStatus.COMPLETED and event.status not in (
            DeadlineStatus.SCHEDULED, DeadlineStatus.COMPLETED,
        ):
            return "completed dispatch lifecycle conflicts with deadline status"
        if record[2] is DispatchEventStatus.CANCELLED and event.status is not DeadlineStatus.CANCELLED:
            return "cancelled dispatch lifecycle conflicts with deadline status"
        if record[2] is DispatchEventStatus.FAILED and event.status is not DeadlineStatus.FAILED:
            return "failed dispatch lifecycle conflicts with deadline status"
        states[key] = record[2]
        state_keys.append(key)
    if set(state_keys) != set(keys):
        return "every same-instant event requires exactly one lifecycle record"
    token_ids: set[int] = set()
    token_parents: set[EventKey] = set()
    for token in cycle.active_tokens:
        if (
            not isinstance(token, DispatchToken)
            or not isinstance(token.token_id, int) or isinstance(token.token_id, bool)
            or token.token_id <= 0 or token.token_id >= cycle.next_token_id
            or token.token_id in token_ids
            or token.cycle_generation != cycle.cycle_generation
            or token not in cycle.issued_tokens
            or not isinstance(token.parent_identity, str) or not token.parent_identity.strip()
            or not isinstance(token.parent_generation, int)
            or isinstance(token.parent_generation, bool) or token.parent_generation < 0
            or token.at_common != cycle.at_common
            or not isinstance(token.parent_microstep, int)
            or isinstance(token.parent_microstep, bool) or token.parent_microstep < 0
        ):
            return "active dispatch token descriptor is invalid or stale"
        key = (token.parent_identity, token.parent_generation)
        parent = _find(cycle.book, *key)
        if (
            parent is None or parent.at_common != token.at_common
            or parent.microstep != token.parent_microstep
            or states.get(key) is not DispatchEventStatus.DISPATCHING
            or key in token_parents
        ):
            return "active dispatch token has no unique dispatching parent"
        token_ids.add(token.token_id)
        token_parents.add(key)
    return None


def _key_exists(book: DeadlineBook, key: EventKey) -> bool:
    """Check whether an identity/generation pair exists in the publication book."""
    return _find(book, key[0], key[1]) is not None


def _parent_child_protocol_error(cycle: DispatchCycle, left, right, state: ReferenceState):
    """Authenticate every edge between ancestor and descendant through its receipt."""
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
            return (DeadlineCode.INDETERMINATE,
                    "ancestry chain is incomplete")
        receipt = next((
            item for item in cycle.parent_receipts
            if (item.parent_identity, item.parent_generation) == parent_key
            and (item.child_identity, item.child_generation) == current
        ), None)
        if receipt is None:
            return (DeadlineCode.INDETERMINATE,
                    "ancestry edge lacks a token-backed parent/child receipt")
        issued_token = next((
            item for item in cycle.issued_tokens
            if item.token_id == receipt.token_id
            and item.cycle_generation == receipt.token_cycle_generation
        ), None)
        if (
            issued_token is None
            or issued_token.parent_identity != parent_key[0]
            or issued_token.parent_generation != parent_key[1]
            or issued_token.at_common != receipt.at_common
            or issued_token.parent_microstep != receipt.parent_microstep
        ):
            return (DeadlineCode.INDETERMINATE,
                    "ancestry receipt is not backed by an issued dispatch token")
        relation = next((
            item for item in state.dispatch_parent_child_relations
            if item.relation_id == receipt.relation_id
        ), None)
        if relation is None:
            return (DeadlineCode.INDETERMINATE,
                    "profile-owned dispatch parent/child declaration is absent")
        if relation.profile != state.profile or relation.profile_revision != state.profile_revision:
            return (DeadlineCode.INVALID_INPUT,
                    "dispatch parent/child declaration belongs to another profile revision")
        parent_event = _find(cycle.book, *parent_key)
        child_event = _find(cycle.book, *current)
        if parent_event is None or child_event is None:
            return (DeadlineCode.INVALID_INPUT,
                    "receipt ancestry event identity/generation is missing")
        if (
            "deadline_watermark_group" not in relation.scopes
            or parent_event.owner not in relation.parent_owners
            or child_event.owner not in relation.child_owners
        ):
            return (DeadlineCode.INDETERMINATE,
                    "profile declaration does not cover this ancestry edge's scope and owners")
        current = parent_key
    return None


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
    cycle = DispatchCycle(book, Fraction(at_common), 0, 1, roots, tuple(states))
    return DispatchEvaluation(cycle, DeadlineCode.ACCEPTED,
                              "dispatch cycle created with explicit roots")


def _pair_order_error(cycle: DispatchCycle, left, right, state: ReferenceState):
    """Require commutativity, authenticated protocol ancestry, or physical phase order."""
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


@_diagnosed
def claim_dispatch_event(
    cycle: DispatchCycle, state: ReferenceState, *, identity: str, generation: int
) -> DispatchEvaluation:
    """Claim one event in the separate ledger while the global watermark stays open."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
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
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED,
                              "logical claim recorded; DeadlineBook and watermark remain open")


@_diagnosed
def begin_dispatch(cycle: DispatchCycle, *, identity: str, generation: int) -> DispatchEvaluation:
    """Open a dispatch context only for an event claimed in the logical ledger."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    key = (identity, generation)
    parent = _find(cycle.book, *key)
    if parent is None:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch parent generation does not exist")
    if _state_map(cycle).get(key) is not DispatchEventStatus.CLAIMED:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch parent is not logically claimed")
    if any((item.parent_identity, item.parent_generation) == key for item in cycle.active_tokens):
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED, "parent already has an active dispatch context")
    token = DispatchToken(cycle.next_token_id, cycle.cycle_generation, identity,
                          generation, cycle.at_common, parent.microstep)
    updated = _set_event_state(cycle, key, DispatchEventStatus.DISPATCHING)
    updated = replace(
        updated,
        next_token_id=cycle.next_token_id + 1,
        active_tokens=updated.active_tokens + (token,),
        issued_tokens=updated.issued_tokens + (token,),
    )
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED, "dispatch context opened", token=token)


def active_dispatch_token(
    cycle: DispatchCycle, *, identity: str, generation: int
) -> DispatchToken | None:
    """Return the current capability for a parent after snapshot restoration."""
    return next((item for item in cycle.active_tokens
                 if (item.parent_identity, item.parent_generation) == (identity, generation)), None)


@_diagnosed
def emit_child(
    cycle: DispatchCycle, token: DispatchToken, state: ReferenceState, *,
    owner: str, identity: str, generation: int, effect_id: str,
    commutative: bool = False,
) -> DispatchEvaluation:
    """Publish a child at parent.microstep+1 only inside its active dispatch context."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    book_error = _validate_book_state(cycle.book, state)
    if book_error is not None:
        return DispatchEvaluation(cycle, book_error[0], book_error[1])
    if token not in cycle.active_tokens:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED,
                                  "dispatch token is absent, reused or belongs to an old restore generation")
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
    receipt = ParentChildReceipt(
        child_identity=identity,
        child_generation=generation,
        parent_identity=token.parent_identity,
        parent_generation=token.parent_generation,
        at_common=cycle.at_common,
        parent_microstep=parent.microstep,
        child_microstep=child_microstep,
        relation_id=relation.relation_id,
        token_id=token.token_id,
        token_cycle_generation=token.cycle_generation,
    )
    next_cycle = replace(
        cycle, book=published.book,
        event_states=tuple(sorted(
            cycle.event_states + ((identity, generation, DispatchEventStatus.PENDING),),
            key=lambda item: (item[0], item[1]),
        )),
        parent_links=tuple(sorted(cycle.parent_links + (link,))),
        parent_receipts=tuple(sorted(
            cycle.parent_receipts + (receipt,),
            key=lambda item: (item.child_identity, item.child_generation),
        )),
    )
    return DispatchEvaluation(next_cycle, DeadlineCode.ACCEPTED,
                              "same-instant child admitted with persisted parent provenance")


@_diagnosed
def finish_dispatch(cycle: DispatchCycle, token: DispatchToken) -> DispatchEvaluation:
    """Complete the logical parent dispatch and consume its active token exactly once."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    if token not in cycle.active_tokens:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED,
                                  "dispatch token is absent, already consumed or stale")
    key = (token.parent_identity, token.parent_generation)
    if _state_map(cycle).get(key) is not DispatchEventStatus.DISPATCHING:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "parent is not dispatching")
    updated = _set_event_state(cycle, key, DispatchEventStatus.COMPLETED)
    updated = replace(updated, active_tokens=tuple(item for item in updated.active_tokens if item != token))
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED,
                              "logical dispatch completed; publication book remains unclaimed until W closes")


@_diagnosed
def finalize_dispatch_watermark(
    cycle: DispatchCycle, state: ReferenceState, *, target_common: Fraction
) -> DispatchEvaluation:
    """Close W only after the entire same-instant causal set is logically resolved."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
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
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    return DispatchEvaluation(cycle, DeadlineCode.ACCEPTED, "dispatch cycle snapshot captured",
                              snapshot=DispatchSnapshot(cycle))


@_diagnosed
def restore_dispatch_cycle(snapshot: DispatchSnapshot) -> DispatchEvaluation:
    """Restore a snapshot and advance generation so pre-restore tokens become stale."""
    if not isinstance(snapshot, DispatchSnapshot):
        empty = DispatchCycle(DeadlineBook(), Fraction(0), 0, 1, (), ())
        return DispatchEvaluation(empty, DeadlineCode.INVALID_INPUT, "dispatch snapshot has an invalid type")
    invalid = _validate_cycle(snapshot.cycle)
    if invalid is not None:
        return DispatchEvaluation(snapshot.cycle, DeadlineCode.INVALID_INPUT, invalid)
    generation = snapshot.cycle.cycle_generation + 1
    tokens = tuple(replace(item, cycle_generation=generation)
                   for item in snapshot.cycle.active_tokens)
    restored = replace(
        snapshot.cycle,
        cycle_generation=generation,
        active_tokens=tokens,
        issued_tokens=snapshot.cycle.issued_tokens + tokens,
    )
    return DispatchEvaluation(restored, DeadlineCode.ACCEPTED,
                              "snapshot restored; prior-generation tokens invalidated")
