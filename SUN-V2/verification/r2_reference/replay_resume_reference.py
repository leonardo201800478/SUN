"""R2-T12 replay continuation over the immutable T11 snapshot log.

This module deliberately consumes only the accepted ReplayLog prefix stored in
MachineState. Admission remains owned by replay_reference; this module does not
re-admit, reorder, or reinterpret inputs during restore/resume.
"""
from __future__ import annotations

from dataclasses import dataclass, replace
from enum import Enum

from snapshot_reference import (
    MachineState,
    ReplayInputEffect,
    ReplayLogEntry,
    _validate_state,
)


class ReplayResumeCode(str, Enum):
    OK = "Ok"
    COMPLETE = "Complete"
    INVALID_INPUT = "InvalidInput"


@dataclass(frozen=True)
class ReplayResumeEvaluation:
    code: ReplayResumeCode
    state: MachineState
    entry: ReplayLogEntry | None = None
    detail: str = ""


def apply_next_replay_input(state: MachineState) -> ReplayResumeEvaluation:
    """Consume exactly the next accepted log entry without re-admission.

    The cursor is the zero-based count of the already-consumed one-based log
    prefix. The immutable log and consumed-effect ledger are updated together
    in one frozen-state replacement. Reaching the end is an idempotent no-op.
    """
    invalid = _validate_state(state)
    if invalid is not None:
        return ReplayResumeEvaluation(
            ReplayResumeCode.INVALID_INPUT, state, detail=invalid,
        )

    log = state.replay_log
    if log is None:
        return ReplayResumeEvaluation(
            ReplayResumeCode.INVALID_INPUT, state,
            detail="replay log is unavailable",
        )
    if state.input_cursor == len(log.entries):
        return ReplayResumeEvaluation(ReplayResumeCode.COMPLETE, state)

    entry = log.entries[state.input_cursor]
    effect_identity = f"replay-input:{state.profile}:{entry.identity}"
    effect = ReplayInputEffect(
        input_identity=entry.identity,
        effect_identity=effect_identity,
        disposition="committed",
        transaction_identity=None,
    )
    updated = replace(
        state,
        input_cursor=state.input_cursor + 1,
        consumed_input_ids=state.consumed_input_ids + (entry.identity,),
        consumed_input_effects=state.consumed_input_effects + (effect,),
    )
    return ReplayResumeEvaluation(ReplayResumeCode.OK, updated, entry=entry)
