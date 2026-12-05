"""Immutable causal-cut snapshot/restore oracle for R2-T11."""
from __future__ import annotations
from dataclasses import dataclass
from enum import Enum
from fractions import Fraction
import hashlib
import json
import re


class SnapshotCode(str, Enum):
    OK = "Ok"
    INVALID_INPUT = "InvalidInput"
    INCOMPATIBLE = "IncompatibleSnapshot"
    UNSUPPORTED = "UnsupportedSnapshot"


class DeadlineState(str, Enum):
    SCHEDULED = "Scheduled"
    CANCELLED = "Cancelled"
    SUPERSEDED = "Superseded"
    CLAIMED = "Claimed"
    DISPATCHED = "Dispatched"
    COMPLETED = "Completed"
    FAILED = "Failed"


class TransactionState(str, Enum):
    CREATED = "Created"
    IN_PROGRESS = "InProgress"
    WAITING = "Waiting"
    READY = "Ready"
    COMPLETED = "Completed"
    CANCELLED = "Cancelled"
    FAILED = "Failed"


class AckPresence(str, Enum):
    NONE = "None"
    PRESENT = "Present"
    UNKNOWN = "Unknown"


class AckCommit(str, Enum):
    NOT_APPLICABLE = "NotApplicable"
    PENDING = "Pending"
    COMMITTED = "Committed"
    UNKNOWN = "Unknown"


@dataclass(frozen=True)
class DomainState:
    name: str
    progress_common: Fraction
    residual: Fraction


@dataclass(frozen=True)
class DeadlineRecord:
    identity: str
    generation: int
    at_common: Fraction
    state: DeadlineState
    committed_effects: tuple[str, ...] = ()
    pending_effects: tuple[str, ...] = ()
    error: str | None = None


@dataclass(frozen=True)
class TransactionRecord:
    identity: str
    generation: int
    state: TransactionState
    progress_common: Fraction
    next_marker: str | None = None
    wait_source: str | None = None
    sampled: tuple[tuple[str, str], ...] = ()
    committed_effects: tuple[str, ...] = ()
    pending_effects: tuple[str, ...] = ()
    error: str | None = None
    admitted_at_common: Fraction = Fraction(0)


@dataclass(frozen=True)
class InterruptRecord:
    int_level: bool = False
    nmi_level: bool = True
    nmi_edge_pending: bool = False
    accepted: str | None = None
    acknowledge_active: bool = False
    vector_sampled: str | None = None
    device_effect_presence: AckPresence = AckPresence.NONE
    device_effect_commit: AckCommit = AckCommit.NOT_APPLICABLE
    commit_at_common: Fraction | None = None


@dataclass(frozen=True)
class ReplayLogEntry:
    sequence: int
    identity: str
    input_class: str
    owner: str
    at_common: Fraction
    payload: str
    participants: tuple[str, ...]
    logical_order: int | None = None
    commutative: bool = False


@dataclass(frozen=True)
class ReplayInputEffect:
    input_identity: str
    effect_identity: str
    disposition: str
    transaction_identity: str | None = None


@dataclass(frozen=True)
class ReplayLog:
    replay_id: str
    rom_sha256: str
    profile: str
    initial_state_sha256: str
    contract_version: str
    model_version: str
    entries: tuple[ReplayLogEntry, ...]
    digest: str


def _time_token(value: Fraction | int) -> tuple[int, int]:
    """Return a canonical numerator/denominator pair for exact replay time."""
    exact = value if isinstance(value, Fraction) else Fraction(value, 1)
    return exact.numerator, exact.denominator


def _replay_log_payload(log: ReplayLog) -> dict[str, object]:
    """Build the canonical, JSON-safe payload covered by the replay-log digest."""
    return {
        "schema_version": 1,
        "replay_id": log.replay_id,
        "rom_sha256": log.rom_sha256,
        "profile": log.profile,
        "initial_state_sha256": log.initial_state_sha256,
        "contract_version": log.contract_version,
        "model_version": log.model_version,
        "entries": [
            {
                "sequence": item.sequence,
                "identity": item.identity,
                "input_class": item.input_class,
                "owner": item.owner,
                "at_common": _time_token(item.at_common),
                "payload": item.payload,
                "participants": item.participants,
                "logical_order": item.logical_order,
                "commutative": item.commutative,
            }
            for item in log.entries
        ],
    }


