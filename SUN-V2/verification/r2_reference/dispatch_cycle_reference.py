"""R2 candidate oracle for causal dispatch, same-instant children and watermark closure.

This model composes the deadline lifecycle with explicit dispatch capabilities.
It is verification-only and does not prescribe a production scheduler.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from fractions import Fraction

from chronos_reference import ReferenceState
from deadline_reference import (
    DeadlineBook, DeadlineCode, DeadlineStatus, _compare_phase, _find,
    _replace_deadline, _validate_book_state, _validate_reference_state,
    _reference_state_error_code, close_watermark, complete_deadline,
    dispatch_deadline, publish_deadline,
)

EventKey = tuple[str, int]
ParentLink = tuple[str, int, str, int]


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
    """Immutable same-instant dispatch cut layered over a DeadlineBook."""
    book: DeadlineBook
    at_common: Fraction
    cycle_generation: int
    next_token_id: int
    root_events: tuple[EventKey, ...]
    parent_links: tuple[ParentLink, ...] = ()
    active_tokens: tuple[DispatchToken, ...] = ()


@dataclass(frozen=True)
class DispatchSnapshot:
    """Immutable checkpoint of the deadline book and causal dispatch state."""
    cycle: DispatchCycle


@dataclass(frozen=True)
class DispatchEvaluation:
    cycle: DispatchCycle
    code: DeadlineCode
    detail: str = ""
    token: DispatchToken | None = None
    snapshot: DispatchSnapshot | None = None


def _exact(value: object) -> bool:
    """Accept exact integer/rational virtual coordinates, never floats or bools."""
    return isinstance(value, (int, Fraction)) and not isinstance(value, bool)


def _parent_map(cycle: DispatchCycle) -> dict[EventKey, EventKey]:
    """Build the child-to-parent relation from persisted identity/generation links."""
    return {
        (child_id, child_generation): (parent_id, parent_generation)
        for child_id, child_generation, parent_id, parent_generation
        in cycle.parent_links
    }


def _is_ancestor(
    cycle: DispatchCycle, ancestor: EventKey, descendant: EventKey
) -> bool:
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
    """Validate deadline book, explicit roots, ancestry and active tokens."""
    if not isinstance(cycle, DispatchCycle):
        return "dispatch cycle has an invalid type"
    if not _exact(cycle.at_common):
        return "dispatch cycle instant must be exact"
    if (
        not isinstance(cycle.cycle_generation, int)
        or isinstance(cycle.cycle_generation, bool)
        or cycle.cycle_generation < 0
        or not isinstance(cycle.next_token_id, int)
        or isinstance(cycle.next_token_id, bool)
        or cycle.next_token_id < 1
        or not isinstance(cycle.root_events, tuple)
        or not isinstance(cycle.parent_links, tuple)
        or not isinstance(cycle.active_tokens, tuple)
    ):
        return "dispatch cycle generation or collections are invalid"
    book_error = _validate_book_state(cycle.book)
    if book_error is not None:
        return book_error[1]
    if (
        cycle.book.watermark_common is not None
        and cycle.book.watermark_common >= cycle.at_common
    ):
        return "dispatch instant is at or behind the closed watermark"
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
    token_ids: set[int] = set()
    token_parents: set[EventKey] = set()
    for token in cycle.active_tokens:
        if (
            not isinstance(token, DispatchToken)
            or not isinstance(token.token_id, int) or isinstance(token.token_id, bool)
            or token.token_id <= 0 or token.token_id >= cycle.next_token_id
            or token.token_id in token_ids
            or token.cycle_generation != cycle.cycle_generation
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
            parent is None or parent.status is not DeadlineStatus.CLAIMED
            or parent.at_common != token.at_common
            or parent.microstep != token.parent_microstep
            or key in token_parents
        ):
            return "active dispatch token has no unique claimed parent"
        token_ids.add(token.token_id)
        token_parents.add(key)
    return None


def new_dispatch_cycle(
    book: DeadlineBook, *, at_common: Fraction
) -> DispatchEvaluation:
    """Create a same-instant cycle and explicitly classify existing events as roots."""
    book_error = _validate_book_state(book)
    if book_error is not None:
        return DispatchEvaluation(DispatchCycle(book, Fraction(0), 0, 1, ()),
                                  book_error[0], book_error[1])
    if not _exact(at_common):
        return DispatchEvaluation(DispatchCycle(book, Fraction(0), 0, 1, ()),
                                  DeadlineCode.INVALID_INPUT, "dispatch instant must be exact")
    if book.watermark_common is not None and at_common <= book.watermark_common:
        return DispatchEvaluation(
            DispatchCycle(book, Fraction(at_common), 0, 1, ()),
            DeadlineCode.LATE_INPUT, "dispatch instant is at or behind the closed watermark",
        )
    roots = tuple(sorted(
        (item.identity, item.generation)
        for item in book.deadlines if item.at_common == at_common
    ))
    cycle = DispatchCycle(book, Fraction(at_common), 0, 1, roots)
    return DispatchEvaluation(cycle, DeadlineCode.ACCEPTED,
                              "dispatch cycle created with explicit roots")


def _pair_order_error(
    cycle: DispatchCycle, left, right, state: ReferenceState
) -> tuple[DeadlineCode, str] | None:
    """Require both commutativity, explicit ancestry, or profile-owned phase order."""
    left_key, right_key = (left.identity, left.generation), (right.identity, right.generation)
    if left.commutative and right.commutative:
        return None
    if _is_ancestor(cycle, left_key, right_key) or _is_ancestor(cycle, right_key, left_key):
        return None
    _, code, detail = _compare_phase(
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
    return DeadlineCode.INDETERMINATE, detail or "no validated causal relation orders this pair"


def claim_dispatch_event(
    cycle: DispatchCycle, state: ReferenceState, *, identity: str, generation: int
) -> DispatchEvaluation:
    """Claim one event without closing W; unrelated non-commuting roots remain indeterminate."""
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
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT,
                                  "invalid claim identity or generation")
    deadline = _find(cycle.book, identity, generation)
    if deadline is None:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "unknown deadline generation")
    if deadline.at_common != cycle.at_common:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT,
                                  "claim target is outside this same-instant cycle")
    if deadline.status is not DeadlineStatus.SCHEDULED:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "deadline is not scheduled")
    if cycle.book.watermark_common is not None and deadline.at_common <= cycle.book.watermark_common:
        return DispatchEvaluation(cycle, DeadlineCode.LATE_INPUT, "claim is behind the closed watermark")
    for other in cycle.book.deadlines:
        if (
            (other.identity, other.generation) == (identity, generation)
            or other.at_common != cycle.at_common
            or other.status in (DeadlineStatus.CANCELLED, DeadlineStatus.FAILED)
        ):
            continue
        pair_error = _pair_order_error(cycle, other, deadline, state)
        if pair_error is not None:
            return DispatchEvaluation(cycle, pair_error[0], pair_error[1])
        other_key, target_key = (other.identity, other.generation), (identity, generation)
        if _is_ancestor(cycle, other_key, target_key):
            if other.status is not DeadlineStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                          "causal parent must finish before its child is claimed")
        elif _is_ancestor(cycle, target_key, other_key):
            if other.status is DeadlineStatus.COMPLETED:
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
            if code is not None or precedes is None:
                if other.commutative and deadline.commutative:
                    continue
                return DispatchEvaluation(cycle, DeadlineCode.INDETERMINATE, detail)
            if precedes and other.status is not DeadlineStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                          "profile-ordered predecessor has not completed")
            if not precedes and other.status is DeadlineStatus.COMPLETED:
                return DispatchEvaluation(cycle, DeadlineCode.INVARIANT_VIOLATION,
                                          "profile-ordered successor completed before its predecessor")
    updated = _replace_deadline(cycle.book, replace(deadline, status=DeadlineStatus.CLAIMED))
    return DispatchEvaluation(replace(cycle, book=updated), DeadlineCode.ACCEPTED,
                              "deadline claimed; watermark remains open")


def begin_dispatch(
    cycle: DispatchCycle, *, identity: str, generation: int
) -> DispatchEvaluation:
    """Open a dispatch context only for a currently claimed event."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    parent = _find(cycle.book, identity, generation)
    if parent is None:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED,
                                  "dispatch parent generation does not exist")
    if parent.status is not DeadlineStatus.CLAIMED:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch parent is not claimed")
    key = (identity, generation)
    if any((item.parent_identity, item.parent_generation) == key for item in cycle.active_tokens):
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                  "parent already has an active dispatch context")
    token = DispatchToken(cycle.next_token_id, cycle.cycle_generation, identity,
                          generation, cycle.at_common, parent.microstep)
    updated = replace(cycle, next_token_id=cycle.next_token_id + 1,
                      active_tokens=cycle.active_tokens + (token,))
    return DispatchEvaluation(updated, DeadlineCode.ACCEPTED,
                              "dispatch context opened", token=token)


