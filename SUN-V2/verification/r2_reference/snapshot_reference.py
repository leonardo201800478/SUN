"""Immutable causal-cut snapshot/restore oracle for R2-T11."""
from __future__ import annotations
from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction
import hashlib
import json
import re

from replay_reference import InputContract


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
class PhaseRelationRecord:
    """Profile-owned strict phase relation preserved with the snapshot cut."""

    relation_id: str
    profile: str
    profile_revision: str
    scopes: tuple[str, ...]
    source_domains: tuple[str, ...]
    phases: tuple[int, ...]
    precedes: tuple[tuple[int, int], ...]


@dataclass(frozen=True)
class PhaseEvidenceBindingRecord:
    """Registered provenance binding for a phase observation."""

    evidence_id: str
    relation_id: str
    profile: str
    profile_revision: str
    scopes: tuple[str, ...]
    source: str
    source_domain: str


@dataclass(frozen=True)
class DeadlineRecord:
    identity: str
    generation: int
    at_common: Fraction
    state: DeadlineState
    committed_effects: tuple[str, ...] = ()
    pending_effects: tuple[str, ...] = ()
    error: str | None = None
    owner: str = "cpu"
    effect_identity: str = "effect-default"
    commutative: bool = False
    phase_order: int | None = None
    phase_evidence: str | None = None
    microstep: int = 0
    phase_relation_id: str | None = None
    phase_profile: str | None = None
    phase_profile_revision: str | None = None


@dataclass(frozen=True)
class CancellationRecord:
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


class WaitSource(str, Enum):
    AUTOMATIC_TW = "automatic_tw"
    EXTERNAL_WAIT = "external_wait"
    FIXTURE_WAIT = "fixture_wait"
    UNKNOWN = "unknown"


class WaitCycleState(str, Enum):
    WAITING = "WAITING"
    RUNNING = "RUNNING"


@dataclass(frozen=True)
class PendingMicrostepRecord:
    identity: str
    owner: str
    obligation_identity: str
    generation: int
    at_common: Fraction
    microstep: int
    causal_line_id: str


@dataclass(frozen=True)
class WaitSampleRecord:
    identity: str
    point: str
    at_common: Fraction
    active: bool | None


@dataclass(frozen=True)
class WaitCycleRecord:
    source: WaitSource
    automatic_tw_required: int
    automatic_tw_consumed: int
    external_tw_consumed: int
    samples: tuple[WaitSampleRecord, ...]
    state: WaitCycleState
    next_sample_point: str | None
    token: str
    progress_common: Fraction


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
    wait_cycle: WaitCycleRecord | None = None


class InterruptLine(str, Enum):
    INT = "INT"
    NMI = "NMI"


class InterruptTransitionState(str, Enum):
    FUTURE = "future"
    APPLIED = "applied"


@dataclass(frozen=True)
class InterruptTransition:
    identity: str
    line: InterruptLine
    level: bool
    at_common: Fraction
    state: InterruptTransitionState