def replay_log_digest(log: ReplayLog) -> str:
    """Calculate the SHA-256 digest of a replay log's canonical immutable content."""
    encoded = json.dumps(
        _replay_log_payload(log), sort_keys=True, separators=(",", ":"),
    ).encode("utf-8")
    return hashlib.sha256(encoded).hexdigest()


def build_replay_log(
    *,
    replay_id: str,
    rom_sha256: str,
    profile: str,
    initial_state_sha256: str,
    contract_version: str,
    model_version: str,
    entries: tuple[ReplayLogEntry, ...],
) -> ReplayLog:
    """Construct a replay log with a digest derived from all identity and entry fields."""
    provisional = ReplayLog(
        replay_id, rom_sha256, profile, initial_state_sha256,
        contract_version, model_version, entries, "",
    )
    return ReplayLog(
        provisional.replay_id, provisional.rom_sha256, provisional.profile,
        provisional.initial_state_sha256, provisional.contract_version,
        provisional.model_version, provisional.entries,
        replay_log_digest(provisional),
    )


def _validate_replay_log(log: object, state: "MachineState") -> str | None:
    """Validate log identity, immutable content, digest, and cursor-prefix agreement."""
    if not isinstance(log, ReplayLog):
        return "snapshot has no immutable replay log"
    if any(type(value) is not str or not value.strip() for value in (
        log.replay_id, log.profile, log.contract_version, log.model_version,
    )):
        return "invalid replay log identity/version"
    if any(
        type(value) is not str or re.fullmatch(r"[0-9a-f]{64}", value) is None
        for value in (log.rom_sha256, log.initial_state_sha256, log.digest)
    ):
        return "invalid replay log hash"
    if type(log.entries) is not tuple:
        return "invalid replay log entries"
    identities = set()
    previous_time = None
    for sequence, item in enumerate(log.entries, start=1):
        if (
            not isinstance(item, ReplayLogEntry)
            or type(item.sequence) is not int or item.sequence != sequence
            or any(type(value) is not str or not value.strip() for value in (
                item.identity, item.input_class, item.owner, item.payload,
            ))
            or not _exact(item.at_common)
            or type(item.participants) is not tuple or not item.participants
            or any(type(name) is not str or not name.strip() for name in item.participants)
            or len(set(item.participants)) != len(item.participants)
            or (item.logical_order is not None and (
                type(item.logical_order) is not int or item.logical_order < 0
            ))
            or type(item.commutative) is not bool
        ):
            return "invalid replay log entry"
        if item.identity in identities:
            return "duplicate replay input identity"
        identities.add(item.identity)
        if previous_time is not None and item.at_common < previous_time:
            return "replay log timestamps decrease"
        previous_time = item.at_common
    if replay_log_digest(log) != log.digest:
        return "replay log digest mismatch"
    if (
        log.profile != state.profile
        or log.model_version != state.model_version
        or log.replay_id != state.replay_id
    ):
        return "replay log identity/profile/model mismatch"
    if type(state.causal_line_id) is not str or not state.causal_line_id.strip():
        return "invalid causal line identity"
    if type(state.input_cursor) is not int or not 0 <= state.input_cursor <= len(log.entries):
        return "replay cursor outside accepted log"
    expected_prefix = tuple(
        item.identity for item in log.entries[:state.input_cursor]
    )
    if state.consumed_input_ids != expected_prefix:
        return "consumed-input ledger does not match replay cursor prefix"
    if (
        type(state.consumed_input_effects) is not tuple
        or len(state.consumed_input_effects) != state.input_cursor
    ):
        return "consumed-input effect ledger does not match replay cursor"
    transactions = {item.identity: item for item in state.transactions}
    for input_identity, effect in zip(expected_prefix, state.consumed_input_effects):
        if (
            not isinstance(effect, ReplayInputEffect)
            or effect.input_identity != input_identity
            or type(effect.effect_identity) is not str
            or not effect.effect_identity.strip()
            or effect.disposition not in ("committed", "pending_transaction")
        ):
            return "invalid consumed-input effect record"
        if effect.disposition == "committed":
            if effect.transaction_identity is not None:
                if type(effect.transaction_identity) is not str or not effect.transaction_identity.strip():
                    return "invalid committed-effect transaction identity"
                transaction = transactions.get(effect.transaction_identity)
                if transaction is None or effect.effect_identity not in transaction.committed_effects:
                    return "committed input effect is absent from its transaction ledger"
        else:
            if type(effect.transaction_identity) is not str or not effect.transaction_identity.strip():
                return "pending input effect lacks transaction identity"
            transaction = transactions.get(effect.transaction_identity)
            if transaction is None or effect.effect_identity not in transaction.pending_effects:
                return "pending input effect is not represented by an active transaction"
    return None


