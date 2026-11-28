"""Disposable P-E candidate: synchronization-on-demand.

The coordinator computes a declared dependency closure only for the requested
observation. There is no global progress agenda and unrelated domains are not
advanced. Time coordinates are exact and UNKNOWN event pairs remain unresolved.
"""
from __future__ import annotations

from bisect import bisect_right
from collections.abc import Mapping
from dataclasses import dataclass, field, replace
from enum import Enum
from fractions import Fraction
from types import MappingProxyType

from r3_transaction_core import TransactionBook, TxCode, TxResult, _validate_book


class SyncCode(str, Enum):
    REACHED = "Reached"
    STOPPED_AT = "StoppedAt"
    BLOCKED = "Blocked"
    INDETERMINATE = "IndeterminateCausalOrder"
    LATE_INPUT = "LateInput"
    INVALID_INPUT = "InvalidInput"


class PairRelation(str, Enum):
    FIRST_BEFORE_SECOND = "first_before_second"
    SECOND_BEFORE_FIRST = "second_before_first"
    COMMUTATIVE = "commutative"
    UNKNOWN = "unknown"


@dataclass(frozen=True)
class SyncDomain:
    identity: str
    progress: Fraction
    safe_horizon: Fraction


@dataclass(frozen=True)
class SyncPhaseBasis:
    profile_id: str
    profile_revision: str
    coordinate: str
    unit: str
    scale_numerator: int
    scale_denominator: int
    basis_id: str
    basis_revision: str
    validation_record_id: str
    validation_record_sha256: str


@dataclass(frozen=True)
class SyncTransition:
    identity: str
    owner: str
    at_common: Fraction
    depends_on: tuple[str, ...] = ()
    microstep: int = 0
    phase_order: int | None = None
    phase_evidence: str | None = None
    phase_basis: SyncPhaseBasis | None = None


@dataclass(frozen=True)
class SyncConstraint:
    first_id: str
    second_id: str
    relation: PairRelation


