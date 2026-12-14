"""Disposable R5 critical-contract model. No production imports or hardware claims."""
from __future__ import annotations

from copy import deepcopy
from dataclasses import asdict, dataclass, field
import hashlib
import json
from typing import Any, Callable


class ContractError(Exception):
    pass


class InvalidInput(ContractError):
    pass


class LateInput(ContractError):
    pass


class Blocked(ContractError):
    pass


class IndeterminateCausalOrder(ContractError):
    pass


class UnsupportedSnapshot(ContractError):
    pass


def digest(value: Any) -> str:
    raw = json.dumps(value, sort_keys=True, separators=(",", ":"), default=repr)
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()


@dataclass
class ExactClockConverter:
    """Integer ratio conversion preserving the division remainder as phase."""

    numerator: int
    denominator: int
    remainder: int = 0
    common_progress: int = 0

    def advance(self, local_ticks: int) -> tuple[int, int]:
        integer_state = (
            self.numerator, self.denominator, self.remainder,
            self.common_progress, local_ticks,
        )
        if any(not isinstance(value, int) or isinstance(value, bool) for value in integer_state):
            raise IndeterminateCausalOrder("clock conversion requires integer state and ticks")
        if (
            self.numerator <= 0 or self.denominator <= 0
            or not 0 <= self.remainder < self.denominator
            or self.common_progress < 0 or local_ticks < 0
        ):
            raise IndeterminateCausalOrder("invalid exact clock conversion state")
        total = local_ticks * self.numerator + self.remainder
        delta, next_remainder = divmod(total, self.denominator)
        self.common_progress += delta
        self.remainder = next_remainder
        return self.common_progress, self.remainder

    def snapshot(self) -> tuple[int, int, int, int]:
        return (
            self.numerator, self.denominator,
            self.remainder, self.common_progress,
        )

    @classmethod
    def restore(cls, state: tuple[int, int, int, int]) -> "ExactClockConverter":
        if len(state) != 4:
            raise InvalidInput("invalid clock conversion snapshot")
        numerator, denominator, remainder, common_progress = state
        integer_state = (numerator, denominator, remainder, common_progress)
        if any(not isinstance(value, int) or isinstance(value, bool) for value in integer_state):
            raise InvalidInput("clock conversion snapshot must contain integer state")
        if (
            numerator <= 0 or denominator <= 0
            or not 0 <= remainder < denominator or common_progress < 0
        ):
            raise InvalidInput("incompatible clock conversion snapshot")
        return cls(numerator, denominator, remainder, common_progress)


@dataclass(frozen=True)
class Participant:
    participant_id: str
    progress_common: int | None
    conversion_valid: bool = True


@dataclass(frozen=True)
class AdmissionSpec:
    owner: str
    participants: tuple[str, ...]
    watermark_common: int | None


