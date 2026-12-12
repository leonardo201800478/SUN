"""Strategy-neutral transaction lifecycle shared by disposable P-D/P-E prototypes.

This is an independent R3 implementation of the W08 logical transaction contract.
It models sample/commit markers and exact ledgers only; it is not a production bus.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction


class TxState(str, Enum):
    CREATED = "Created"
    IN_PROGRESS = "InProgress"
    WAITING = "Waiting"
    READY = "Ready"
    COMPLETED = "Completed"
    CANCELLED = "Cancelled"
    FAILED = "Failed"


class TxCode(str, Enum):
    OK = "Ok"
    BLOCKED = "Blocked"
    LATE_INPUT = "LateInput"
    INVALID_INPUT = "InvalidInput"
    INVARIANT_VIOLATION = "InvariantViolation"


class MarkerKind(str, Enum):
    SAMPLE = "Sample"
    COMMIT = "Commit"


@dataclass(frozen=True)
class TxMarker:
    """R3 marker; COMMIT cancellation semantics remain tracked by R4-010."""

    identity: str
    kind: MarkerKind
    at_common: Fraction


@dataclass(frozen=True)
class IrreversibilityBoundary:
    """Explicit R3 boundary, independent from the effect marker it classifies."""

    identity: str
    effect_marker_identity: str
    at_common: Fraction


@dataclass(frozen=True)
class TxSpec:
    identity: str
    generation: int
    origin: str
    destination: str
    operation: str
    profile: str
    payload: str
    admitted_at: Fraction
    start_at: Fraction
    duration_base: Fraction
    automatic_tws: int
    external_tws: int
    markers: tuple[TxMarker, ...]
    irreversibility_boundaries: tuple[IrreversibilityBoundary, ...] = ()


@dataclass(frozen=True)
class Transaction:
    spec: TxSpec
    state: TxState = TxState.CREATED
    progress_common: Fraction = Fraction(0)
    base_consumed: Fraction = Fraction(0)
    automatic_tw_consumed: int = 0
    external_tw_consumed: int = 0
    ready_marker: str | None = None
    wait_source: str | None = None
    sampled: tuple[tuple[str, str], ...] = ()
    committed: tuple[str, ...] = ()
    applied_irreversibility_boundaries: tuple[tuple[str, Fraction], ...] = ()
    failure: str | None = None
    recoveries: int = 0


@dataclass(frozen=True)
class TransactionBook:
    transactions: tuple[Transaction, ...] = ()


@dataclass(frozen=True)
class TxResult:
    code: TxCode
    book: TransactionBook
    transaction: Transaction | None = None
    value: str | None = None
    detail: str = ""


def _exact(value: object) -> bool:
    """Accept exact integer/rational coordinates, rejecting floats and bools."""
    return type(value) in (int, Fraction)


def _validate_spec(spec: object) -> str | None:
    """Validate the immutable retry descriptor and ordered marker schedule."""
    if not isinstance(spec, TxSpec):
        return "invalid transaction descriptor"
    for value in (
        spec.identity, spec.origin, spec.destination, spec.operation, spec.profile
    ):
        if type(value) is not str or not value.strip():
            return "invalid descriptor identity"
    if type(spec.payload) is not str:
        return "invalid payload"
    if type(spec.generation) is not int or spec.generation < 0:
        return "invalid generation"
    if any(not _exact(value) for value in (
        spec.admitted_at, spec.start_at, spec.duration_base
    )):
        return "invalid time"
    if spec.start_at < spec.admitted_at or spec.duration_base < 0:
        return "invalid time ordering"
    if type(spec.automatic_tws) is not int or spec.automatic_tws < 0:
        return "invalid automatic TW count"
    if type(spec.external_tws) is not int or spec.external_tws < 0:
        return "invalid external TW count"
    if type(spec.markers) is not tuple:
        return "invalid marker collection"
    identities: set[str] = set()
    previous = spec.start_at
    for marker in spec.markers:
        if (
            not isinstance(marker, TxMarker)
            or type(marker.identity) is not str
            or not marker.identity.strip()
            or marker.identity in identities
            or not isinstance(marker.kind, MarkerKind)
            or not _exact(marker.at_common)
            or marker.at_common < previous
        ):
            return "invalid marker descriptor or order"
        identities.add(marker.identity)
        previous = marker.at_common
    if type(spec.irreversibility_boundaries) is not tuple:
        return "invalid irreversibility boundary collection"
    boundary_ids: set[str] = set()
    for boundary in spec.irreversibility_boundaries:
        target = next((item for item in spec.markers
                       if item.identity == getattr(boundary, "effect_marker_identity", None)), None)
        if (
            not isinstance(boundary, IrreversibilityBoundary)
            or type(boundary.identity) is not str
            or not boundary.identity.strip()
            or boundary.identity in identities
            or boundary.identity in boundary_ids
            or type(boundary.effect_marker_identity) is not str
            or target is None
            or not _exact(boundary.at_common)
            or boundary.at_common < target.at_common
            or (
                boundary.at_common == target.at_common
                and any(
                    marker.identity != target.identity
                    and marker.at_common == target.at_common
                    for marker in spec.markers
                )
            )
        ):
            return "invalid irreversibility boundary descriptor"
        boundary_ids.add(boundary.identity)
    if len({item.effect_marker_identity for item in spec.irreversibility_boundaries}) != len(spec.irreversibility_boundaries):
        return "multiple irreversibility boundaries target one effect"
    return None


def _validate_book(book: object) -> str | None:
    """Validate book uniqueness and every transaction's local ledgers."""
    if not isinstance(book, TransactionBook) or type(book.transactions) is not tuple:
        return "invalid transaction book"
    identities: set[str] = set()
    for tx in book.transactions:
        if not isinstance(tx, Transaction):
            return "invalid transaction record"
        invalid = _validate_spec(tx.spec)
        if invalid is not None:
            return invalid
        if tx.spec.identity in identities:
            return "duplicate transaction identity"
        identities.add(tx.spec.identity)
        if not isinstance(tx.state, TxState):
            return "invalid transaction state"
        if not all(_exact(value) for value in (
            tx.progress_common, tx.base_consumed
        )) or tx.base_consumed < 0 or tx.base_consumed > tx.spec.duration_base:
            return "invalid transaction progress or duration ledger"
        if (
            type(tx.automatic_tw_consumed) is not int
            or tx.automatic_tw_consumed < 0
            or tx.automatic_tw_consumed > tx.spec.automatic_tws
            or type(tx.external_tw_consumed) is not int
            or tx.external_tw_consumed < 0
            or tx.external_tw_consumed > tx.spec.external_tws
            or type(tx.recoveries) is not int or tx.recoveries < 0
        ):
            return "invalid TW or recovery ledger"
        marker_by_id = {item.identity: item for item in tx.spec.markers}
        if type(tx.sampled) is not tuple:
            return "invalid sample ledger"
        if any(
            type(item) is not tuple or len(item) != 2 or type(item[0]) is not str
            or type(item[1]) is not str
            for item in tx.sampled
        ):
            return "invalid sample ledger"
        sampled_ids = [item[0] for item in tx.sampled]
        if (
            len(set(sampled_ids)) != len(sampled_ids)
            or any(
                identity not in marker_by_id
                or marker_by_id[identity].kind is not MarkerKind.SAMPLE
                for identity, _ in tx.sampled
            )
        ):
            return "invalid sample ledger"
        if (
            type(tx.committed) is not tuple
            or any(type(identity) is not str for identity in tx.committed)
            or len(set(tx.committed)) != len(tx.committed)
            or any(
                identity not in marker_by_id
                or marker_by_id[identity].kind is not MarkerKind.COMMIT
                for identity in tx.committed
            )
        ):
            return "invalid commit ledger"
        completed = set(sampled_ids).union(tx.committed)
        if type(tx.applied_irreversibility_boundaries) is not tuple:
            return "invalid applied irreversibility ledger"
        boundary_by_id = {item.identity: item for item in tx.spec.irreversibility_boundaries}
        applied_ids = [item[0] for item in tx.applied_irreversibility_boundaries
                       if type(item) is tuple and len(item) == 2]
        if (
            len(applied_ids) != len(tx.applied_irreversibility_boundaries)
            or len(set(applied_ids)) != len(applied_ids)
            or any(type(item[0]) is not str or not _exact(item[1])
                   for item in tx.applied_irreversibility_boundaries)
            or any(
                current[1] < previous[1]
                for previous, current in zip(
                    tx.applied_irreversibility_boundaries,
                    tx.applied_irreversibility_boundaries[1:],
                )
            )
            or any(identity not in boundary_by_id for identity in applied_ids)
            or any(
                boundary_by_id[identity].effect_marker_identity not in completed
                or applied_at != boundary_by_id[identity].at_common
                or applied_at > tx.progress_common
                or any(
                    marker.identity not in completed and marker.at_common <= applied_at
                    for marker in tx.spec.markers
                )
                for identity, applied_at in tx.applied_irreversibility_boundaries
            )
        ):
            return "invalid applied irreversibility ledger"
        applied_boundary_ids = set(applied_ids)
        if any(
            boundary.identity not in applied_boundary_ids
            and boundary.effect_marker_identity in completed
            and boundary.at_common < tx.progress_common
            for boundary in tx.spec.irreversibility_boundaries
        ):
            return "pending irreversibility boundary precedes saved transaction progress"
        if any(
            boundary.identity not in applied_boundary_ids
            and boundary.effect_marker_identity in completed
            and boundary.at_common
            == marker_by_id[boundary.effect_marker_identity].at_common
            for boundary in tx.spec.irreversibility_boundaries
        ):
            return "coincident irreversibility boundary is missing from the atomic effect transition"
        if tx.ready_marker is not None and (
            type(tx.ready_marker) is not str or tx.ready_marker not in marker_by_id
        ):
            return "unknown ready marker"
        if tx.wait_source is not None and tx.wait_source not in (
            "external", "fixture", "dependency"
        ):
            return "invalid wait source"
        if tx.failure is not None and type(tx.failure) is not str:
            return "invalid failure descriptor"

        # Cross-field lifecycle invariants required by R1 §§7.2–7.4.
        pending_markers = [
            marker for marker in tx.spec.markers
            if marker.identity not in completed
        ]

        # The ledger may complete only a causally ordered prefix. Markers at
        # the same common instant remain unordered unless another contract
        # supplies a causal edge; do not infer precedence from tuple order.
        first_pending = pending_markers[0] if pending_markers else None
        if first_pending is not None and any(
            marker.identity in completed
            and marker.at_common > first_pending.at_common
            for marker in tx.spec.markers
        ):
            return "completed marker skips an earlier pending causal predecessor"
        if first_pending is not None and first_pending.at_common < tx.progress_common:
            return "pending marker precedes saved transaction progress"

        if tx.state is TxState.WAITING:
            if tx.wait_source is None or tx.ready_marker is not None:
                return "Waiting transaction requires a wait source and no ready frontier"
        elif tx.state is TxState.READY:
            if tx.wait_source is not None or tx.ready_marker is None:
                return "Ready requires a frontier and cannot retain a wait source"
            if not pending_markers or pending_markers[0].identity != tx.ready_marker:
                return "Ready frontier is not the next uncompleted marker"
            if tx.progress_common != pending_markers[0].at_common:
                return "Ready progress does not match its reached frontier"
        elif tx.ready_marker is not None or tx.wait_source is not None:
            return "non-Waiting/non-Ready state retains an active frontier or wait source"

        if tx.state is TxState.CREATED and (
            tx.progress_common != tx.spec.admitted_at
            or tx.base_consumed != 0
            or tx.automatic_tw_consumed != 0
            or tx.external_tw_consumed != 0
            or sampled_ids
            or tx.committed
        ):
            return "Created transaction already contains cycle progress or effects"

        if tx.state is TxState.FAILED and (
            type(tx.failure) is not str or not tx.failure.strip()
        ):
            return "Failed transaction requires a non-empty error diagnostic"

        if tx.state is TxState.COMPLETED and (
            pending_markers
            or tx.base_consumed != tx.spec.duration_base
            or tx.automatic_tw_consumed != tx.spec.automatic_tws
            or tx.external_tw_consumed != tx.spec.external_tws
        ):
            return "Completed transaction retains pending markers or time/TW budget"

        if tx.state is TxState.CANCELLED and tx.applied_irreversibility_boundaries:
            return "Cancelled transaction contains an applied irreversibility boundary"
    return None