@dataclass(frozen=True)
class SyncState:
    domains: tuple[SyncDomain, ...]
    transitions: tuple[SyncTransition, ...]
    constraints: tuple[SyncConstraint, ...] = ()
    observed: tuple[str, ...] = ()
    _transition_by_id: Mapping[str, SyncTransition] = field(
        default_factory=lambda: MappingProxyType({}), repr=False, compare=False
    )
    _transitions_by_owner: Mapping[str, tuple[SyncTransition, ...]] = field(
        default_factory=lambda: MappingProxyType({}), repr=False, compare=False
    )
    _transition_times_by_owner: Mapping[str, tuple[Fraction, ...]] = field(
        default_factory=lambda: MappingProxyType({}), repr=False, compare=False
    )
    _relation_index: Mapping[frozenset[str], SyncConstraint] = field(
        default_factory=lambda: MappingProxyType({}), repr=False, compare=False
    )
    _commutative_groups: Mapping[frozenset[str], tuple[SyncTransition, ...]] = field(
        default_factory=lambda: MappingProxyType({}), repr=False, compare=False
    )
    _validated: bool = field(default=False, repr=False, compare=False)
    transactions: TransactionBook = field(default_factory=TransactionBook)

    def __post_init__(self) -> None:
        if not self._transition_by_id and self.transitions:
            by_id = {
                item.identity: item for item in self.transitions
                if isinstance(item, SyncTransition) and isinstance(item.identity, str)
            }
            object.__setattr__(self, "_transition_by_id", MappingProxyType(by_id))
        if not self._transitions_by_owner and self.transitions:
            grouped: dict[str, list[SyncTransition]] = {}
            for item in self.transitions:
                if isinstance(item, SyncTransition) and isinstance(item.owner, str):
                    grouped.setdefault(item.owner, []).append(item)
            ordered = {
                key: tuple(sorted(value, key=lambda item: (item.at_common, item.identity)))
                for key, value in grouped.items()
            }
            object.__setattr__(
                self, "_transitions_by_owner", MappingProxyType(ordered)
            )
        if not self._transition_times_by_owner and self._transitions_by_owner:
            object.__setattr__(
                self,
                "_transition_times_by_owner",
                MappingProxyType({
                    key: tuple(item.at_common for item in value)
                    for key, value in self._transitions_by_owner.items()
                }),
            )
        if not self._relation_index and self.constraints:
            relations = {
                frozenset((item.first_id, item.second_id)): item
                for item in self.constraints
                if isinstance(item, SyncConstraint)
                and isinstance(item.first_id, str)
                and isinstance(item.second_id, str)
            }
            object.__setattr__(self, "_relation_index", MappingProxyType(relations))
        if not self._commutative_groups and self.transitions:
            by_time: dict[Fraction, list[SyncTransition]] = {}
            for item in self.transitions:
                if (
                    isinstance(item, SyncTransition)
                    and isinstance(item.identity, str)
                    and isinstance(item.owner, str)
                    and _exact(item.at_common)
                    and type(item.depends_on) is tuple
                    and all(isinstance(value, str) for value in item.depends_on)
                ):
                    by_time.setdefault(Fraction(item.at_common), []).append(item)
            cached_groups = {}
            for group in by_time.values():
                if len(group) < 2:
                    continue
                ancestors = _dependency_ancestors_for_group(self, group)
                valid = True
                for index, first in enumerate(group):
                    for second in group[index + 1:]:
                        if (
                            first.identity in ancestors[second.identity]
                            or second.identity in ancestors[first.identity]
                            or first.phase_order is not None
                            or first.phase_evidence is not None
                            or first.phase_basis is not None
                            or second.phase_order is not None
                            or second.phase_evidence is not None
                            or second.phase_basis is not None
                        ):
                            valid = False
                            break
                        relation = self._relation_index.get(
                            frozenset((first.identity, second.identity))
                        )
                        if relation is None or relation.relation is not PairRelation.COMMUTATIVE:
                            valid = False
                            break
                    if not valid:
                        break
                if valid:
                    key = frozenset(item.identity for item in group)
                    cached_groups[key] = tuple(sorted(group, key=lambda item: item.identity))
            object.__setattr__(
                self, "_commutative_groups", MappingProxyType(cached_groups)
            )
        # The state is immutable after construction. Validate once here so
        # repeated sync cuts can reuse the immutable indexes without rescanning
        # the entire state on every observation.
        if not self._validated and _validate(self) is None:
            object.__setattr__(self, "_validated", True)


@dataclass(frozen=True)
class SyncResult:
    state: SyncState
    code: SyncCode
    reached_common: Fraction | None = None
    synchronized_domains: tuple[str, ...] = ()
    detail: str = ""


def _exact(value: object) -> bool:
    """Accept exact integer/rational coordinates only."""
    return type(value) in (int, Fraction)


def _valid_phase_basis(value: object) -> bool:
    """Validate descriptor structure; do not treat it as external authentication."""
    if not isinstance(value, SyncPhaseBasis):
        return False
    strings = (
        value.profile_id, value.profile_revision, value.coordinate, value.unit,
        value.basis_id, value.basis_revision, value.validation_record_id,
        value.validation_record_sha256,
    )
    return (
        all(isinstance(item, str) and item.strip() for item in strings)
        and type(value.scale_numerator) is int and value.scale_numerator > 0
        and type(value.scale_denominator) is int and value.scale_denominator > 0
        and len(value.validation_record_sha256) == 64
        and all(char in "0123456789abcdef"
                for char in value.validation_record_sha256)
    )