class AdmissionBook:
    """R1 §16.1 A(E): complete participant set and exact conversions first."""

    def __init__(
        self, spec: AdmissionSpec, participants: dict[str, Participant],
        safe_horizons: dict[str, int | None] | None = None,
    ):
        self.spec = spec
        self.participants = dict(participants)
        self.safe_horizons = dict(safe_horizons or {})
        self.accepted: list[tuple[str, int, str]] = []

    def frontier(self) -> int:
        if not self.spec.participants or self.spec.owner not in self.spec.participants:
            raise Blocked("participant set is empty or omits the direct owner")
        if len(set(self.spec.participants)) != len(self.spec.participants):
            raise InvalidInput("duplicate participant identity")
        if any(not item for item in self.spec.participants):
            raise InvalidInput("empty participant identity")
        if any(item not in self.participants for item in self.spec.participants):
            raise Blocked("complete participant progress is unavailable")
        states = [self.participants[item] for item in self.spec.participants]
        if any(state.participant_id != key for key, state in (
            (item, self.participants[item]) for item in self.spec.participants
        )):
            raise InvalidInput("participant map key does not match participant identity")
        if any(state.progress_common is None for state in states):
            raise Blocked("participant progress is unknown")
        coordinates = [state.progress_common for state in states]
        if self.spec.watermark_common is not None:
            coordinates.append(self.spec.watermark_common)
        if any(
            not isinstance(value, int) or isinstance(value, bool) or value < 0
            for value in coordinates
        ):
            raise InvalidInput("A(E) coordinates must be non-negative integers")
        if any(not isinstance(state.conversion_valid, bool) for state in states):
            raise InvalidInput("participant conversion validity must be boolean")
        if any(not state.conversion_valid for state in states):
            raise IndeterminateCausalOrder("participant conversion is invalid")
        values = [state.progress_common for state in states]
        if self.spec.watermark_common is not None:
            values.append(self.spec.watermark_common)
        return max(values)

    def accept(self, input_id: str, instant_common: int, payload_digest: str):
        if (
            not input_id or not payload_digest
            or not isinstance(instant_common, int) or isinstance(instant_common, bool)
        ):
            raise InvalidInput("malformed external input")
        prior = [row for row in self.accepted if row[0] == input_id]
        candidate = (input_id, instant_common, payload_digest)
        if prior:
            if prior[0] != candidate:
                raise InvalidInput("accepted input identity conflicts")
            return prior[0]
        frontier = self.frontier()
        if instant_common <= frontier:
            raise LateInput("input timestamp is not strictly greater than A(E)")
        self._invalidate_participant_horizons()
        self.accepted.append(candidate)
        return candidate

    def admit_cancel(self, cancel_id: str, instant_common: int, request_digest: str):
        """Cancellation admission uses the same global A(E) gate as input."""
        if not cancel_id:
            raise InvalidInput("empty cancellation identity")
        return self.accept(f"cancel:{cancel_id}", instant_common, request_digest)

    def accept_batch(self, batch: tuple[tuple[str, int, str], ...]):
        """Atomic batch: validate all members before publishing any member."""
        if not batch:
            raise InvalidInput("empty batch")
        if any(
            not isinstance(row, tuple) or len(row) != 3
            or not row[0] or not row[2]
            or not isinstance(row[1], int) or isinstance(row[1], bool)
            for row in batch
        ):
            raise InvalidInput("malformed batch item")
        ids = [row[0] for row in batch]
        if len(set(ids)) != len(ids):
            raise InvalidInput("duplicate identity inside batch")
        prior_by_id = {row[0]: row for row in self.accepted}
        overlap = [row[0] in prior_by_id for row in batch]
        if any(overlap):
            if not all(overlap) or tuple(prior_by_id[row[0]] for row in batch) != batch:
                raise InvalidInput("batch retry must match the complete accepted batch")
            return tuple(batch)
        frontier = self.frontier()
        for _, instant, _ in batch:
            if instant <= frontier:
                raise LateInput("one batch member is not greater than A(E)")
        self._invalidate_participant_horizons()
        self.accepted.extend(batch)
        return tuple(batch)

    def _invalidate_participant_horizons(self):
        # Accepted input invalidates limits that assumed its absence.
        for participant_id in self.spec.participants:
            if participant_id in self.safe_horizons:
                self.safe_horizons[participant_id] = None

    def state_digest(self) -> str:
        return digest({
            "spec": asdict(self.spec),
            "participants": {k: asdict(v) for k, v in sorted(self.participants.items())},
            "safe_horizons": self.safe_horizons,
            "accepted": self.accepted,
        })


@dataclass(frozen=True)
class EffectSpec:
    effect_id: str
    irreversible: bool