def active_dispatch_token(
    cycle: DispatchCycle, *, identity: str, generation: int
) -> DispatchToken | None:
    """Return the current capability for a parent after snapshot restoration."""
    return next((item for item in cycle.active_tokens
                 if (item.parent_identity, item.parent_generation) == (identity, generation)), None)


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
        or parent is None or parent.status is not DeadlineStatus.CLAIMED
        or parent.microstep != token.parent_microstep
    ):
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED, "dispatch token parent or generation is stale")
    child_microstep = parent.microstep + 1
    if child_microstep > cycle.book.max_microsteps:
        return DispatchEvaluation(cycle, DeadlineCode.RESOURCE_EXHAUSTED,
                                  "child exceeds the finite microstep limit")
    published = publish_deadline(
        cycle.book, state, owner=owner, identity=identity, generation=generation,
        at_common=cycle.at_common, effect_id=effect_id, microstep=True,
        microstep_level=child_microstep, commutative=commutative,
    )
    if published.code is not DeadlineCode.ACCEPTED:
        return DispatchEvaluation(cycle, published.code, published.detail)
    link: ParentLink = (identity, generation, token.parent_identity, token.parent_generation)
    next_cycle = replace(cycle, book=published.book,
                         parent_links=tuple(sorted(cycle.parent_links + (link,))))
    return DispatchEvaluation(next_cycle, DeadlineCode.ACCEPTED,
                              "same-instant child admitted with persisted parent provenance")