@dataclass(frozen=True)
class MachineState:
    profile: str
    model_version: str
    domains: tuple[DomainState, ...]
    watermark: Fraction | None
    deadlines: tuple[DeadlineRecord, ...]
    transactions: tuple[TransactionRecord, ...]
    interrupts: InterruptRecord
    input_cursor: int
    replay_id: str = "replay-default"
    causal_line_id: str = "line-root"
    consumed_input_ids: tuple[str, ...] = ()
    consumed_input_effects: tuple[ReplayInputEffect, ...] = ()
    replay_log: ReplayLog | None = None


@dataclass(frozen=True)
class SnapshotArtifact:
    profile: str
    model_version: str
    state: MachineState
    replay_log: ReplayLog | None = None


@dataclass(frozen=True)
class SnapshotEvaluation:
    code: SnapshotCode
    active_state: MachineState
    artifact: SnapshotArtifact | None = None
    restored_state: MachineState | None = None
    detail: str = ""


def _exact(value: object) -> bool:
    """Accept exact integer/rational coordinates and reject float/bool values."""
    return type(value) is int or type(value) is Fraction


def _unique_strings(values: tuple[str, ...]) -> bool:
    """Validate an immutable, nonblank, duplicate-free identity collection."""
    return (
        type(values) is tuple
        and all(type(value) is str and value.strip() for value in values)
        and len(set(values)) == len(values)
    )


def _optional_nonblank_text(value: object) -> bool:
    """Accept absent optional diagnostics or a nonblank immutable text value."""
    return value is None or (type(value) is str and bool(value.strip()))