@dataclass
class EffectLedger:
    owner: str
    plan: tuple[EffectSpec, ...]
    cancellable: bool = True
    status: str = "pending"
    committed: dict[str, Any] = field(default_factory=dict)
    pending: list[str] = field(default_factory=list)
    failure: str | None = None
    failure_history: list[str] = field(default_factory=list)
    terminal_result: Any = None
    ambiguous_effect: str | None = None

    def __post_init__(self):
        if not self.pending:
            self.pending = [item.effect_id for item in self.plan]
        if len({item.effect_id for item in self.plan}) != len(self.plan):
            raise InvalidInput("effect identities must be unique")

    def apply_next(self, closure: Callable[[], Any]):
        if self.status != "pending" or not self.pending:
            raise InvalidInput("no pending effect can be applied")
        effect_id = self.pending[0]
        try:
            value = closure()
        except Exception as exc:
            # The closure may have applied an external prefix before raising.
            self.status = "failed"
            self.failure = str(exc)
            self.failure_history.append(self.failure)
            self.ambiguous_effect = effect_id
            self.terminal_result = ("indeterminate", effect_id, str(exc))
            raise
        self.committed[effect_id] = value
        self.pending.pop(0)
        return effect_id, value

    def fail(self, reason: str):
        if self.status != "pending":
            raise InvalidInput("only pending ledger can fail")
        self.status = "failed"
        self.failure = reason
        self.failure_history.append(reason)

    def retry(self):
        # Original request retry is observational only, never recovery.
        return {
            "status": self.status,
            "committed": tuple(self.committed.items()),
            "pending": tuple(self.pending),
            "failure": self.failure,
            "failure_history": tuple(self.failure_history),
            "ambiguous_effect": self.ambiguous_effect,
            "terminal_result": self.terminal_result,
        }

    def recover(self, owner: str, handlers: dict[str, Callable[[], Any]]):
        if owner != self.owner or self.status != "failed":
            raise InvalidInput("recovery requires explicit command from the owner")
        if self.ambiguous_effect is not None and self.pending[:1] == [self.ambiguous_effect]:
            raise Blocked("ambiguous effect cannot be retried or recovered")
        self.status = "pending"
        self.failure = None
        while self.pending:
            effect_id = self.pending[0]
            if effect_id not in handlers:
                self.status = "failed"
                self.failure = f"missing recovery handler: {effect_id}"
                self.failure_history.append(self.failure)
                raise Blocked(self.failure)
            try:
                self.apply_next(handlers[effect_id])
            except Exception as exc:
                self.status = "failed"
                self.failure = str(exc)
                self.failure_history.append(self.failure)
                raise
        return tuple(self.committed.items())

    def cancel(self, reason: str):
        if self.status == "cancelled":
            return self.terminal_result
        if self.status != "pending" or not self.cancellable or self.ambiguous_effect is not None:
            raise InvalidInput("operation does not permit cancellation in this state")
        if any(
            spec.irreversible and spec.effect_id in self.committed
            for spec in self.plan
        ):
            raise LateInput("first irreversible effect has already been applied")
        self.status = "cancelled"
        self.terminal_result = ("cancelled", reason)
        return self.terminal_result


def apply_atomic_effects(
    initial_state: Any, transforms: tuple[Callable[[Any], Any], ...]
) -> Any:
    """Pure staged transforms; publish only after every subeffect succeeds."""
    staged = deepcopy(initial_state)
    for transform in transforms:
        staged = transform(staged)
    return staged


@dataclass(frozen=True)
class BoundaryProvenance:
    device_id: str
    profile: str
    revision: str
    operation: str
    evidence_id: str
    evidence_class: str
    contract_version: str


def validate_boundary(
    provenance: BoundaryProvenance, *, device_id: str, profile: str,
    revision: str, operation: str,
):
    expected = (device_id, profile, revision, operation)
    actual = (
        provenance.device_id, provenance.profile, provenance.revision,
        provenance.operation,
    )
    if actual != expected:
        raise InvalidInput("boundary provenance does not match operation/profile")
    if not all((
        provenance.evidence_id, provenance.contract_version,
        provenance.revision,
    )):
        raise InvalidInput("boundary provenance is incomplete")
    if provenance.evidence_class == "UNKNOWN":
        raise Blocked("UNKNOWN boundary cannot authorize an effect")
    if provenance.evidence_class in {"HYPOTHESIS", "INFERENCE", "HYPOTHESIS/INFERENCE"}:
        raise Blocked("hypothesis/inference cannot authorize an effect")
    if provenance.evidence_class not in {"FACT", "OBSERVATION"}:
        raise InvalidInput("unknown evidence classification")
    return True