def finish_dispatch(cycle: DispatchCycle, token: DispatchToken) -> DispatchEvaluation:
    """Complete the parent exactly once and consume its active dispatch token."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    if token not in cycle.active_tokens:
        return DispatchEvaluation(cycle, DeadlineCode.STALE_IGNORED,
                                  "dispatch token is absent, already consumed or stale")
    dispatched = dispatch_deadline(cycle.book, identity=token.parent_identity,
                                   generation=token.parent_generation)
    if dispatched.code is not DeadlineCode.ACCEPTED:
        return DispatchEvaluation(cycle, dispatched.code, dispatched.detail)
    completed = complete_deadline(dispatched.book, identity=token.parent_identity,
                                  generation=token.parent_generation)
    if completed.code is not DeadlineCode.ACCEPTED:
        return DispatchEvaluation(cycle, completed.code, completed.detail)
    next_cycle = replace(cycle, book=completed.book,
                         active_tokens=tuple(item for item in cycle.active_tokens if item != token))
    return DispatchEvaluation(next_cycle, DeadlineCode.ACCEPTED,
                              "dispatch completed exactly once; token consumed")


def finalize_dispatch_watermark(
    cycle: DispatchCycle, state: ReferenceState, *, target_common: Fraction
) -> DispatchEvaluation:
    """Close W only after all deadlines and dispatch contexts through target are resolved."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    if not _exact(target_common) or target_common < cycle.at_common:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT,
                                  "watermark target must be exact and cover the dispatch instant")
    if cycle.active_tokens:
        return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                  "watermark cannot close while a dispatch context is active")
    for item in cycle.book.deadlines:
        if item.at_common <= target_common and item.status not in (
            DeadlineStatus.COMPLETED, DeadlineStatus.CANCELLED, DeadlineStatus.FAILED,
        ):
            return DispatchEvaluation(cycle, DeadlineCode.BLOCKED,
                                      "watermark cannot close with unresolved deadline obligations")
    closed = close_watermark(cycle.book, target_common, state)
    if closed.code is not DeadlineCode.ACCEPTED:
        return DispatchEvaluation(cycle, closed.code, closed.detail)
    return DispatchEvaluation(replace(cycle, book=closed.book), DeadlineCode.ACCEPTED,
                              "watermark closed after complete causal dispatch cycle")


def snapshot_dispatch_cycle(cycle: DispatchCycle) -> DispatchEvaluation:
    """Capture book, parent links, active token and watermark state atomically."""
    invalid = _validate_cycle(cycle)
    if invalid is not None:
        return DispatchEvaluation(cycle, DeadlineCode.INVALID_INPUT, invalid)
    return DispatchEvaluation(cycle, DeadlineCode.ACCEPTED, "dispatch cycle snapshot captured",
                              snapshot=DispatchSnapshot(cycle))


def restore_dispatch_cycle(snapshot: DispatchSnapshot) -> DispatchEvaluation:
    """Restore a snapshot and advance generation so pre-restore tokens become stale."""
    if not isinstance(snapshot, DispatchSnapshot):
        empty = DispatchCycle(DeadlineBook(), Fraction(0), 0, 1, ())
        return DispatchEvaluation(empty, DeadlineCode.INVALID_INPUT, "dispatch snapshot has an invalid type")
    invalid = _validate_cycle(snapshot.cycle)
    if invalid is not None:
        return DispatchEvaluation(snapshot.cycle, DeadlineCode.INVALID_INPUT, invalid)
    generation = snapshot.cycle.cycle_generation + 1
    tokens = tuple(replace(item, cycle_generation=generation)
                   for item in snapshot.cycle.active_tokens)
    restored = replace(snapshot.cycle, cycle_generation=generation, active_tokens=tokens)
    return DispatchEvaluation(restored, DeadlineCode.ACCEPTED,
                              "snapshot restored; capabilities from the prior generation invalidated")