def _validate_state(state: object) -> str | None:
    """Validate every component and partial-effect ledger before capture/restore."""
    if not isinstance(state, MachineState):
        return "invalid machine state"
    if any(type(value) is not str or not value.strip() for value in (state.profile, state.model_version)):
        return "invalid profile/version"
    if type(state.domains) is not tuple or type(state.deadlines) is not tuple or type(state.transactions) is not tuple:
        return "invalid state collections"
    if state.watermark is not None and not _exact(state.watermark):
        return "invalid watermark"
    if type(state.input_cursor) is not int or state.input_cursor < 0:
        return "invalid replay cursor"
    if type(state.replay_id) is not str or not state.replay_id.strip():
        return "invalid replay identity"
    if type(state.causal_line_id) is not str or not state.causal_line_id.strip():
        return "invalid causal line identity"
    if not _unique_strings(state.consumed_input_ids):
        return "invalid consumed-input ledger"
    domain_names = set()
    for domain in state.domains:
        if not isinstance(domain, DomainState) or type(domain.name) is not str or not domain.name.strip() or domain.name in domain_names:
            return "invalid domain identity"
        domain_names.add(domain.name)
        if not _exact(domain.progress_common) or not _exact(domain.residual):
            return "invalid domain coordinate"
    deadline_ids = set()
    for deadline in state.deadlines:
        if not isinstance(deadline, DeadlineRecord) or type(deadline.identity) is not str or not deadline.identity.strip() or deadline.identity in deadline_ids:
            return "invalid deadline identity"
        deadline_ids.add(deadline.identity)
        if type(deadline.generation) is not int or deadline.generation < 0 or not _exact(deadline.at_common) or not isinstance(deadline.state, DeadlineState):
            return "invalid deadline descriptor"
        if not _unique_strings(deadline.committed_effects) or not _unique_strings(deadline.pending_effects):
            return "invalid deadline effect ledger"
        if set(deadline.committed_effects).intersection(deadline.pending_effects):
            return "overlapping deadline effect ledger"
        if deadline.state in (DeadlineState.SCHEDULED, DeadlineState.CLAIMED) and deadline.committed_effects:
            return "pre-dispatch deadline contains committed effects"
        if deadline.state is DeadlineState.COMPLETED and deadline.pending_effects:
            return "completed deadline has pending effects"
        if not _optional_nonblank_text(deadline.error):
            return "invalid deadline error metadata"
        if deadline.state is DeadlineState.FAILED and (type(deadline.error) is not str or not deadline.error.strip()):
            return "failed deadline lacks error"
    transaction_ids = set()
    for tx in state.transactions:
        if not isinstance(tx, TransactionRecord) or type(tx.identity) is not str or not tx.identity.strip() or tx.identity in transaction_ids:
            return "invalid transaction identity"
        transaction_ids.add(tx.identity)
        if type(tx.generation) is not int or tx.generation < 0 or not isinstance(tx.state, TransactionState) or not _exact(tx.progress_common) or not _exact(tx.admitted_at_common):
            return "invalid transaction descriptor"
        if tx.next_marker is not None and (
            type(tx.next_marker) is not str or not tx.next_marker.strip()
        ):
            return "invalid transaction next marker"
        if tx.state in (TransactionState.COMPLETED, TransactionState.CANCELLED) and tx.next_marker is not None:
            return "terminal transaction retains a next marker"
        if tx.wait_source is not None and (type(tx.wait_source) is not str or not tx.wait_source.strip()):
            return "invalid wait source"
        if not _optional_nonblank_text(tx.error):
            return "invalid transaction error metadata"
        if type(tx.sampled) is not tuple or any(
            type(pair) is not tuple or len(pair) != 2 or type(pair[0]) is not str
            or not pair[0].strip() or type(pair[1]) is not str
            for pair in tx.sampled
        ):
            return "invalid sample ledger"
        if len({pair[0] for pair in tx.sampled}) != len(tx.sampled):
            return "duplicate sample marker"
        if not _unique_strings(tx.committed_effects) or not _unique_strings(tx.pending_effects):
            return "invalid transaction effect ledger"
        if set(tx.committed_effects).intersection(tx.pending_effects):
            return "overlapping transaction effects"
        if tx.state is TransactionState.CREATED and tx.progress_common != tx.admitted_at_common:
            return "created transaction has consumed temporal progress"
        if tx.state is TransactionState.CREATED and (tx.sampled or tx.committed_effects):
            return "created transaction contains already-applied markers"
        if tx.state is TransactionState.WAITING and (tx.wait_source is None or not tx.wait_source.strip()):
            return "waiting transaction lacks wait source"
        if tx.state is TransactionState.READY and tx.next_marker is None:
            return "ready transaction lacks reached marker"
        if tx.state is TransactionState.COMPLETED and tx.pending_effects:
            return "completed transaction has pending effects"
        if tx.state is TransactionState.FAILED and (type(tx.error) is not str or not tx.error.strip()):
            return "failed transaction lacks error"
    replay_error = _validate_replay_log(state.replay_log, state)
    if replay_error is not None:
        return replay_error
    irq = state.interrupts
    if not isinstance(irq, InterruptRecord):
        return "invalid interrupt state"
    if any(type(flag) is not bool for flag in (irq.int_level, irq.nmi_level, irq.nmi_edge_pending, irq.acknowledge_active)):
        return "invalid interrupt flags"
    if irq.accepted not in (None, "INT", "NMI") or (
        irq.vector_sampled is not None
        and (type(irq.vector_sampled) is not str or not irq.vector_sampled.strip())
    ):
        return "invalid interrupt sample"
    if (irq.acknowledge_active or irq.vector_sampled is not None) and irq.accepted != "INT":
        return "active acknowledge/vector sample requires accepted INT"
    if not isinstance(irq.device_effect_presence, AckPresence) or not isinstance(irq.device_effect_commit, AckCommit):
        return "invalid acknowledge effect state"
    if irq.commit_at_common is not None and not _exact(irq.commit_at_common):
        return "invalid acknowledge commit coordinate"
    if irq.device_effect_presence is AckPresence.NONE and irq.device_effect_commit is not AckCommit.NOT_APPLICABLE:
        return "ack commit exists without device effect"
    if irq.device_effect_presence is AckPresence.NONE and irq.commit_at_common is not None:
        return "ack commit coordinate exists without device effect"
    if irq.device_effect_presence is AckPresence.PRESENT and irq.device_effect_commit is AckCommit.NOT_APPLICABLE:
        return "present device effect lacks commit state"
    if irq.device_effect_commit is AckCommit.COMMITTED and irq.device_effect_presence is not AckPresence.PRESENT:
        return "committed effect lacks known presence"
    if irq.device_effect_commit is AckCommit.PENDING and not irq.acknowledge_active:
        return "pending acknowledge commit requires active acknowledge"
    if (
        irq.device_effect_commit is AckCommit.PENDING
        and irq.commit_at_common is not None
        and state.watermark is not None
        and irq.commit_at_common <= state.watermark
    ):
        return "pending acknowledge commit is at/before closed watermark"
    return None


