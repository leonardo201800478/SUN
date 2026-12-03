"""Non-normative PH candidate model; never imported by production CHRONOS.

This module models logical serialization only. It does not prove a physical
stop boundary, grant quantum, scheduler implementation, or global-W algorithm.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from enum import Enum
from fractions import Fraction


class Code(str, Enum):
    OK = "Ok"
    BLOCKED = "Blocked"
    LATE_INPUT = "LateInput"
    INVALID_INPUT = "InvalidInput"
    INDETERMINATE = "IndeterminateCausalOrder"
    FENCED = "Fenced"
    INVARIANT_VIOLATION = "InvariantViolation"


class GrantStatus(str, Enum):
    ISSUED = "Issued"
    IN_FLIGHT = "InFlight"
    COMMITTED = "Committed"
    COMPLETED = "Completed"
    FENCED = "Fenced"


class ParticipantSetStatus(str, Enum):
    COMPLETE = "CompleteDeclared"
    INCOMPLETE = "IncompleteDeclared"
    UNKNOWN = "Unknown"


class ConversionStatus(str, Enum):
    VALID = "Valid"
    MISSING = "Missing"
    INVALID = "Invalid"


@dataclass(frozen=True)
class Participant:
    identity: str
    progress: Fraction
    progress_revision: int = 0
    generation: int = 0
    horizon: Fraction | None = None
    horizon_revision: int | None = None
    horizon_generation: int | None = None
    report_ids: tuple[str, ...] = ()


@dataclass(frozen=True)
class ProgressReport:
    participant: str
    identity: str
    revision: int
    progress: Fraction


@dataclass(frozen=True)
class HorizonReport:
    participant: str
    identity: str
    generation: int
    progress_revision: int
    horizon: Fraction


@dataclass(frozen=True)
class ClockConversion:
    participant: str
    identity: str
    profile_identity: str
    profile_revision: int
    status: ConversionStatus
    local_to_common: Fraction | None
    common_offset: Fraction | None


@dataclass(frozen=True)
class Contract:
    input_class: str
    participants: tuple[str, ...]
    profile_identity: str | None = None
    profile_revision: int | None = None
    declaration_id: str | None = None
    declaration_ref: str | None = None
    participant_set_status: ParticipantSetStatus = ParticipantSetStatus.UNKNOWN


@dataclass(frozen=True)
class Input:
    identity: str
    input_class: str
    owner: str
    at: Fraction


@dataclass(frozen=True)
class Grant:
    identity: str
    participant: str
    generation: int
    progress_revision: int
    start: Fraction
    target: Fraction
    status: GrantStatus = GrantStatus.ISSUED


@dataclass(frozen=True)
class State:
    profile: str
    participants: tuple[Participant, ...]
    contracts: tuple[Contract, ...]
    profile_revision: int = 0
    conversions: tuple[ClockConversion, ...] = ()
    accepted: tuple[Input, ...] = ()
    grants: tuple[Grant, ...] = ()
    watermark: Fraction | None = None
    admission_revision: int = 0
    progress_reports: tuple[ProgressReport, ...] = ()
    horizon_reports: tuple[HorizonReport, ...] = ()


@dataclass(frozen=True)
class Result:
    code: Code
    state: State
    detail: str = ""


def _exact(value: object) -> bool:
    return type(value) is int or type(value) is Fraction


def _participant(state: State, identity: str) -> Participant | None:
    return next((item for item in state.participants if item.identity == identity), None)


def _grant(state: State, identity: str) -> Grant | None:
    return next((item for item in state.grants if item.identity == identity), None)


def _common_progress(state: State, participant: Participant) -> Fraction | None:
    """Return exact common-time progress only when one current conversion is valid."""
    if any(not isinstance(item, ClockConversion) for item in state.conversions):
        return None
    records = [item for item in state.conversions if item.participant == participant.identity]
    if len(records) != 1:
        return None
    item = records[0]
    if (item.status is not ConversionStatus.VALID
            or type(item.identity) is not str or not item.identity.strip()
            or item.profile_identity != state.profile
            or type(item.profile_revision) is not int
            or item.profile_revision != state.profile_revision
            or not _exact(item.local_to_common) or item.local_to_common <= 0
            or not _exact(item.common_offset)):
        return None
    return item.common_offset + participant.progress * item.local_to_common


def validate(state: State) -> str | None:
    if not isinstance(state, State) or type(state.profile) is not str or not state.profile.strip():
        return "invalid state/profile"
    if type(state.participants) is not tuple or type(state.contracts) is not tuple:
        return "invalid collections"
    if type(state.profile_revision) is not int or state.profile_revision < 0:
        return "invalid profile revision"
    if type(state.conversions) is not tuple:
        return "invalid conversion ledger"
    names = tuple(p.identity for p in state.participants if isinstance(p, Participant))
    if len(names) != len(state.participants) or len(set(names)) != len(names):
        return "invalid/duplicate participant"
    for p in state.participants:
        if (type(p.identity) is not str or not p.identity.strip()
                or not _exact(p.progress) or type(p.progress_revision) is not int
                or p.progress_revision < 0 or type(p.generation) is not int
                or p.generation < 0 or type(p.report_ids) is not tuple
                or len(set(p.report_ids)) != len(p.report_ids)
                or any(type(x) is not str or not x for x in p.report_ids)):
            return "invalid participant fields"
        if p.horizon is not None and not _exact(p.horizon):
            return "invalid horizon"
        if p.horizon is not None and p.horizon < p.progress:
            return "horizon behind progress"
        if p.horizon_revision is not None and (type(p.horizon_revision) is not int or p.horizon_revision < 0):
            return "invalid horizon revision"
        if p.horizon_generation is not None and (type(p.horizon_generation) is not int or p.horizon_generation < 0):
            return "invalid horizon generation"
    classes = tuple(c.input_class for c in state.contracts if isinstance(c, Contract))
    if len(classes) != len(state.contracts) or len(set(classes)) != len(classes):
        return "invalid/duplicate input class"
    for c in state.contracts:
        if (type(c.input_class) is not str or not c.input_class.strip()
                or type(c.participants) is not tuple
                or any(type(n) is not str or not n.strip() for n in c.participants)
                or len(set(c.participants)) != len(c.participants)
                or not isinstance(c.participant_set_status, ParticipantSetStatus)):
            return "invalid contract participants/declaration"
        if c.profile_identity is not None and (type(c.profile_identity) is not str or not c.profile_identity.strip()):
            return "invalid contract profile identity"
        if c.profile_revision is not None and (type(c.profile_revision) is not int or c.profile_revision < 0):
            return "invalid contract profile revision"
        if c.declaration_id is not None and (type(c.declaration_id) is not str or not c.declaration_id.strip()):
            return "invalid contract declaration identity"
        if c.declaration_ref is not None and (type(c.declaration_ref) is not str or not c.declaration_ref.strip()):
            return "invalid contract declaration reference"
    if state.watermark is not None and not _exact(state.watermark):
        return "invalid watermark"
    if type(state.admission_revision) is not int or state.admission_revision < 0:
        return "invalid admission revision"
    if (type(state.accepted) is not tuple or type(state.grants) is not tuple
            or type(state.progress_reports) is not tuple or type(state.horizon_reports) is not tuple):
        return "invalid ledgers"
    if len({item.identity for item in state.accepted}) != len(state.accepted):
        return "duplicate accepted input"
    if len({item.identity for item in state.grants}) != len(state.grants):
        return "duplicate grant"
    if len({r.identity for r in state.progress_reports if isinstance(r, ProgressReport)}) != len(state.progress_reports):
        return "duplicate progress report"
    if len({r.identity for r in state.horizon_reports if isinstance(r, HorizonReport)}) != len(state.horizon_reports):
        return "duplicate horizon report"
    for report in state.progress_reports:
        if (not isinstance(report, ProgressReport) or report.participant not in names
                or type(report.identity) is not str or not report.identity
                or type(report.revision) is not int or report.revision < 1
                or not _exact(report.progress)):
            return "invalid progress report"
    for report in state.horizon_reports:
        if (not isinstance(report, HorizonReport) or report.participant not in names
                or type(report.identity) is not str or not report.identity
                or type(report.generation) is not int or report.generation < 0
                or type(report.progress_revision) is not int or report.progress_revision < 0
                or not _exact(report.horizon)):
            return "invalid horizon report"
    for event in state.accepted:
        if (not isinstance(event, Input) or not all(type(v) is str and v for v in
                (event.identity, event.input_class, event.owner)) or not _exact(event.at)):
            return "invalid accepted input"
    for grant in state.grants:
        if (not isinstance(grant, Grant) or type(grant.identity) is not str
                or not grant.identity or grant.participant not in names
                or type(grant.generation) is not int or type(grant.progress_revision) is not int
                or not _exact(grant.start) or not _exact(grant.target)
                or grant.target < grant.start or not isinstance(grant.status, GrantStatus)):
            return "invalid grant"
    return None


def report_progress(state: State, participant_id: str, report_id: str,
                    revision: int, progress: Fraction) -> Result:
    """Commit a uniquely identified monotonic participant progress report."""
    invalid = validate(state)
    p = _participant(state, participant_id)
    if (invalid or p is None or type(report_id) is not str or not report_id
            or type(revision) is not int or not _exact(progress)):
        return Result(Code.INVALID_INPUT, state, invalid or "invalid progress report")
    prior = next((r for r in state.progress_reports if r.identity == report_id), None)
    candidate = ProgressReport(participant_id, report_id, revision, progress)
    if prior is not None:
        return Result(Code.OK if prior == candidate else Code.INVALID_INPUT, state,
                      "idempotent report retry" if prior == candidate else "report identity reused")
    if revision != p.progress_revision + 1 or progress < p.progress:
        return Result(Code.INVARIANT_VIOLATION, state, "progress revision/time is not monotonic")
    if any(g.participant == participant_id and g.status is GrantStatus.IN_FLIGHT for g in state.grants):
        return Result(Code.BLOCKED, state, "in-flight grant requires an explicit safe-boundary report")
    updated = replace(p, progress=progress, progress_revision=revision,
                      horizon=None, horizon_revision=None, horizon_generation=None,
                      report_ids=p.report_ids + (report_id,))
    grants = tuple(replace(g, status=GrantStatus.FENCED)
                   if g.participant == participant_id and g.status in
                   (GrantStatus.ISSUED, GrantStatus.IN_FLIGHT) else g
                   for g in state.grants)
    next_state = replace(state,
        participants=tuple(updated if x.identity == participant_id else x for x in state.participants),
        grants=grants, progress_reports=state.progress_reports + (candidate,))
    return Result(Code.OK, next_state)


def publish_horizon(state: State, participant_id: str, report_id: str,
                    generation: int, progress_revision: int, horizon: Fraction) -> Result:
    """Publish an identified horizon report with idempotent retry semantics."""
    invalid = validate(state)
    p = _participant(state, participant_id)
    if (invalid or p is None or type(report_id) is not str or not report_id
            or type(generation) is not int or type(progress_revision) is not int
            or not _exact(horizon)):
        return Result(Code.INVALID_INPUT, state, invalid or "invalid horizon report")
    candidate = HorizonReport(participant_id, report_id, generation, progress_revision, horizon)
    prior = next((r for r in state.horizon_reports if r.identity == report_id), None)
    if prior is not None:
        return Result(Code.OK if prior == candidate else Code.INVALID_INPUT, state,
                      "idempotent horizon report retry" if prior == candidate
                      else "horizon report identity reused with divergent payload")
    if generation != p.generation or progress_revision != p.progress_revision:
        return Result(Code.FENCED, state, "horizon report belongs to stale generation/progress revision")
    if horizon < p.progress:
        return Result(Code.INVARIANT_VIOLATION, state, "safe horizon is behind committed progress")
    updated = replace(p, horizon=horizon, horizon_revision=progress_revision,
                      horizon_generation=generation)
    next_state = replace(
        state,
        participants=tuple(updated if x.identity == p.identity else x for x in state.participants),
        horizon_reports=state.horizon_reports + (candidate,),
    )
    return Result(Code.OK, next_state)


def issue_grant(state: State, participant_id: str, grant_id: str, target: Fraction) -> Result:
    invalid = validate(state)
    p = _participant(state, participant_id)
    if invalid or p is None or type(grant_id) is not str or not grant_id or not _exact(target):
        return Result(Code.INVALID_INPUT, state, invalid or "invalid grant request")
    if _grant(state, grant_id) is not None:
        return Result(Code.INVALID_INPUT, state, "grant identity already exists")
    if (p.horizon is None or p.horizon_generation != p.generation
            or p.horizon_revision != p.progress_revision):
        return Result(Code.BLOCKED, state, "participant has no current valid horizon")
    if target < p.progress:
        return Result(Code.LATE_INPUT, state, "grant target is behind progress")
    if target > p.horizon:
        return Result(Code.BLOCKED, state, "grant exceeds current safe horizon")
    grant = Grant(grant_id, participant_id, p.generation, p.progress_revision, p.progress, target)
    return Result(Code.OK, replace(state, grants=state.grants + (grant,)))


def begin_grant(state: State, grant_id: str) -> Result:
    invalid = validate(state)
    grant = _grant(state, grant_id)
    if invalid or grant is None:
        return Result(Code.INVALID_INPUT, state, invalid or "unknown grant")
    p = _participant(state, grant.participant)
    if grant.status is not GrantStatus.ISSUED:
        return Result(Code.INVALID_INPUT, state, "grant is not issued")
    if p.generation != grant.generation or p.progress_revision != grant.progress_revision:
        return Result(Code.FENCED, replace(state, grants=tuple(
            replace(g, status=GrantStatus.FENCED) if g.identity == grant_id else g for g in state.grants)),
            "grant generation/revision is stale")
    updated = replace(grant, status=GrantStatus.IN_FLIGHT)
    return Result(Code.OK, replace(state, grants=tuple(updated if g.identity == grant_id else g for g in state.grants)))


def commit_grant(state: State, grant_id: str) -> Result:
    invalid = validate(state)
    grant = _grant(state, grant_id)
    if invalid or grant is None:
        return Result(Code.INVALID_INPUT, state, invalid or "unknown grant")
    p = _participant(state, grant.participant)
    if grant.status is GrantStatus.FENCED or p.generation != grant.generation or p.progress_revision != grant.progress_revision:
        fenced = replace(grant, status=GrantStatus.FENCED)
        return Result(Code.FENCED, replace(state, grants=tuple(fenced if g.identity == grant_id else g for g in state.grants)),
                      "stale grant cannot commit progress")
    if grant.status is not GrantStatus.IN_FLIGHT:
        return Result(Code.INVALID_INPUT, state, "grant is not in flight")
    if grant.start != p.progress:
        return Result(Code.INVARIANT_VIOLATION, state, "grant start differs from committed progress")
    committed = replace(p, progress=grant.target, progress_revision=p.progress_revision + 1,
                        horizon=None, horizon_revision=None, horizon_generation=None)
    done = replace(grant, status=GrantStatus.COMMITTED)
    next_state = replace(state,
        participants=tuple(committed if x.identity == p.identity else x for x in state.participants),
        grants=tuple(done if g.identity == grant_id else g for g in state.grants))
    return Result(Code.OK, next_state)


def complete_grant(state: State, grant_id: str) -> Result:
    grant = _grant(state, grant_id)
    if grant is None or grant.status is not GrantStatus.COMMITTED:
        return Result(Code.INVALID_INPUT, state, "grant is not committed")
    done = replace(grant, status=GrantStatus.COMPLETED)
    return Result(Code.OK, replace(state, grants=tuple(done if g.identity == grant_id else g for g in state.grants)))


def admit_input(state: State, event: Input) -> Result:
    invalid = validate(state)
    if invalid or not isinstance(event, Input) or not all(type(v) is str and v for v in
            (event.identity, event.input_class, event.owner)) or not _exact(event.at):
        return Result(Code.INVALID_INPUT, state, invalid or "invalid input")
    prior = next((x for x in state.accepted if x.identity == event.identity), None)
    if prior is not None:
        return Result(Code.OK if prior == event else Code.INVALID_INPUT, state, "idempotent retry" if prior == event else "divergent identity")
    contract = next((c for c in state.contracts if c.input_class == event.input_class), None)
    if contract is None:
        return Result(Code.BLOCKED, state, "no profile declaration for input class")
    if (contract.participant_set_status is not ParticipantSetStatus.COMPLETE
            or contract.profile_identity != state.profile
            or contract.profile_revision != state.profile_revision
            or not contract.declaration_id or not contract.declaration_ref):
        return Result(Code.BLOCKED, state, "participant set is not complete/currently declared by active profile")
    if not contract.participants:
        return Result(Code.BLOCKED, state, "profile declares an empty participant set")
    if event.owner not in contract.participants:
        return Result(Code.BLOCKED, state, "direct owner is absent from declared participant set")
    members = [_participant(state, name) for name in contract.participants]
    if any(p is None for p in members):
        return Result(Code.BLOCKED, state, "declared participant is not present in active state")
    if any(p.horizon is not None and (p.horizon_generation != p.generation or p.horizon_revision != p.progress_revision)
           for p in members):
        return Result(Code.BLOCKED, state, "participant horizon validity metadata inconsistent")
    converted_progress = [_common_progress(state, p) for p in members]
    if any(value is None for value in converted_progress):
        return Result(Code.INDETERMINATE, state,
                      "complete participant set has missing/invalid/incomparable progress conversion")
    frontier = max(converted_progress + ([state.watermark] if state.watermark is not None else []))
    if event.at <= frontier:
        return Result(Code.LATE_INPUT, state, "input is at/behind effective admission frontier")
    affected = set(contract.participants)
    if any(g.participant in affected and g.status is GrantStatus.IN_FLIGHT for g in state.grants):
        return Result(Code.BLOCKED, state, "in-flight grant requires an explicit safe-boundary report")
    updated_participants = tuple(
        replace(p, generation=p.generation + 1, horizon=None,
                horizon_revision=None, horizon_generation=None)
        if p.identity in affected else p for p in state.participants)
    # Admission linearizes here. Every older uncommitted grant is fenced atomically.
    updated_grants = tuple(
        replace(g, status=GrantStatus.FENCED)
        if g.participant in affected and g.status in (GrantStatus.ISSUED, GrantStatus.IN_FLIGHT)
        else g for g in state.grants)
    next_state = replace(state, participants=updated_participants, grants=updated_grants,
                         accepted=state.accepted + (event,),
                         admission_revision=state.admission_revision + 1)
    return Result(Code.OK, next_state)


def snapshot(state: State) -> State:
    if validate(state) is not None:
        raise ValueError("cannot snapshot invalid candidate state")
    return state


def restore(saved: State) -> Result:
    if validate(saved) is not None:
        return Result(Code.INVALID_INPUT, saved, "snapshot invalid")
    return Result(Code.OK, saved)


def effective_frontier(state: State, input_class: str) -> Fraction | None:
    contract = next((c for c in state.contracts if c.input_class == input_class), None)
    if (contract is None or contract.participant_set_status is not ParticipantSetStatus.COMPLETE
            or contract.profile_identity != state.profile
            or contract.profile_revision != state.profile_revision
            or not contract.declaration_id or not contract.declaration_ref
            or not contract.participants):
        return None
    members = [_participant(state, name) for name in contract.participants]
    if any(p is None for p in members):
        return None
    converted_progress = [_common_progress(state, p) for p in members]
    if any(value is None for value in converted_progress):
        return None
    return max(converted_progress + ([state.watermark] if state.watermark is not None else []))