def _validate_transaction(tx: object) -> str | None:
    """Validate one target transaction without inspecting unrelated siblings."""
    if not isinstance(tx, Transaction):
        return "invalid transaction record"
    return _validate_book(TransactionBook((tx,)))


def _find(book: TransactionBook, identity: str) -> Transaction | None:
    """Find a structurally addressable target without dereferencing invalid siblings."""
    if not isinstance(book, TransactionBook) or type(book.transactions) is not tuple:
        return None
    for tx in book.transactions:
        if not isinstance(tx, Transaction) or not isinstance(tx.spec, TxSpec):
            continue
        if type(tx.spec.identity) is str and tx.spec.identity == identity:
            return tx
    return None


def _store(book: TransactionBook, updated: Transaction) -> TransactionBook:
    """Replace only the first addressable target and preserve every sibling verbatim."""
    records = []
    replaced = False
    for tx in book.transactions:
        if (
            not replaced
            and isinstance(tx, Transaction)
            and isinstance(tx.spec, TxSpec)
            and type(tx.spec.identity) is str
            and tx.spec.identity == updated.spec.identity
        ):
            records.append(updated)
            replaced = True
        else:
            records.append(tx)
    return TransactionBook(tuple(records))


def _result(code, book, tx=None, value=None, detail="") -> TxResult:
    """Build an immutable operation result."""
    return TxResult(code, book, tx, value, detail)