def capture(state: MachineState) -> SnapshotEvaluation:
    """Capture a supported immutable cut; unsupported replay composition produces no artifact."""
    if isinstance(state, MachineState) and state.replay_log is None:
        return SnapshotEvaluation(
            SnapshotCode.UNSUPPORTED, state,
            detail="replay log is unavailable for the requested causal cut",
        )
    invalid = _validate_state(state)
    if invalid:
        return SnapshotEvaluation(SnapshotCode.INVALID_INPUT, state, detail=invalid)
    irq = state.interrupts
    ambiguous = irq.acknowledge_active and (
        irq.device_effect_presence is AckPresence.UNKNOWN
        or (
            irq.device_effect_presence is AckPresence.PRESENT
            and (
                irq.device_effect_commit is AckCommit.UNKNOWN
                or (irq.device_effect_commit is AckCommit.PENDING and irq.commit_at_common is None)
            )
        )
    )
    if ambiguous:
        return SnapshotEvaluation(
            SnapshotCode.UNSUPPORTED,
            state,
            detail="INT acknowledge effect presence/commit boundary is UNKNOWN",
        )
    artifact = SnapshotArtifact(state.profile, state.model_version, state, state.replay_log)
    return SnapshotEvaluation(SnapshotCode.OK, state, artifact=artifact)


def restore(
    active_state: MachineState,
    artifact: SnapshotArtifact,
    *,
    expected_profile: str,
    expected_version: str,
) -> SnapshotEvaluation:
    """Validate the complete artifact before exposing the restored machine state."""
    invalid = _validate_state(active_state)
    if invalid:
        return SnapshotEvaluation(SnapshotCode.INVALID_INPUT, active_state, detail=invalid)
    if not isinstance(artifact, SnapshotArtifact) or _validate_state(artifact.state) is not None:
        return SnapshotEvaluation(SnapshotCode.INCOMPATIBLE, active_state, detail="snapshot artifact is invalid")
    if (
        type(expected_profile) is not str or not expected_profile.strip()
        or type(expected_version) is not str or not expected_version.strip()
    ):
        return SnapshotEvaluation(SnapshotCode.INVALID_INPUT, active_state, detail="invalid expected profile/version")
    if artifact.profile != expected_profile or artifact.model_version != expected_version:
        return SnapshotEvaluation(SnapshotCode.INCOMPATIBLE, active_state, detail="snapshot profile/model version mismatch")
    if artifact.replay_log != artifact.state.replay_log:
        return SnapshotEvaluation(SnapshotCode.INCOMPATIBLE, active_state, detail="artifact replay log diverges from state reference")
    if artifact.state.profile != artifact.profile or artifact.state.model_version != artifact.model_version:
        return SnapshotEvaluation(SnapshotCode.INCOMPATIBLE, active_state, detail="artifact metadata disagrees with state")
    if capture(artifact.state).code is not SnapshotCode.OK:
        return SnapshotEvaluation(SnapshotCode.INCOMPATIBLE, active_state, detail="artifact contains an unsupported causal cut")
    return SnapshotEvaluation(SnapshotCode.OK, active_state, artifact=artifact, restored_state=artifact.state)