@dataclass(frozen=True)
class WaitRecord:
    source: str
    automatic_tws_required: int
    automatic_tws_consumed: int
    external_tws_consumed: int
    samples: tuple[tuple[str, int, bool], ...]
    state: str
    next_sample_point: str | None
    progress_token: str | None

    def validate(self):
        if self.source == "UNKNOWN":
            raise UnsupportedSnapshot("WAIT source is unknown")
        if self.source not in {"automatic_tw", "external_wait", "fixture_wait"}:
            raise InvalidInput("invalid WAIT source")
        counters = (self.automatic_tws_required, self.automatic_tws_consumed,
                    self.external_tws_consumed)
        if any(not isinstance(value, int) or isinstance(value, bool) for value in counters):
            raise InvalidInput("WAIT counters must be integers")
        if self.automatic_tws_required < 0 or not (
            0 <= self.automatic_tws_consumed <= self.automatic_tws_required
        ):
            raise InvalidInput("invalid automatic TW accounting")
        if self.external_tws_consumed < 0:
            raise InvalidInput("invalid external TW accounting")
        if not isinstance(self.samples, tuple) or any(
            not isinstance(item, tuple) or len(item) != 3
            or not isinstance(item[0], str) or not item[0]
            or not isinstance(item[1], int) or isinstance(item[1], bool)
            or not isinstance(item[2], bool)
            for item in self.samples
        ):
            raise InvalidInput("malformed WAIT samples")
        if self.external_tws_consumed > len(self.samples):
            raise InvalidInput("external TW count exceeds preserved samples")
        if self.source == "automatic_tw" and self.external_tws_consumed:
            raise InvalidInput("automatic TW source cannot consume external TW")
        if self.source == "external_wait" and (
            self.automatic_tws_required or self.automatic_tws_consumed
        ):
            raise InvalidInput("external WAIT cannot claim automatic TW accounting")
        if self.state not in {"RUNNING", "WAITING"}:
            raise InvalidInput("invalid WAIT state")
        if self.state == "WAITING" and (
            not self.next_sample_point or not self.progress_token
        ):
            raise UnsupportedSnapshot("WAITING state lacks resume identity")
        sample_ids = [item[0] for item in self.samples]
        if len(set(sample_ids)) != len(sample_ids):
            raise InvalidInput("duplicate WAIT sample identity")
        if self.source == "fixture_wait" and not self.samples:
            raise UnsupportedSnapshot("fixture WAIT must preserve its samples")


@dataclass(frozen=True)
class InterruptRecord:
    accepted: str | None
    acknowledge_active: bool
    acknowledge_started: bool
    vector_sampled: bool
    device_effect_presence: str
    device_effect_commit: str
    iff1: bool = False
    iff2: bool = False
    ei_delay: int = 0
    int_line_asserted: bool = False
    nmi_line_asserted: bool = False
    pending_transitions: tuple[tuple[str, str, bool, int], ...] = ()
    pending_nmi_edge: bool = False
    last_sample_boundary: str | None = None

    def validate(self):
        if self.accepted not in {None, "INT", "NMI"}:
            raise InvalidInput("invalid accepted interrupt")
        if self.ei_delay < 0:
            raise InvalidInput("negative EI delay")
        transition_ids = [item[0] for item in self.pending_transitions]
        if (
            len(set(transition_ids)) != len(transition_ids)
            or any(
                not item[0] or item[1] not in {"INT", "NMI"}
                or not isinstance(item[3], int) or isinstance(item[3], bool)
                for item in self.pending_transitions
            )
        ):
            raise InvalidInput("invalid pending interrupt transition identity")
        if self.accepted is not None and not self.last_sample_boundary:
            raise InvalidInput("accepted interrupt lacks its CPU sample boundary")
        if self.acknowledge_started and self.accepted != "INT":
            raise InvalidInput("INT acknowledge cannot start without accepted INT")
        if self.acknowledge_active and not self.acknowledge_started:
            raise InvalidInput("active INT acknowledge is unreachable")
        if self.vector_sampled and (
            self.accepted != "INT" or not self.acknowledge_started
        ):
            raise InvalidInput("sampled vector requires accepted INT acknowledge")
        if self.accepted == "NMI" and (
            self.acknowledge_active or self.acknowledge_started or self.vector_sampled
        ):
            raise InvalidInput("NMI acceptance is not INT acknowledge")
        if self.device_effect_presence not in {"none", "present", "unknown"}:
            raise InvalidInput("invalid device effect presence")
        if self.device_effect_commit not in {"none", "pending", "committed", "unknown"}:
            raise InvalidInput("invalid device effect state")
        if self.device_effect_presence == "unknown" or self.device_effect_commit == "unknown":
            raise UnsupportedSnapshot("ambiguous acknowledge effect boundary")
        if self.device_effect_presence == "present" and self.device_effect_commit == "none":
            raise InvalidInput("present device effect lacks a commit state")
        if self.device_effect_presence == "none" and self.device_effect_commit != "none":
            raise InvalidInput("absent device effect cannot have a commit state")
        if (
            not self.acknowledge_active
            and self.device_effect_presence == "present"
            and self.device_effect_commit == "pending"
        ):
            raise InvalidInput("closed acknowledge cannot retain required pending effect")