def _completed_markers(tx: Transaction) -> set[str]:
    """Return marker identities already sampled or committed."""
    return {identity for identity, _ in tx.sampled}.union(tx.committed)


def submit(book: TransactionBook, spec: TxSpec) -> TxResult:
    """Admit a request; exact retries are idempotent, divergent reuse is invalid."""
    invalid = _validate_book(book)
    if invalid is not None:
        return _result(TxCode.INVALID_INPUT, book, detail=invalid)
    invalid = _validate_spec(spec)
    if invalid is not None:
        return _result(TxCode.INVALID_INPUT, book, detail=invalid)
    existing = _find(book, spec.identity)
    if existing is not None:
        if existing.spec != spec:
            return _result(
                TxCode.INVALID_INPUT, book, existing,
                detail="ID reused with divergent descriptor",
            )
        return _result(TxCode.OK, book, existing)
    tx = Transaction(spec=spec, progress_common=Fraction(spec.admitted_at))
    return _result(TxCode.OK, TransactionBook(book.transactions + (tx,)), tx)


def start(book: TransactionBook, identity: str) -> TxResult:
    """Move Created to InProgress; active retries are idempotent."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if tx.state is TxState.IN_PROGRESS:
        return _result(TxCode.OK, book, tx)
    if tx.state is not TxState.CREATED:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="start transition is not permitted")
    updated = replace(tx, state=TxState.IN_PROGRESS, progress_common=Fraction(tx.spec.start_at))
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def enter_waiting(book: TransactionBook, identity: str, source: str) -> TxResult:
    """Enter Waiting with a separately identified external/fixture/dependency source."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if source not in ("external", "fixture", "dependency"):
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid wait source")
    if tx.state is not TxState.IN_PROGRESS:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="wait requires InProgress")
    updated = replace(tx, state=TxState.WAITING, wait_source=source)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def release_waiting(book: TransactionBook, identity: str, source: str) -> TxResult:
    """Resume only when the same named wait source is released."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if tx.state is not TxState.WAITING or tx.wait_source != source:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="wait source/state mismatch")
    updated = replace(tx, state=TxState.IN_PROGRESS, wait_source=None)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def reach_next_marker(book: TransactionBook, identity: str, at_common: Fraction) -> TxResult:
    """Reach only the next declared sample/commit marker."""
    invalid = _validate_book(book)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book,
            detail=f"invalid transaction book: {invalid}",
        )
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    if not _exact(at_common):
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid marker time")
    if tx.state is not TxState.IN_PROGRESS:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="transaction is not in progress")
    if at_common < tx.progress_common:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="transaction progress regressed")
    completed = _completed_markers(tx)
    pending = next((marker for marker in tx.spec.markers if marker.identity not in completed), None)
    if pending is None:
        return _result(TxCode.BLOCKED, book, tx, detail="no marker remains")
    applied_boundary_ids = {
        item[0] for item in tx.applied_irreversibility_boundaries
    }
    pending_boundary = next((
        boundary for boundary in tx.spec.irreversibility_boundaries
        if boundary.identity not in applied_boundary_ids
        and boundary.effect_marker_identity in completed
        and boundary.at_common < pending.at_common
    ), None)
    if pending_boundary is not None:
        return _result(
            TxCode.BLOCKED, book, tx,
            detail="pending irreversibility boundary must be applied before advancing to the next marker",
        )
    if at_common < pending.at_common:
        return _result(TxCode.BLOCKED, book, tx, detail="marker boundary not reached")
    updated = replace(
        tx, state=TxState.READY, progress_common=Fraction(pending.at_common),
        ready_marker=pending.identity,
    )
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def sample_marker(book: TransactionBook, identity: str, marker_id: str, sampled_value: str) -> TxResult:
    """Capture a sample exactly once; a retry returns the first captured value."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    prior = next((value for key, value in tx.sampled if key == marker_id), None)
    if prior is not None:
        return _result(TxCode.OK, book, tx, prior)
    marker = next((item for item in tx.spec.markers if item.identity == marker_id), None)
    if marker is None or marker.kind is not MarkerKind.SAMPLE or type(sampled_value) is not str:
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid sample marker or value")
    if tx.state is not TxState.READY or tx.ready_marker != marker_id:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="sample is not the reached frontier")
    # A coincident irreversibility boundary is part of the same immutable
    # state transition as its SAMPLE effect. No TransactionBook value can
    # expose the sample as applied while its coincident boundary is pending.
    coincident_boundaries = tuple(
        (boundary.identity, Fraction(boundary.at_common))
        for boundary in tx.spec.irreversibility_boundaries
        if (
            boundary.effect_marker_identity == marker_id
            and boundary.at_common == marker.at_common
        )
    )
    updated = replace(
        tx, state=TxState.IN_PROGRESS, ready_marker=None,
        sampled=tx.sampled + ((marker_id, sampled_value),),
        applied_irreversibility_boundaries=(
            tx.applied_irreversibility_boundaries + coincident_boundaries
        ),
    )
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated, sampled_value)