@dataclass(frozen=True)
class DeviceAckEffect:
    device_identity: str
    effect_identity: str
    presence: AckPresence
    commit: AckCommit
    commit_at_common: Fraction | None = None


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
    iff1: bool = False
    iff2: bool = False
    ei_delay: int = 0
    transitions: tuple[InterruptTransition, ...] = ()
    last_sample_boundary: Fraction | None = None
    acknowledge_started: bool = False
    device_effects: tuple[DeviceAckEffect, ...] = ()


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
    entries_by_time = {}
    contracts_by_class = {
        contract.input_class: contract for contract in state.input_contracts
    }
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
            or item.owner not in item.participants
            or (item.logical_order is not None and (
                type(item.logical_order) is not int or item.logical_order < 0
            ))
            or type(item.commutative) is not bool
        ):
            return "invalid replay log entry"
        contract = contracts_by_class.get(item.input_class)
        if (
            contract is None
            or set(item.participants) != set(contract.participants)
        ):
            return "replay entry diverges from profile input-class participant contract"
        if item.identity in identities:
            return "duplicate replay input identity"
        identities.add(item.identity)
        if previous_time is not None and item.at_common < previous_time:
            return "replay log timestamps decrease"
        previous_time = item.at_common
        entries_by_time.setdefault(item.at_common, []).append(item)
    for group in entries_by_time.values():
        if len(group) < 2:
            continue
        if all(item.commutative for item in group):
            keys = tuple(
                (item.logical_order if item.logical_order is not None else -1, item.identity)
                for item in group
            )
            if keys != tuple(sorted(keys)):
                return "commutative same-time replay entries are not in canonical order"
        else:
            orders = tuple(item.logical_order for item in group)
            if (
                any(order is None for order in orders)
                or len(set(orders)) != len(orders)
                or orders != tuple(sorted(orders))
            ):
                return "noncommutative same-time replay entries lack a unique logical order"
    if replay_log_digest(log) != log.digest:
        return "replay log digest mismatch"
    if (
        log.profile != state.profile
        or log.model_version != state.model_version
        or log.replay_id != state.replay_id
        or log.rom_sha256 != state.rom_sha256
        or log.initial_state_sha256 != state.initial_state_sha256
        or log.contract_version != state.contract_version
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
            if (
                transaction is None
                or transaction.state in (TransactionState.COMPLETED, TransactionState.CANCELLED)
                or effect.effect_identity not in transaction.pending_effects
            ):
                return "pending input effect is not represented by an active transaction"
    return None


@dataclass(frozen=True)
class ComponentStatePayload:
    component_identity: str
    component_kind: str
    profile: str
    profile_revision: str
    payload_version: str
    payload_bytes: bytes
    payload_sha256: str


def build_component_payload(
    *,
    component_identity: str,
    component_kind: str,
    profile: str,
    profile_revision: str,
    payload_version: str,
    payload_bytes: bytes,
) -> ComponentStatePayload:
    """Build an opaque, versioned component payload with an exact content digest."""
    digest = hashlib.sha256(payload_bytes).hexdigest()
    return ComponentStatePayload(
        component_identity, component_kind, profile, profile_revision,
        payload_version, payload_bytes, digest,
    )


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
    rom_sha256: str = "1111111111111111111111111111111111111111111111111111111111111111"
    initial_state_sha256: str = "2222222222222222222222222222222222222222222222222222222222222222"
    contract_version: str = "R1-v0.3.22"
    pending_cancellations: tuple[CancellationRecord, ...] = ()
    profile_revision: str = "SMS-NTSC-ABSTRACT-R2-1"
    required_components: tuple[str, ...] = (
        "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
    )
    component_payloads: tuple[ComponentStatePayload, ...] = ()
    pending_microsteps: tuple[PendingMicrostepRecord, ...] = ()
    # Profile-revision-owned input classes and their exact participant sets.
    input_contracts: tuple[InputContract, ...] = ()
    phase_relations: tuple[PhaseRelationRecord, ...] = ()
    phase_evidence_bindings: tuple[PhaseEvidenceBindingRecord, ...] = ()


@dataclass(frozen=True)
class SnapshotArtifact:
    profile: str
    model_version: str
    state: MachineState
    replay_log: ReplayLog | None = None
    profile_revision: str | None = None


@dataclass(frozen=True)
class RestoreOperationRecord:
    restore_operation_id: str
    snapshot_fingerprint: str
    parent_causal_line_id: str
    restored_causal_line_id: str


@dataclass(frozen=True)
class RestoreRegistry:
    operations: tuple[RestoreOperationRecord, ...] = ()


@dataclass(frozen=True)
class LineToken:
    identity: str
    generation: int
    causal_line_id: str


def validate_line_token(state: MachineState, token: LineToken) -> bool:
    """Accept a progress/deadline token only on the causal line that issued it."""
    return (
        isinstance(state, MachineState)
        and isinstance(token, LineToken)
        and type(token.identity) is str and bool(token.identity.strip())
        and type(token.generation) is int and token.generation >= 0
        and type(token.causal_line_id) is str and bool(token.causal_line_id.strip())
        and token.causal_line_id == state.causal_line_id
    )


def _snapshot_fingerprint(artifact: SnapshotArtifact) -> str:
    """Fingerprint the immutable reference artifact for restore retry identity."""
    return hashlib.sha256(repr(artifact).encode("utf-8")).hexdigest()


def _restored_line_id(
    restore_operation_id: str, parent_causal_line_id: str, snapshot_fingerprint: str,
) -> str:
    """Derive a deterministic child line identity from operation, parent, and snapshot."""
    material = "\\0".join((
        restore_operation_id, parent_causal_line_id, snapshot_fingerprint,
    )).encode("utf-8")
    return "line-" + hashlib.sha256(material).hexdigest()


def _validate_restore_registry(registry: object) -> str | None:
    """Validate unique restore-operation IDs and their immutable lineage records."""
    if not isinstance(registry, RestoreRegistry) or type(registry.operations) is not tuple:
        return "invalid restore registry"
    seen = set()
    child_lines = set()
    for record in registry.operations:
        if (
            not isinstance(record, RestoreOperationRecord)
            or any(type(value) is not str or not value.strip() for value in (
                record.restore_operation_id, record.parent_causal_line_id,
                record.restored_causal_line_id,
            ))
            or type(record.snapshot_fingerprint) is not str
            or re.fullmatch(r"[0-9a-f]{64}", record.snapshot_fingerprint) is None
            or not record.restored_causal_line_id.startswith("line-")
            or record.restore_operation_id in seen
        ):
            return "invalid restore operation record"
        expected_line = _restored_line_id(
            record.restore_operation_id,
            record.parent_causal_line_id,
            record.snapshot_fingerprint,
        )
        if (
            record.restored_causal_line_id != expected_line
            or record.restored_causal_line_id in child_lines
        ):
            return "restore registry child line does not match its authenticated lineage"
        seen.add(record.restore_operation_id)
        child_lines.add(record.restored_causal_line_id)
    return None


@dataclass(frozen=True)
class SnapshotEvaluation:
    code: SnapshotCode
    active_state: MachineState
    artifact: SnapshotArtifact | None = None
    restored_state: MachineState | None = None
    detail: str = ""
    restore_registry: RestoreRegistry = RestoreRegistry()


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


def _phase_registry_error(state: MachineState) -> str | None:
    """Validate the immutable profile-owned phase relation and evidence registry."""
    if type(state.phase_relations) is not tuple or type(state.phase_evidence_bindings) is not tuple:
        return "invalid profile phase registry collections"
    relation_ids = set()
    relations = {}
    for relation in state.phase_relations:
        if (
            not isinstance(relation, PhaseRelationRecord)
            or type(relation.relation_id) is not str or not relation.relation_id.strip()
            or relation.relation_id in relation_ids
            or relation.profile != state.profile
            or relation.profile_revision != state.profile_revision
            or not relation.scopes
            or not _unique_strings(relation.scopes)
            or not relation.source_domains
            or not _unique_strings(relation.source_domains)
            or type(relation.phases) is not tuple
            or not relation.phases
            or any(type(value) is not int for value in relation.phases)
            or len(set(relation.phases)) != len(relation.phases)
            or type(relation.precedes) is not tuple
        ):
            return "invalid or incompatible profile phase relation"
        relation_ids.add(relation.relation_id)
        relations[relation.relation_id] = relation
        edges = set()
        for edge in relation.precedes:
            if (
                type(edge) is not tuple or len(edge) != 2
                or any(type(value) is not int for value in edge)
                or edge[0] not in relation.phases or edge[1] not in relation.phases
                or edge[0] == edge[1] or edge in edges
            ):
                return "invalid profile phase edge"
            edges.add(edge)
        if any((right, left) in edges for left, right in edges):
            return "profile phase relation is asymmetric"
        for left, middle in edges:
            for start, right in edges:
                if middle == start and (left, right) not in edges:
                    return "profile phase relation is not transitive"
    evidence_ids = set()
    for binding in state.phase_evidence_bindings:
        if (
            not isinstance(binding, PhaseEvidenceBindingRecord)
            or type(binding.relation_id) is not str or not binding.relation_id.strip()
        ):
            return "invalid phase evidence relation identity"
        relation = relations.get(binding.relation_id)
        if (
            relation is None
            or type(binding.evidence_id) is not str or not binding.evidence_id.strip()
            or binding.evidence_id in evidence_ids
            or binding.profile != state.profile
            or binding.profile_revision != state.profile_revision
            or not binding.scopes
            or not _unique_strings(binding.scopes)
            or not set(binding.scopes).issubset(relation.scopes)
            or type(binding.source) is not str or not binding.source.strip()
            or type(binding.source_domain) is not str or not binding.source_domain.strip()
            or binding.source_domain not in relation.source_domains
        ):
            return "invalid or incompatible profile phase evidence binding"
        evidence_ids.add(binding.evidence_id)
    return None


def _phase_observation_error(
    state: MachineState,
    *,
    relation_id: str | None,
    phase_order: int | None,
    evidence_id: str | None,
    phase_profile: str | None,
    phase_profile_revision: str | None,
    scope: str,
) -> str | None:
    """Require each bound snapshot phase observation to match its profile registry."""
    if relation_id is None:
        if (
            phase_order is not None or evidence_id is not None
            or phase_profile is not None or phase_profile_revision is not None
        ):
            return "phase observation lacks a profile-owned relation binding"
        return None
    if (
        type(relation_id) is not str or not relation_id.strip()
        or type(phase_order) is not int
        or type(evidence_id) is not str or not evidence_id.strip()
        or phase_profile != state.profile
        or phase_profile_revision != state.profile_revision
    ):
        return "invalid phase observation provenance"
    relation = next(
        (item for item in state.phase_relations if item.relation_id == relation_id),
        None,
    )
    binding = next(
        (item for item in state.phase_evidence_bindings
         if item.evidence_id == evidence_id),
        None,
    )
    if (
        relation is None or binding is None
        or relation.profile != state.profile
        or relation.profile_revision != state.profile_revision
        or scope not in relation.scopes
        or phase_order not in relation.phases
        or binding.relation_id != relation_id
        or binding.profile != state.profile
        or binding.profile_revision != state.profile_revision
        or scope not in binding.scopes
    ):
        return "phase observation is not bound to a compatible profile relation"
    return None


def _validate_state(
    state: object, *, allow_missing_replay_log: bool = False,
    allow_missing_required_components: bool = False,
) -> str | None:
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
    if any(
        type(value) is not str or re.fullmatch(r"[0-9a-f]{64}", value) is None
        for value in (state.rom_sha256, state.initial_state_sha256)
    ) or type(state.contract_version) is not str or not state.contract_version.strip():
        return "invalid replay ROM/initial-state/contract identity"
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
    if type(state.pending_cancellations) is not tuple:
        return "invalid pending cancellation collection"
    if type(state.pending_microsteps) is not tuple:
        return "invalid pending microstep collection"
    microstep_ids = set()
    for microstep in state.pending_microsteps:
        if (
            not isinstance(microstep, PendingMicrostepRecord)
            or any(type(value) is not str or not value.strip() for value in (
                microstep.identity, microstep.owner,
                microstep.obligation_identity, microstep.causal_line_id,
            ))
            or microstep.identity in microstep_ids
            or type(microstep.generation) is not int or microstep.generation < 0
            or not _exact(microstep.at_common)
            or type(microstep.microstep) is not int or microstep.microstep < 0
            or microstep.causal_line_id != state.causal_line_id
            or (state.watermark is not None and microstep.at_common <= state.watermark)
        ):
            return "invalid, stale or cross-line pending microstep"
        microstep_ids.add(microstep.identity)
    if (
        type(state.profile_revision) is not str or not state.profile_revision.strip()
        or type(state.required_components) is not tuple
        or not state.required_components
        or any(type(name) is not str or not name.strip() for name in state.required_components)
        or len(set(state.required_components)) != len(state.required_components)
        or type(state.component_payloads) is not tuple
    ):
        return "invalid profile revision or component payload collection"
    component_ids = set()
    for payload in state.component_payloads:
        if (
            not isinstance(payload, ComponentStatePayload)
            or any(type(value) is not str or not value.strip() for value in (
                payload.component_identity, payload.component_kind,
                payload.profile, payload.profile_revision, payload.payload_version,
            ))
            or payload.component_identity in component_ids
            or payload.profile != state.profile
            or payload.profile_revision != state.profile_revision
            or payload.payload_version != "1"
            or type(payload.payload_bytes) is not bytes
            or not payload.payload_bytes
            or type(payload.payload_sha256) is not str
            or re.fullmatch(r"[0-9a-f]{64}", payload.payload_sha256) is None
            or hashlib.sha256(payload.payload_bytes).hexdigest() != payload.payload_sha256
        ):
            return "invalid or incompatible versioned component payload"
        component_ids.add(payload.component_identity)
    if (
        not allow_missing_required_components
        and not set(state.required_components).issubset(component_ids)
    ):
        return "required component payload is missing"
    phase_registry_error = _phase_registry_error(state)
    if phase_registry_error is not None:
        return phase_registry_error
    if type(state.input_contracts) is not tuple:
        return "invalid profile input-contract collection"
    input_classes = set()
    for contract in state.input_contracts:
        if (
            not isinstance(contract, InputContract)
            or type(contract.input_class) is not str
            or not contract.input_class.strip()
            or contract.input_class in input_classes
            or type(contract.participants) is not tuple
            or not contract.participants
            or any(type(name) is not str or not name.strip() for name in contract.participants)
            or len(set(contract.participants)) != len(contract.participants)
        ):
            return "invalid or duplicate profile input contract"
        input_classes.add(contract.input_class)

    deadline_keys = set()
    deadlines_by_identity = {}
    effect_identities = set()
    for deadline in state.deadlines:
        if (
            not isinstance(deadline, DeadlineRecord)
            or type(deadline.identity) is not str or not deadline.identity.strip()
            or type(deadline.owner) is not str or not deadline.owner.strip()
            or type(deadline.effect_identity) is not str or not deadline.effect_identity.strip()
        ):
            return "invalid deadline identity/owner/effect"
        key = (deadline.identity, deadline.generation)
        if key in deadline_keys:
            return "duplicate deadline identity/generation"
        deadline_keys.add(key)
        deadlines_by_identity.setdefault(deadline.identity, []).append(deadline)
        if deadline.effect_identity in effect_identities:
            return "duplicate deadline effect identity"
        effect_identities.add(deadline.effect_identity)
        if (
            type(deadline.generation) is not int or deadline.generation < 0
            or not _exact(deadline.at_common)
            or not isinstance(deadline.state, DeadlineState)
            or type(deadline.commutative) is not bool
            or type(deadline.microstep) is not int or deadline.microstep < 0
            or (deadline.phase_order is not None and (
                type(deadline.phase_order) is not int
            ))
            or (deadline.phase_evidence is not None and (
                type(deadline.phase_evidence) is not str or not deadline.phase_evidence.strip()
            ))
            or ((deadline.phase_order is None) != (deadline.phase_evidence is None))
            or (deadline.phase_relation_id is not None and (
                type(deadline.phase_relation_id) is not str or not deadline.phase_relation_id.strip()
            ))
            or (deadline.phase_profile is not None and (
                type(deadline.phase_profile) is not str or not deadline.phase_profile.strip()
            ))
            or (deadline.phase_profile_revision is not None and (
                type(deadline.phase_profile_revision) is not str
                or not deadline.phase_profile_revision.strip()
            ))
            or ((deadline.phase_relation_id is None) != (deadline.phase_profile is None))
            or ((deadline.phase_relation_id is None) != (deadline.phase_profile_revision is None))
            or (deadline.phase_relation_id is not None and (
                deadline.phase_order is None or deadline.phase_evidence is None
            ))
        ):
            return "invalid deadline descriptor/causal metadata"
        phase_error = _phase_observation_error(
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
        if not _unique_strings(deadline.committed_effects) or not _unique_strings(deadline.pending_effects):
            return "invalid deadline effect ledger"
        if set(deadline.committed_effects).intersection(deadline.pending_effects):
            return "overlapping deadline effect ledger"
        if deadline.state in (
            DeadlineState.SCHEDULED, DeadlineState.CLAIMED,
        ) and deadline.committed_effects:
            return "pre-dispatch deadline contains committed effects"
        if (
            state.watermark is not None
            and deadline.state is DeadlineState.SCHEDULED
            and deadline.at_common <= state.watermark
        ):
            return "scheduled/cancel-pending deadline is at/before closed watermark"
        if deadline.state in (DeadlineState.CANCELLED, DeadlineState.SUPERSEDED) and deadline.committed_effects:
            return "cancelled or superseded deadline contains committed effects"
        if deadline.state is DeadlineState.COMPLETED and deadline.pending_effects:
            return "completed deadline has pending effects"
        if not _optional_nonblank_text(deadline.error):
            return "invalid deadline error metadata"
        if deadline.state is DeadlineState.FAILED and (type(deadline.error) is not str or not deadline.error.strip()):
            return "failed deadline lacks error"
    for identity, records in deadlines_by_identity.items():
        ordered = sorted(records, key=lambda item: item.generation)
        if len({item.generation for item in ordered}) != len(ordered):
            return "duplicate deadline generation"
        if any(
            item.state not in (
                DeadlineState.CANCELLED, DeadlineState.SUPERSEDED,
                DeadlineState.COMPLETED, DeadlineState.FAILED,
            )
            for item in ordered[:-1]
        ):
            return "older deadline generation is not terminal"
    pending_cancellation_keys = set()
    for cancellation in state.pending_cancellations:
        if (
            not isinstance(cancellation, CancellationRecord)
            or any(type(value) is not str or not value.strip() for value in (
                cancellation.owner, cancellation.identity,
            ))
            or type(cancellation.generation) is not int or cancellation.generation < 0
            or not _exact(cancellation.at_common)
            or (cancellation.microstep_level is not None and (
                type(cancellation.microstep_level) is not int or cancellation.microstep_level < 0
            ))
            or (cancellation.phase_order is not None and (
                type(cancellation.phase_order) is not int
            ))
            or (cancellation.phase_evidence is not None and (
                type(cancellation.phase_evidence) is not str or not cancellation.phase_evidence.strip()
            ))
            or ((cancellation.phase_order is None) != (cancellation.phase_evidence is None))
            or (cancellation.phase_relation_id is not None and (
                type(cancellation.phase_relation_id) is not str
                or not cancellation.phase_relation_id.strip()
            ))
            or (cancellation.phase_profile is not None and (
                type(cancellation.phase_profile) is not str
                or not cancellation.phase_profile.strip()
            ))
            or (cancellation.phase_profile_revision is not None and (
                type(cancellation.phase_profile_revision) is not str
                or not cancellation.phase_profile_revision.strip()
            ))
            or ((cancellation.phase_relation_id is None) != (cancellation.phase_profile is None))
            or ((cancellation.phase_relation_id is None) != (cancellation.phase_profile_revision is None))
            or (cancellation.phase_relation_id is not None and (
                cancellation.phase_order is None or cancellation.phase_evidence is None
            ))
        ):
            return "invalid pending cancellation descriptor"
        phase_error = _phase_observation_error(
            state,
            relation_id=cancellation.phase_relation_id,
            phase_order=cancellation.phase_order,
            evidence_id=cancellation.phase_evidence,
            phase_profile=cancellation.phase_profile,
            phase_profile_revision=cancellation.phase_profile_revision,
            scope="deadline_cancel_claim",
        )
        if phase_error is not None:
            return phase_error
        cancellation_key = (cancellation.identity, cancellation.generation)
        if cancellation_key in pending_cancellation_keys:
            return "duplicate pending cancellation identity/generation"
        pending_cancellation_keys.add(cancellation_key)
        deadline = next(
            (item for item in state.deadlines
             if (item.identity, item.generation) == cancellation_key),
            None,
        )
        if deadline is None or deadline.owner != cancellation.owner:
            return "pending cancellation does not reference its deadline owner/generation"
        if deadline.state is not DeadlineState.SCHEDULED:
            return "pending cancellation references a non-scheduled or terminal deadline"
        if cancellation.at_common > deadline.at_common:
            return "pending cancellation occurs after its deadline"
        if state.watermark is not None and cancellation.at_common <= state.watermark:
            return "pending cancellation is at/before closed admission watermark"
        if state.watermark is not None and state.watermark >= deadline.at_common:
            return "watermark closed through an unresolved suppressing cancellation"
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
        if tx.wait_source is not None and tx.wait_cycle is None:
            return "wait source string is not a complete WAIT/TW payload"
        if tx.wait_cycle is not None:
            wait = tx.wait_cycle
            if (
                not isinstance(wait, WaitCycleRecord)
                or not isinstance(wait.source, WaitSource)
                or not isinstance(wait.state, WaitCycleState)
                or any(type(value) is not int or value < 0 for value in (
                    wait.automatic_tw_required, wait.automatic_tw_consumed,
                    wait.external_tw_consumed,
                ))
                or wait.automatic_tw_consumed > wait.automatic_tw_required
                or type(wait.samples) is not tuple
                or type(wait.token) is not str or not wait.token.strip()
                or not _exact(wait.progress_common)
                or wait.progress_common != tx.progress_common
            ):
                return "invalid WAIT/TW cycle descriptor"
            if wait.source is WaitSource.AUTOMATIC_TW and wait.automatic_tw_required == 0:
                return "automatic TW source has no required TW budget"
            if wait.source is not WaitSource.AUTOMATIC_TW and wait.automatic_tw_required != 0:
                return "non-automatic WAIT source carries automatic TW budget"
            if tx.wait_source is not None and tx.wait_source != wait.source.value:
                return "legacy wait source disagrees with typed WAIT/TW source"
            sample_ids = set()
            for sample in wait.samples:
                if (
                    not isinstance(sample, WaitSampleRecord)
                    or type(sample.identity) is not str or not sample.identity.strip()
                    or sample.identity in sample_ids
                    or type(sample.point) is not str or not sample.point.strip()
                    or not _exact(sample.at_common)
                    or (sample.active is not None and type(sample.active) is not bool)
                ):
                    return "invalid WAIT/TW sample record"
                sample_ids.add(sample.identity)
            if wait.state is WaitCycleState.WAITING and (
                type(wait.next_sample_point) is not str or not wait.next_sample_point.strip()
            ):
                return "WAITING cycle lacks next sampling point"
            if wait.next_sample_point is not None and (
                type(wait.next_sample_point) is not str or not wait.next_sample_point.strip()
            ):
                return "invalid next WAIT/TW sampling point"
            if wait.source is WaitSource.UNKNOWN and any(
                sample.active is not None for sample in wait.samples
            ):
                return "UNKNOWN WAIT source was converted to a known signal level"
            if (
                (tx.state is TransactionState.WAITING)
                != (wait.state is WaitCycleState.WAITING)
            ):
                return "transaction and WAIT-cycle lifecycle states disagree"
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
        if tx.state is TransactionState.CANCELLED and tx.committed_effects:
            return "cancelled transaction contains committed effects"
        if tx.state is TransactionState.FAILED and (type(tx.error) is not str or not tx.error.strip()):
            return "failed transaction lacks error"
    replay_error = (
        None
        if allow_missing_replay_log and state.replay_log is None
        else _validate_replay_log(state.replay_log, state)
    )
    if replay_error is not None:
        return replay_error
    irq = state.interrupts
    if not isinstance(irq, InterruptRecord):
        return "invalid interrupt state"
    if any(type(flag) is not bool for flag in (
        irq.int_level, irq.nmi_level, irq.nmi_edge_pending,
        irq.acknowledge_active, irq.acknowledge_started, irq.iff1, irq.iff2,
    )):
        return "invalid interrupt flags"
    if type(irq.ei_delay) is not int or irq.ei_delay < 0:
        return "invalid EI delay"
    if irq.last_sample_boundary is not None and not _exact(irq.last_sample_boundary):
        return "invalid interrupt sample boundary"
    if type(irq.transitions) is not tuple:
        return "invalid interrupt transition ledger"
    transition_ids = set()
    for transition in irq.transitions:
        if (
            not isinstance(transition, InterruptTransition)
            or type(transition.identity) is not str or not transition.identity.strip()
            or transition.identity in transition_ids
            or not isinstance(transition.line, InterruptLine)
            or type(transition.level) is not bool
            or not _exact(transition.at_common)
            or not isinstance(transition.state, InterruptTransitionState)
        ):
            return "invalid interrupt transition"
        transition_ids.add(transition.identity)
        if transition.state is InterruptTransitionState.APPLIED and (
            irq.last_sample_boundary is None
            or transition.at_common > irq.last_sample_boundary
        ):
            return "applied interrupt transition is beyond sample boundary"
        if transition.state is InterruptTransitionState.FUTURE and (
            irq.last_sample_boundary is not None
            and transition.at_common <= irq.last_sample_boundary
        ):
            return "future interrupt transition is at/before sample boundary"
    if irq.accepted not in (None, "INT", "NMI") or (
        irq.vector_sampled is not None
        and (type(irq.vector_sampled) is not str or not irq.vector_sampled.strip())
    ):
        return "invalid interrupt sample"
    if (irq.acknowledge_active and not irq.acknowledge_started):
        return "active acknowledge has not been marked started"
    if (irq.acknowledge_started or irq.vector_sampled is not None) and irq.accepted != "INT":
        return "acknowledge/vector sample requires accepted INT"
    if not isinstance(irq.device_effect_presence, AckPresence) or not isinstance(irq.device_effect_commit, AckCommit):
        return "invalid acknowledge effect state"
    if type(irq.device_effects) is not tuple:
        return "invalid per-device acknowledge effect ledger"
    effect_ids = set()
    for effect in irq.device_effects:
        if (
            not isinstance(effect, DeviceAckEffect)
            or type(effect.device_identity) is not str or not effect.device_identity.strip()
            or type(effect.effect_identity) is not str or not effect.effect_identity.strip()
            or effect.effect_identity in effect_ids
            or not isinstance(effect.presence, AckPresence)
            or not isinstance(effect.commit, AckCommit)
            or (effect.commit_at_common is not None and not _exact(effect.commit_at_common))
        ):
            return "invalid per-device acknowledge effect"
        effect_ids.add(effect.effect_identity)
        if effect.presence is AckPresence.NONE and (
            effect.commit is not AckCommit.NOT_APPLICABLE or effect.commit_at_common is not None
        ):
            return "device commit exists without device effect"
        if effect.presence is AckPresence.PRESENT and effect.commit is AckCommit.NOT_APPLICABLE:
            return "present device effect lacks commit state"
        if effect.commit is AckCommit.COMMITTED and effect.presence is not AckPresence.PRESENT:
            return "committed device effect lacks known presence"
        if effect.commit is AckCommit.PENDING and not irq.acknowledge_active:
            return "pending device effect lacks active acknowledge"
        if (
            effect.commit is AckCommit.PENDING
            and effect.commit_at_common is not None
            and state.watermark is not None
            and effect.commit_at_common <= state.watermark
        ):
            return "pending device effect is at/before closed watermark"
    if irq.device_effect_presence is AckPresence.PRESENT and not irq.device_effects:
        return "present acknowledge effect lacks per-device ledger"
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
    # Per-device effects are authoritative for pending/commit boundaries.
    # Aggregate fields above remain a summary and must not mask per-device state.
    return None


def capture(state: MachineState) -> SnapshotEvaluation:
    """Capture a supported immutable cut after validating its complete structure."""
    invalid = _validate_state(
        state, allow_missing_replay_log=True,
        allow_missing_required_components=True,
    )
    if invalid:
        return SnapshotEvaluation(SnapshotCode.INVALID_INPUT, state, detail=invalid)
    if state.replay_log is None:
        return SnapshotEvaluation(
            SnapshotCode.UNSUPPORTED, state,
            detail="replay log is unavailable for the requested causal cut",
        )
    component_ids = {
        payload.component_identity for payload in state.component_payloads
    }
    if not set(state.required_components).issubset(component_ids):
        return SnapshotEvaluation(
            SnapshotCode.UNSUPPORTED, state,
            detail="one or more required component payloads are unavailable",
        )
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
        or any(
            effect.presence is AckPresence.UNKNOWN
            or effect.commit is AckCommit.UNKNOWN
            or (effect.commit is AckCommit.PENDING and effect.commit_at_common is None)
            for effect in irq.device_effects
        )
    )
    if ambiguous:
        return SnapshotEvaluation(
            SnapshotCode.UNSUPPORTED,
            state,
            detail="INT acknowledge effect presence/commit boundary is UNKNOWN",
        )
    artifact = SnapshotArtifact(state.profile, state.model_version, state, state.replay_log, state.profile_revision)
    return SnapshotEvaluation(SnapshotCode.OK, state, artifact=artifact)


def restore(
    active_state: MachineState,
    artifact: SnapshotArtifact,
    *,
    expected_profile: str,
    expected_version: str,
    restore_operation_id: str | None = None,
    parent_causal_line_id: str | None = None,
    registry: RestoreRegistry | None = None,
) -> SnapshotEvaluation:
    """Atomically restore as an idempotent operation or a distinct causal-line fork."""
    current_registry = registry if registry is not None else RestoreRegistry()
    if not isinstance(current_registry, RestoreRegistry):
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state,
            detail="invalid restore registry",
        )
    registry_error = _validate_restore_registry(current_registry)
    if registry_error is not None:
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state, detail=registry_error,
            restore_registry=current_registry,
        )
    invalid = _validate_state(active_state)
    if invalid:
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state, detail=invalid,
            restore_registry=current_registry,
        )
    if not isinstance(artifact, SnapshotArtifact) or _validate_state(artifact.state) is not None:
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="snapshot artifact is invalid",
            restore_registry=current_registry,
        )
    if (
        type(expected_profile) is not str or not expected_profile.strip()
        or type(expected_version) is not str or not expected_version.strip()
    ):
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state,
            detail="invalid expected profile/version",
            restore_registry=current_registry,
        )
    if (
        type(restore_operation_id) is not str or not restore_operation_id.strip()
        or type(parent_causal_line_id) is not str or not parent_causal_line_id.strip()
    ):
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state,
            detail="restore_operation_id and parent_causal_line_id are required",
            restore_registry=current_registry,
        )
    if parent_causal_line_id != artifact.state.causal_line_id:
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state,
            detail="restore parent line does not match snapshot source line",
            restore_registry=current_registry,
        )
    if artifact.profile != expected_profile or artifact.model_version != expected_version:
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="snapshot profile/model version mismatch",
            restore_registry=current_registry,
        )
    if (
        active_state.profile != artifact.profile
        or active_state.model_version != artifact.model_version
        or active_state.replay_id != artifact.state.replay_id
        or active_state.rom_sha256 != artifact.state.rom_sha256
        or active_state.initial_state_sha256 != artifact.state.initial_state_sha256
        or active_state.contract_version != artifact.state.contract_version
    ):
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="snapshot replay identity differs from active machine",
            restore_registry=current_registry,
        )
    if artifact.replay_log != artifact.state.replay_log:
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="artifact replay log diverges from state reference",
            restore_registry=current_registry,
        )
    if (
        artifact.profile_revision != artifact.state.profile_revision
        or artifact.state.profile_revision != active_state.profile_revision
    ):
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="snapshot profile revision mismatch",
            restore_registry=current_registry,
        )
    if artifact.state.input_contracts != active_state.input_contracts:
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="snapshot input contracts differ from active machine profile",
            restore_registry=current_registry,
        )
    if artifact.state.profile != artifact.profile or artifact.state.model_version != artifact.model_version:
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="artifact metadata disagrees with state",
            restore_registry=current_registry,
        )
    if capture(artifact.state).code is not SnapshotCode.OK:
        return SnapshotEvaluation(
            SnapshotCode.INCOMPATIBLE, active_state,
            detail="artifact contains an unsupported causal cut",
            restore_registry=current_registry,
        )
    fingerprint = _snapshot_fingerprint(artifact)
    previous = next(
        (item for item in current_registry.operations
         if item.restore_operation_id == restore_operation_id),
        None,
    )
    if previous is not None:
        if (
            previous.snapshot_fingerprint != fingerprint
            or previous.parent_causal_line_id != parent_causal_line_id
        ):
            return SnapshotEvaluation(
                SnapshotCode.INVALID_INPUT, active_state,
                detail="restore_operation_id reused with divergent snapshot or parent line",
                restore_registry=current_registry,
            )
        restored = replace(
            artifact.state,
            causal_line_id=previous.restored_causal_line_id,
            pending_microsteps=tuple(
                replace(item, causal_line_id=previous.restored_causal_line_id)
                for item in artifact.state.pending_microsteps
            ),
        )
        return SnapshotEvaluation(
            SnapshotCode.OK, active_state, artifact=artifact,
            restored_state=restored, restore_registry=current_registry,
        )

    child_line = _restored_line_id(
        restore_operation_id, parent_causal_line_id, fingerprint,
    )
    if any(item.restored_causal_line_id == child_line for item in current_registry.operations):
        return SnapshotEvaluation(
            SnapshotCode.INVALID_INPUT, active_state,
            detail="derived causal line identity collision",
            restore_registry=current_registry,
        )
    record = RestoreOperationRecord(
        restore_operation_id, fingerprint, parent_causal_line_id, child_line,
    )
    updated_registry = RestoreRegistry(current_registry.operations + (record,))
    restored = replace(
        artifact.state,
        causal_line_id=child_line,
        pending_microsteps=tuple(
            replace(item, causal_line_id=child_line)
            for item in artifact.state.pending_microsteps
        ),
    )
    return SnapshotEvaluation(
        SnapshotCode.OK, active_state, artifact=artifact,
        restored_state=restored, restore_registry=updated_registry,
    )