@dataclass(frozen=True)
class ParticipantPayload:
    component_id: str
    version: int
    profile: str
    cut_id: str
    payload_digest: str


@dataclass(frozen=True)
class InputEntry:
    sequence: int
    input_id: str
    instant_common: int
    payload_digest: str


@dataclass(frozen=True)
class ReplayIdentity:
    replay_id: str
    rom_sha256: str
    initial_state_sha256: str
    contract_version: str
    model_version: str
    profile: str
    profile_revision: str
    causal_line_id: str


@dataclass(frozen=True)
class ReplayEnvelope:
    identity: ReplayIdentity
    entries: tuple[InputEntry, ...]
    input_cursor: int
    consumed_ids: tuple[str, ...]
    log_digest: str

    @staticmethod
    def expected_digest(entries: tuple[InputEntry, ...]) -> str:
        return digest([asdict(item) for item in entries])

    def validate(self, profile: str):
        identity = self.identity
        if not all(asdict(identity).values()):
            raise InvalidInput("replay identity is incomplete")
        hashes = (identity.rom_sha256, identity.initial_state_sha256)
        if any(
            len(value) != 64 or any(ch not in "0123456789abcdef" for ch in value.lower())
            for value in hashes
        ):
            raise InvalidInput("replay hashes must be SHA-256 hex strings")
        if identity.profile != profile or not identity.profile_revision:
            raise InvalidInput("replay profile/profile revision mismatch")
        if tuple(item.sequence for item in self.entries) != tuple(
            range(1, len(self.entries) + 1)
        ):
            raise InvalidInput("accepted input log is not one-based contiguous")
        input_ids = [item.input_id for item in self.entries]
        if len(set(input_ids)) != len(input_ids) or any(
            not item.input_id or not item.payload_digest
            or not isinstance(item.instant_common, int)
            or isinstance(item.instant_common, bool)
            for item in self.entries
        ):
            raise InvalidInput("accepted input identities or payloads are invalid")
        if not 0 <= self.input_cursor <= len(self.entries):
            raise InvalidInput("input cursor is outside accepted log")
        expected_consumed = tuple(
            item.input_id for item in self.entries[: self.input_cursor]
        )
        if self.consumed_ids != expected_consumed:
            raise InvalidInput("consumed inputs are not the exact cursor prefix")
        if self.log_digest != self.expected_digest(self.entries):
            raise InvalidInput("replay log digest mismatch")


@dataclass(frozen=True)
class SnapshotArtifact:
    profile: str
    cut_id: str
    required_components: tuple[str, ...]
    payloads: tuple[ParticipantPayload, ...]
    wait: WaitRecord
    interrupt: InterruptRecord
    replay: ReplayEnvelope
    artifact_digest: str


def snapshot_content_digest(
    profile: str, cut_id: str, required: tuple[str, ...],
    payloads: tuple[ParticipantPayload, ...], wait: WaitRecord,
    interrupt: InterruptRecord, replay: ReplayEnvelope,
) -> str:
    return digest({
        "profile": profile, "cut_id": cut_id, "required": required,
        "payloads": [asdict(item) for item in payloads],
        "wait": asdict(wait), "interrupt": asdict(interrupt),
        "replay": asdict(replay),
    })


def capture_snapshot(
    profile: str, cut_id: str, required: tuple[str, ...],
    payloads: tuple[ParticipantPayload, ...], wait: WaitRecord,
    interrupt: InterruptRecord, replay: ReplayEnvelope,
) -> SnapshotArtifact:
    if not profile or not cut_id or not required or len(set(required)) != len(required):
        raise InvalidInput("invalid snapshot envelope")
    ids = tuple(item.component_id for item in payloads)
    if len(set(ids)) != len(ids) or set(ids) != set(required):
        raise UnsupportedSnapshot("required component set is incomplete or ambiguous")
    if any(
        item.version < 1 or item.profile != profile or item.cut_id != cut_id
        or len(item.payload_digest) != 64
        or any(ch not in "0123456789abcdef" for ch in item.payload_digest.lower())
        for item in payloads
    ):
        raise UnsupportedSnapshot("component payload is incompatible with causal cut")
    payloads = tuple(sorted(payloads, key=lambda item: item.component_id))
    wait.validate()
    interrupt.validate()
    replay.validate(profile)
    if replay.identity.causal_line_id == "":
        raise InvalidInput("causal line identity is required")
    payloads = deepcopy(payloads)
    captured_digest = snapshot_content_digest(
        profile, cut_id, required, payloads, wait, interrupt, replay
    )
    return SnapshotArtifact(
        profile, cut_id, required, payloads, wait, interrupt, replay, captured_digest
    )