def commit_effect(book: TransactionBook, identity: str, marker_id: str) -> TxResult:
    """Record one applied effect at its reached boundary; irreversibility is separate."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if marker_id in tx.committed:
        return _result(TxCode.OK, book, tx)
    marker = next((item for item in tx.spec.markers if item.identity == marker_id), None)
    if marker is None or marker.kind is not MarkerKind.COMMIT:
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid commit marker")
    if tx.state is not TxState.READY or tx.ready_marker != marker_id:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="commit is not the reached frontier")
    # A coincident irreversibility boundary is committed atomically with
    # its effect marker. The returned immutable book exposes both ledgers
    # together or neither; a later boundary remains independently applicable.
    coincident_boundaries = tuple(
        (boundary.identity, Fraction(boundary.at_common))
        for boundary in tx.spec.irreversibility_boundaries
        if (
            boundary.effect_marker_identity == marker_id
            and boundary.at_common == marker.at_common
        )
    )
    updated = replace(
        tx, state=TxState.IN_PROGRESS, ready_marker=None,
        committed=tx.committed + (marker_id,),
        applied_irreversibility_boundaries=(
            tx.applied_irreversibility_boundaries + coincident_boundaries
        ),
    )
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def apply_irreversibility_boundary(
    book: TransactionBook, identity: str, boundary_id: str, at_common: Fraction
) -> TxResult:
    """Apply one declared boundary exactly once after its effect and causal predecessors."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if not _exact(at_common):
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid boundary time")
    boundary = next((item for item in tx.spec.irreversibility_boundaries
                     if item.identity == boundary_id), None)
    if boundary is None:
        return _result(TxCode.INVALID_INPUT, book, tx, detail="unknown irreversibility boundary")
    prior = next((stamp for key, stamp in tx.applied_irreversibility_boundaries
                  if key == boundary_id), None)
    if prior is not None:
        if prior == at_common:
            return _result(TxCode.OK, book, tx)
        return _result(TxCode.INVALID_INPUT, book, tx, detail="boundary retry changed application time")
    if tx.state is not TxState.IN_PROGRESS:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="boundary requires InProgress")
    if at_common != boundary.at_common:
        return _result(TxCode.BLOCKED, book, tx, detail="irreversibility boundary must be applied at its declared instant")
    if at_common < tx.progress_common:
        return _result(TxCode.BLOCKED, book, tx, detail="irreversibility boundary is behind transaction progress")
    completed = _completed_markers(tx)
    if boundary.effect_marker_identity not in completed:
        return _result(TxCode.BLOCKED, book, tx, detail="target effect has not been applied")
    pending = [marker for marker in tx.spec.markers if marker.identity not in completed]
    if any(marker.at_common <= at_common for marker in pending):
        return _result(TxCode.BLOCKED, book, tx, detail="pending marker at or before boundary; resolve causal frontier first")
    updated = replace(
        tx,
        progress_common=Fraction(at_common),
        applied_irreversibility_boundaries=tx.applied_irreversibility_boundaries + ((boundary_id, Fraction(at_common)),),
    )
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def consume_base_time(book: TransactionBook, identity: str, amount: Fraction) -> TxResult:
    """Consume exact base duration independently of automatic/external TW budgets."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if not _exact(amount) or amount < 0:
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid base duration")
    if tx.state is not TxState.IN_PROGRESS:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="base time requires InProgress")
    if tx.base_consumed + amount > tx.spec.duration_base:
        return _result(TxCode.INVALID_INPUT, book, tx, detail="base duration over-consumption")
    updated = replace(tx, base_consumed=tx.base_consumed + amount)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def consume_tw(book: TransactionBook, identity: str, *, automatic: bool) -> TxResult:
    """Consume one TW from exactly one independent budget."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if type(automatic) is not bool:
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid TW source")
    if tx.state is not TxState.IN_PROGRESS:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="TW consumption requires InProgress")
    if automatic:
        if tx.automatic_tw_consumed >= tx.spec.automatic_tws:
            return _result(TxCode.INVALID_INPUT, book, tx, detail="automatic TW budget exhausted")
        updated = replace(tx, automatic_tw_consumed=tx.automatic_tw_consumed + 1)
    else:
        if tx.external_tw_consumed >= tx.spec.external_tws:
            return _result(TxCode.INVALID_INPUT, book, tx, detail="external TW budget exhausted")
        updated = replace(tx, external_tw_consumed=tx.external_tw_consumed + 1)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def complete(book: TransactionBook, identity: str) -> TxResult:
    """Complete only after every marker, base duration and both TW budgets finish."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if tx.state is not TxState.IN_PROGRESS:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="completion requires InProgress")
    all_markers = {marker.identity for marker in tx.spec.markers}
    if (
        _completed_markers(tx) != all_markers
        or tx.base_consumed != tx.spec.duration_base
        or tx.automatic_tw_consumed != tx.spec.automatic_tws
        or tx.external_tw_consumed != tx.spec.external_tws
    ):
        return _result(TxCode.BLOCKED, book, tx, detail="required markers or duration remain")
    updated = replace(tx, state=TxState.COMPLETED)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def cancel(book: TransactionBook, identity: str) -> TxResult:
    """Cancel the pending suffix unless an explicit irreversibility boundary was applied."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail=f"invalid transaction record: {invalid}")
    if tx.applied_irreversibility_boundaries:
        return _result(TxCode.LATE_INPUT, book, tx, detail="irreversibility boundary already applied")
    completed = _completed_markers(tx)
    applied_boundary_ids = {
        item[0] for item in tx.applied_irreversibility_boundaries
    }
    boundary_at_current_frontier = any(
        boundary.identity not in applied_boundary_ids
        and boundary.effect_marker_identity in completed
        and boundary.at_common <= tx.progress_common
        for boundary in tx.spec.irreversibility_boundaries
    )
    if boundary_at_current_frontier:
        return _result(
            TxCode.BLOCKED, book, tx,
            detail="irreversibility boundary at the current frontier must be resolved before cancellation",
        )
    if tx.state in (TxState.COMPLETED, TxState.CANCELLED, TxState.FAILED):
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="terminal state cannot be cancelled")
    # Keep every applied SAMPLE/COMMIT in its ledger. Cancellation closes only
    # the remaining suffix; it never rolls back or truncates applied effects.
    updated = replace(tx, state=TxState.CANCELLED, ready_marker=None, wait_source=None)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def fail(book: TransactionBook, identity: str, error: str) -> TxResult:
    """Record failure while preserving the exact committed/sample prefix."""
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    invalid = _validate_transaction(tx)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book, tx,
            detail=f"invalid target transaction: {invalid}",
        )
    if type(error) is not str or not error.strip():
        return _result(TxCode.INVALID_INPUT, book, tx, detail="invalid failure")
    if tx.state in (TxState.COMPLETED, TxState.CANCELLED, TxState.FAILED):
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="failure transition is not permitted")
    updated = replace(tx, state=TxState.FAILED, ready_marker=None, wait_source=None, failure=error)
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)


def recover(book: TransactionBook, identity: str) -> TxResult:
    """Resume Failed only by an explicit recovery transition."""
    invalid = _validate_book(book)
    if invalid is not None:
        return _result(
            TxCode.INVARIANT_VIOLATION, book,
            detail=f"invalid transaction book: {invalid}",
        )
    tx = _find(book, identity)
    if tx is None:
        return _result(TxCode.INVALID_INPUT, book, detail="unknown transaction")
    if tx.state is not TxState.FAILED:
        return _result(TxCode.INVARIANT_VIOLATION, book, tx, detail="explicit recovery requires Failed")
    updated = replace(
        tx, state=TxState.IN_PROGRESS, ready_marker=None, wait_source=None,
        recoveries=tx.recoveries + 1,
    )
    new_book = _store(book, updated)
    return _result(TxCode.OK, new_book, updated)