def _phase_relation(first: SyncTransition, second: SyncTransition) -> PairRelation:
    """Compare phase order only on one identical, structurally valid basis."""
    if (
        first.phase_order is None or second.phase_order is None
        or first.phase_evidence is None or second.phase_evidence is None
        or not first.phase_evidence.strip() or not second.phase_evidence.strip()
        or not _valid_phase_basis(first.phase_basis)
        or first.phase_basis != second.phase_basis
        or first.phase_order == second.phase_order
    ):
        return PairRelation.UNKNOWN
    return (
        PairRelation.FIRST_BEFORE_SECOND
        if first.phase_order < second.phase_order
        else PairRelation.SECOND_BEFORE_FIRST
    )


def _validate(state: object) -> str | None:
    """Validate domain progress, transition ownership and dependency identities."""
    if not isinstance(state, SyncState):
        return "invalid sync state"
    if type(state.domains) is not tuple or type(state.transitions) is not tuple:
        return "state collections must be immutable tuples"
    domain_ids: set[str] = set()
    for domain in state.domains:
        if (
            not isinstance(domain, SyncDomain)
            or not isinstance(domain.identity, str) or not domain.identity.strip()
            or not _exact(domain.progress) or not _exact(domain.safe_horizon)
            or domain.progress > domain.safe_horizon
            or domain.identity in domain_ids
        ):
            return "invalid or duplicated domain state"
        domain_ids.add(domain.identity)
    transition_ids: set[str] = set()
    for transition in state.transitions:
        if (
            not isinstance(transition, SyncTransition)
            or not isinstance(transition.identity, str) or not transition.identity.strip()
            or not isinstance(transition.owner, str) or transition.owner not in domain_ids
            or not _exact(transition.at_common)
            or type(transition.microstep) is not int or transition.microstep < 0
            or (transition.phase_order is not None and type(transition.phase_order) is not int)
            or (transition.phase_evidence is not None and (
                not isinstance(transition.phase_evidence, str) or not transition.phase_evidence.strip()
            ))
            or ((transition.phase_order is None) != (transition.phase_evidence is None))
            or (transition.phase_basis is not None and (
                not _valid_phase_basis(transition.phase_basis)
                or transition.phase_order is None or transition.phase_evidence is None
            ))
            or type(transition.depends_on) is not tuple
            or any(not isinstance(item, str) or not item.strip()
                   for item in transition.depends_on)
            or transition.identity in transition_ids
            or transition.identity in transition.depends_on
            or len(set(transition.depends_on)) != len(transition.depends_on)
        ):
            return "invalid or duplicated transition descriptor"
        transition_ids.add(transition.identity)
    transition_by_id = state._transition_by_id
    for transition in state.transitions:
        if any(item not in transition_ids for item in transition.depends_on):
            return "transition dependency does not exist"
        if any(
            transition_by_id[item].at_common > transition.at_common
            for item in transition.depends_on
        ):
            return "causal predecessor is later than its dependent transition"
    if type(state.observed) is not tuple or any(
        not isinstance(item, str) or item not in transition_ids
        for item in state.observed
    ):
        return "invalid observed transition ledger"
    if len(set(state.observed)) != len(state.observed):
        return "duplicate observed transition"
    observed_set = set(state.observed)
    if any(
        dependency not in observed_set
        for identity in observed_set
        for dependency in transition_by_id[identity].depends_on
    ):
        return "observed transition is missing an observed predecessor"
    if type(state.constraints) is not tuple:
        return "constraints must be an immutable tuple"
    pairs: set[frozenset[str]] = set()
    for item in state.constraints:
        if (
            not isinstance(item, SyncConstraint)
            or not isinstance(item.first_id, str) or item.first_id not in transition_ids
            or not isinstance(item.second_id, str) or item.second_id not in transition_ids
            or item.first_id == item.second_id
            or not isinstance(item.relation, PairRelation)
        ):
            return "invalid pairwise relation descriptor"
        pair = frozenset((item.first_id, item.second_id))
        if pair in pairs:
            return "duplicate unordered pair relation"
        pairs.add(pair)
    return None