@dataclass(frozen=True)
class RestoreRecord:
    operation_id: str
    snapshot_digest: str
    parent_line: str
    child_line: str


@dataclass(frozen=True)
class RestoreRegistry:
    """Caller-owned immutable continuity record; no implicit empty fallback."""
    records: tuple[RestoreRecord, ...] = ()


@dataclass(frozen=True)
class RestoredMachine:
    profile: str
    cut_id: str
    causal_line_id: str
    payloads: tuple[ParticipantPayload, ...]
    wait: WaitRecord
    interrupt: InterruptRecord
    replay: ReplayEnvelope
    input_cursor: int


def restore_snapshot(
    artifact: SnapshotArtifact, *, expected_profile: str,
    parent_line: str, restore_operation_id: str, new_line_id: str,
    registry: RestoreRegistry,
) -> tuple[RestoredMachine, RestoreRegistry]:
    if not isinstance(registry, RestoreRegistry):
        raise InvalidInput("caller-owned RestoreRegistry is required")
    if artifact.profile != expected_profile or artifact.replay.identity.causal_line_id != parent_line:
        raise InvalidInput("snapshot profile or parent causal line mismatch")
    actual_digest = snapshot_content_digest(
        artifact.profile, artifact.cut_id, artifact.required_components,
        artifact.payloads, artifact.wait, artifact.interrupt, artifact.replay,
    )
    if actual_digest != artifact.artifact_digest:
        raise InvalidInput("snapshot content digest mismatch")
    # Revalidate all immutable components before creating a published result.
    checked = capture_snapshot(
        artifact.profile, artifact.cut_id, artifact.required_components,
        artifact.payloads, artifact.wait, artifact.interrupt, artifact.replay,
    )
    snap_digest = checked.artifact_digest
    operation_ids = [item.operation_id for item in registry.records]
    child_lines = [item.child_line for item in registry.records]
    if (
        len(set(operation_ids)) != len(operation_ids)
        or len(set(child_lines)) != len(child_lines)
        or any(not all(asdict(item).values()) for item in registry.records)
    ):
        raise InvalidInput("caller-owned restore registry is incomplete or ambiguous")
    prior = [item for item in registry.records if item.operation_id == restore_operation_id]
    if len(prior) > 1:
        raise InvalidInput("restore operation identity is duplicated in registry")
    if prior:
        record = prior[0]
        if (
            record.snapshot_digest != snap_digest
            or record.parent_line != parent_line
            or record.child_line != new_line_id
        ):
            raise InvalidInput("restore operation identity conflicts with registry")
        return (
            RestoredMachine(
                artifact.profile, artifact.cut_id, record.child_line,
                artifact.payloads, artifact.wait, artifact.interrupt,
                artifact.replay, artifact.replay.input_cursor,
            ),
            registry,
        )
    if not restore_operation_id or not new_line_id or new_line_id == parent_line:
        raise InvalidInput("restore operation and distinct child line are required")
    if any(item.operation_id == restore_operation_id for item in registry.records):
        raise InvalidInput("duplicate restore operation identity")
    if any(item.child_line == new_line_id for item in registry.records):
        raise InvalidInput("causal line identity is already assigned")
    record = RestoreRecord(
        restore_operation_id, snap_digest, parent_line, new_line_id
    )
    updated = RestoreRegistry(registry.records + (record,))
    machine = RestoredMachine(
        artifact.profile, artifact.cut_id, new_line_id,
        artifact.payloads, artifact.wait, artifact.interrupt,
        artifact.replay, artifact.replay.input_cursor,
    )
    return machine, updated
