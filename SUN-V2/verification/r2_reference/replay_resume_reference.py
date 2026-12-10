"""R2 bridge from a restored T11 MachineState to T12 replay continuation.

ReplayState owns admission metadata; MachineState owns the snapshot's immutable
accepted log, consumed prefix, effect ledger and causal-line identity. This
bridge validates their common projection before restoring the replay cursor.
It does not pretend that MachineState serializes admission-only batch/horizon
bookkeeping which is not part of its schema. The caller must thread forward the
immutable registry returned by `restore()`; this bridge checks the operation's
membership and the registry's global identity constraints.
"""
from __future__ import annotations

from dataclasses import replace

from replay_reference import (
    ReplayState,
    _validate_state as _validate_replay_state,
)
from snapshot_reference import (
    MachineState,
    ReplayInputEffect,
    RestoreOperationRecord,
    SnapshotArtifact,
    RestoreRegistry,
    _validate_restore_registry,
    _restored_line_id,
    _snapshot_fingerprint,
    _validate_state as _validate_machine_state,
)


def restore_replay_state_from_snapshot(
    admission_state: ReplayState,
    restored_machine: MachineState,
    *,
    source_snapshot: SnapshotArtifact,
    restore_operation: RestoreOperationRecord,
    restore_registry: RestoreRegistry,
) -> ReplayState:
    """Rebind the T12 replay cursor/effect prefix from a restored T11 snapshot.

    The admission state supplies only the R2 admission-model metadata that
    MachineState does not represent (participant horizons and accepted-batch
    reservation history). The restore operation must also belong to the validated
    registry returned by the restore operation. Before using it, this function proves that profile,
    contracts, watermark, participant progress and every accepted log entry
    agree with the restored snapshot. The snapshot alone supplies applied_ids
    and virtual_effects; the function never trusts the pre-snapshot cursor.
    """
    admission_error = _validate_replay_state(admission_state)
    machine_error = _validate_machine_state(restored_machine)
    if admission_error is not None:
        raise ValueError("invalid admission state: " + admission_error)
    if machine_error is not None:
        raise ValueError("invalid restored machine state: " + machine_error)
    if admission_state.recalculate_required or admission_state.pending_obligations:
        raise ValueError("admission state is not at a resumable causal cut")

    if not isinstance(source_snapshot, SnapshotArtifact):
        raise ValueError("restore bridge requires the immutable source snapshot")
    source_error = _validate_machine_state(source_snapshot.state)
    if source_error is not None:
        raise ValueError("invalid source snapshot state: " + source_error)
    if (
        source_snapshot.profile != source_snapshot.state.profile
        or source_snapshot.model_version != source_snapshot.state.model_version
        or source_snapshot.profile_revision != source_snapshot.state.profile_revision
        or source_snapshot.replay_log != source_snapshot.state.replay_log
    ):
        raise ValueError("source snapshot metadata disagrees with its immutable state")
    if not isinstance(restore_operation, RestoreOperationRecord):
        raise ValueError("restore bridge requires a registered restore operation record")
    registry_error = _validate_restore_registry(restore_registry)
    if registry_error is not None:
        raise ValueError("invalid restore registry: " + registry_error)
    if restore_operation not in restore_registry.operations:
        raise ValueError("restore operation is not a member of the supplied registry")
    if (
        type(restore_operation.restore_operation_id) is not str
        or not restore_operation.restore_operation_id.strip()
        or restore_operation.snapshot_fingerprint != _snapshot_fingerprint(source_snapshot)
        or restore_operation.parent_causal_line_id != source_snapshot.state.causal_line_id
    ):
        raise ValueError("restore operation does not identify the supplied source snapshot and parent line")
    expected_child_line = _restored_line_id(
        restore_operation.restore_operation_id,
        source_snapshot.state.causal_line_id,
        restore_operation.snapshot_fingerprint,
    )
    if restore_operation.restored_causal_line_id != expected_child_line:
        raise ValueError("restore operation child line is not derived from its source identity")
    if admission_state.causal_line_id != source_snapshot.state.causal_line_id:
        raise ValueError("admission state causal line differs from snapshot source line")
    expected_restored_machine = replace(
        source_snapshot.state,
        causal_line_id=expected_child_line,
        pending_microsteps=tuple(
            replace(item, causal_line_id=expected_child_line)
            for item in source_snapshot.state.pending_microsteps
        ),
    )
    if restored_machine != expected_restored_machine:
        raise ValueError("restored machine does not match the registry-backed snapshot fork")

    log = restored_machine.replay_log
    if log is None:
        raise ValueError("restored snapshot has no replay log")
    if restored_machine.profile != admission_state.profile:
        raise ValueError("restored snapshot profile differs from admission state")

    identity = admission_state.replay_identity
    if identity is None:
        raise ValueError("admission state has no immutable replay identity")
    if (
        identity.replay_id != restored_machine.replay_id
        or identity.rom_sha256 != restored_machine.rom_sha256
        or identity.initial_state_sha256 != restored_machine.initial_state_sha256
        or identity.contract_version != restored_machine.contract_version
        or identity.model_version != restored_machine.model_version
        or identity.profile_revision != restored_machine.profile_revision
    ):
        raise ValueError("restored snapshot replay identity differs from admission state")

    if restored_machine.input_contracts != admission_state.contracts:
        raise ValueError("restored snapshot input contracts differ from admission state")
    if restored_machine.watermark != admission_state.watermark:
        raise ValueError("restored snapshot watermark differs from admission state")

    participant_progress = {
        item.name: item.progress_common for item in admission_state.participants
    }
    domain_progress = {
        item.name: item.progress_common for item in restored_machine.domains
    }
    if participant_progress != domain_progress:
        raise ValueError("restored snapshot participant progress differs from admission state")

    accepted = admission_state.accepted
    if len(log.entries) != len(accepted):
        raise ValueError("restored replay log length differs from accepted admission log")
    for accepted_item, log_item in zip(accepted, log.entries):
        event = accepted_item.event
        if (
            accepted_item.sequence != log_item.sequence
            or event.identity != log_item.identity
            or event.input_class != log_item.input_class
            or event.owner != log_item.owner
            or event.at_common != log_item.at_common
            or event.payload != log_item.payload
            or event.participants != log_item.participants
            or event.logical_order != log_item.logical_order
            or event.commutative != log_item.commutative
        ):
            raise ValueError("restored replay log differs from accepted admission sequence")

    cursor = restored_machine.input_cursor
    consumed_ids = tuple(restored_machine.consumed_input_ids)
    if cursor != len(consumed_ids) or not 0 <= cursor <= len(log.entries):
        raise ValueError("restored replay cursor is not the consumed log prefix")
    expected_prefix = tuple(item.identity for item in log.entries[:cursor])
    if consumed_ids != expected_prefix:
        raise ValueError("restored consumed IDs do not match the accepted log prefix")

    expected_effects = tuple(
        ReplayInputEffect(
            input_identity=item.identity,
            effect_identity=f"replay-input:{restored_machine.profile}:{item.identity}",
            disposition="committed",
            transaction_identity=None,
        )
        for item in log.entries[:cursor]
    )
    if restored_machine.consumed_input_effects != expected_effects:
        raise ValueError("restored effect ledger does not match the consumed log prefix")

    # These fields are reconstructed from the restored artifact, not copied
    # from the pre-snapshot ReplayState. replay() then advances the same log.
    virtual_effects = tuple(
        (item.identity, item.payload) for item in log.entries[:cursor]
    )
    return replace(
        admission_state,
        applied_ids=consumed_ids,
        virtual_effects=virtual_effects,
        causal_line_id=restored_machine.causal_line_id,
    )