def _relation(state: SyncState, first: str, second: str) -> PairRelation:
    """Read a declared relation, or UNKNOWN when no pair evidence exists."""
    item = state._relation_index.get(frozenset((first, second)))
    if item is None:
        return PairRelation.UNKNOWN
    if (item.first_id, item.second_id) == (first, second):
        return item.relation
    if item.relation is PairRelation.FIRST_BEFORE_SECOND:
        return PairRelation.SECOND_BEFORE_FIRST
    if item.relation is PairRelation.SECOND_BEFORE_FIRST:
        return PairRelation.FIRST_BEFORE_SECOND
    return item.relation


def _transitively_depends_on(
    state: SyncState, ancestor_id: str, descendant_id: str
) -> bool:
    """Return whether an explicit dependency path orders ancestor before descendant."""
    pending = list(state._transition_by_id[descendant_id].depends_on)
    visited: set[str] = set()
    while pending:
        identity = pending.pop()
        if identity == ancestor_id:
            return True
        if identity in visited:
            continue
        visited.add(identity)
        predecessor = state._transition_by_id.get(identity)
        if predecessor is not None:
            pending.extend(predecessor.depends_on)
    return False


def _dependency_order(
    state: SyncState, first: SyncTransition, second: SyncTransition
) -> PairRelation:
    """Return direct or transitive order from declared dependency paths."""
    if _transitively_depends_on(state, first.identity, second.identity):
        return PairRelation.FIRST_BEFORE_SECOND
    if _transitively_depends_on(state, second.identity, first.identity):
        return PairRelation.SECOND_BEFORE_FIRST
    return PairRelation.UNKNOWN


def _dependency_ancestors_for_group(
    state: SyncState, group: tuple[SyncTransition, ...]
) -> dict[str, frozenset[str]]:
    """Resolve each group's dependency closure once, then answer pair queries in O(1)."""
    group_ids = {item.identity for item in group}
    ancestors_by_id: dict[str, frozenset[str]] = {}
    for transition in group:
        pending = list(transition.depends_on)
        visited: set[str] = set()
        group_ancestors: set[str] = set()
        while pending:
            identity = pending.pop()
            if identity in visited:
                continue
            visited.add(identity)
            if identity in group_ids:
                group_ancestors.add(identity)
            predecessor = state._transition_by_id.get(identity)
            if predecessor is not None:
                pending.extend(predecessor.depends_on)
        ancestors_by_id[transition.identity] = frozenset(group_ancestors)
    return ancestors_by_id


def _closure(
    state: SyncState, requested: tuple[str, ...], target: Fraction
) -> tuple[set[str], set[str]] | None:
    """Compute only the requested domains and transitive causal predecessors."""
    selected_domains = set(requested)
    selected_transitions: set[str] = set()
    queue: list[SyncTransition] = []

    def include_owner(owner: str) -> None:
        transitions = state._transitions_by_owner.get(owner, ())
        times = state._transition_times_by_owner.get(owner, ())
        due_count = bisect_right(times, target)
        for index in range(due_count):
            transition = transitions[index]
            if transition.identity not in selected_transitions:
                selected_transitions.add(transition.identity)
                queue.append(transition)

    for owner in sorted(selected_domains):
        include_owner(owner)

    cursor = 0
    while cursor < len(queue):
        transition = queue[cursor]
        cursor += 1
        for dependency_id in transition.depends_on:
            dependency = state._transition_by_id[dependency_id]
            if dependency.at_common > target:
                return None
            if dependency.owner not in selected_domains:
                selected_domains.add(dependency.owner)
                include_owner(dependency.owner)
            if dependency.identity not in selected_transitions:
                selected_transitions.add(dependency.identity)
                queue.append(dependency)

    return selected_domains, selected_transitions

def _choose(
    state: SyncState, group: tuple[SyncTransition, ...]
) -> tuple[SyncTransition, ...] | None:
    """Return a complete deterministic order for one simultaneous transition group."""
    if len(group) == 1:
        return group
    cached_commutative = state._commutative_groups.get(
        frozenset(item.identity for item in group)
    )
    if cached_commutative is not None:
        return cached_commutative
    incoming = {item.identity: 0 for item in group}
    by_id = {item.identity: item for item in group}
    relation_index = state._relation_index

    def declared_relation(first_id: str, second_id: str) -> PairRelation:
        item = relation_index.get(frozenset((first_id, second_id)))
        if item is None:
            return PairRelation.UNKNOWN
        if (item.first_id, item.second_id) == (first_id, second_id):
            return item.relation
        if item.relation is PairRelation.FIRST_BEFORE_SECOND:
            return PairRelation.SECOND_BEFORE_FIRST
        if item.relation is PairRelation.SECOND_BEFORE_FIRST:
            return PairRelation.FIRST_BEFORE_SECOND
        return item.relation

    edges: dict[str, set[str]] = {item.identity: set() for item in group}
    pair_relations: dict[frozenset[str], PairRelation] = {}
    dependency_ancestors = _dependency_ancestors_for_group(state, group)
    ids = tuple(by_id)
    for index, first_id in enumerate(ids):
        for second_id in ids[index + 1:]:
            first = by_id[first_id]
            second = by_id[second_id]
            if first_id in dependency_ancestors[second_id]:
                relation = PairRelation.FIRST_BEFORE_SECOND
            elif second_id in dependency_ancestors[first_id]:
                relation = PairRelation.SECOND_BEFORE_FIRST
            else:
                relation = PairRelation.UNKNOWN
            declared = declared_relation(first_id, second_id)
            if relation is PairRelation.UNKNOWN:
                relation = declared
            elif declared is not PairRelation.UNKNOWN and declared is not relation:
                return None
            if relation is PairRelation.UNKNOWN:
                relation = _phase_relation(first, second)
            if relation is PairRelation.UNKNOWN:
                return None
            if (
                relation is PairRelation.FIRST_BEFORE_SECOND
                and first.microstep > second.microstep
            ) or (
                relation is PairRelation.SECOND_BEFORE_FIRST
                and second.microstep > first.microstep
            ):
                return None
            pair_relations[frozenset((first_id, second_id))] = relation
            if relation is PairRelation.FIRST_BEFORE_SECOND:
                edges[first_id].add(second_id)
                incoming[second_id] += 1
            elif relation is PairRelation.SECOND_BEFORE_FIRST:
                edges[second_id].add(first_id)
                incoming[first_id] += 1

    ready = sorted(identity for identity, count in incoming.items() if count == 0)
    ordered: list[SyncTransition] = []
    while ready:
        if len(ready) > 1:
            for index, first_id in enumerate(ready):
                for second_id in ready[index + 1:]:
                    if pair_relations.get(
                        frozenset((first_id, second_id))
                    ) is not PairRelation.COMMUTATIVE:
                        return None
        selected_id = ready.pop(0)
        ordered.append(by_id[selected_id])
        for successor in sorted(edges[selected_id]):
            incoming[successor] -= 1
            if incoming[successor] == 0:
                ready.append(successor)
        ready.sort()

    if len(ordered) != len(group):
        return None
    return tuple(ordered)

def apply_transaction(
    state: SyncState, operation, *args, **kwargs
) -> tuple[SyncState, TxResult]:
    """Apply one shared W08 operation and carry its immutable book in P-E state."""
    if not callable(operation):
        result = TxResult(
            TxCode.INVALID_INPUT, state.transactions,
            detail="transaction operation must be callable",
        )
        return state, result
    result = operation(state.transactions, *args, **kwargs)
    if not isinstance(result, TxResult):
        invalid = TxResult(
            TxCode.INVALID_INPUT, state.transactions,
            detail="transaction operation returned an invalid result",
        )
        return state, invalid
    invalid_book = _validate_book(result.book)
    if invalid_book is not None:
        invalid = TxResult(
            TxCode.INVALID_INPUT, state.transactions,
            detail="transaction operation produced an invalid book: " + invalid_book,
        )
        return state, invalid
    return replace(state, transactions=result.book), result


def synchronize(
    state: SyncState,
    *,
    requested_domains: tuple[str, ...],
    target_common: int | Fraction,
) -> SyncResult:
    """Advance only the requested domains and their transitive causal closure."""
    invalid = (
        _validate(state)
        if not isinstance(state, SyncState) or not state._validated
        else None
    )
    if invalid is not None:
        return SyncResult(state, SyncCode.INVALID_INPUT, detail=invalid)
    if (
        type(requested_domains) is not tuple or not requested_domains
        or any(not isinstance(item, str) or not item.strip() for item in requested_domains)
        or len(set(requested_domains)) != len(requested_domains)
        or not _exact(target_common)
    ):
        return SyncResult(state, SyncCode.INVALID_INPUT, detail="invalid synchronization request")
    domains = {item.identity: item for item in state.domains}
    if any(item not in domains for item in requested_domains):
        return SyncResult(state, SyncCode.BLOCKED, detail="requested participant is unknown")
    target = Fraction(target_common)
    if any(target < domains[item].progress for item in requested_domains):
        return SyncResult(state, SyncCode.LATE_INPUT, detail="target is behind requested domain progress")
    closure = _closure(state, requested_domains, target)
    if closure is None:
        return SyncResult(state, SyncCode.BLOCKED, detail="dependency closure is incomplete or lies beyond target")
    selected_domains, selected_transitions = closure
    if any(target < domains[item].progress for item in selected_domains):
        return SyncResult(state, SyncCode.LATE_INPUT, detail="target is behind a causal participant")
    frontier = min(target, *(domains[item].safe_horizon for item in selected_domains))
    if any(frontier < domains[item].progress for item in selected_domains):
        return SyncResult(state, SyncCode.INVALID_INPUT, detail="causal safe horizon regresses an existing participant")
    pending = sorted(
        (
            state._transition_by_id[identity]
            for identity in selected_transitions
            if identity not in state.observed
            and state._transition_by_id[identity].at_common <= frontier
        ),
        key=lambda item: (item.at_common, item.identity),
    )
    observed = list(state.observed)
    cursor = 0
    while cursor < len(pending):
        earliest = pending[cursor].at_common
        end = cursor + 1
        while end < len(pending) and pending[end].at_common == earliest:
            end += 1
        group = tuple(pending[cursor:end])
        ordered_group = _choose(state, group)
        if ordered_group is None:
            return SyncResult(
                state, SyncCode.INDETERMINATE, detail="same-instant dependency relation is UNKNOWN or cyclic"
            )
        for selected in ordered_group:
            if any(dependency not in observed for dependency in selected.depends_on):
                return SyncResult(
                    state, SyncCode.BLOCKED, detail="causal predecessor has not been observed"
                )
            observed.append(selected.identity)
        cursor = end
    updated_domains = tuple(
        SyncDomain(
            item.identity,
            frontier if item.identity in selected_domains else item.progress,
            item.safe_horizon,
        )
        for item in state.domains
    )
    updated = SyncState(
        updated_domains,
        state.transitions,
        state.constraints,
        tuple(observed),
        state._transition_by_id,
        state._transitions_by_owner,
        state._transition_times_by_owner,
        state._relation_index,
        state._commutative_groups,
        True,
        state.transactions,
    )
    code = SyncCode.REACHED if frontier == target else SyncCode.STOPPED_AT
    return SyncResult(
        updated, code, frontier, tuple(sorted(selected_domains)),
        "requested causal closure synchronized" if code is SyncCode.REACHED
        else "safe horizon stopped the requested causal closure",
    )
