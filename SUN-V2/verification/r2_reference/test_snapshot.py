"""R2-T11 snapshot/restore state and atomicity regressions."""
import unittest
from dataclasses import replace
from fractions import Fraction

from replay_reference import InputContract

from snapshot_reference import (
    AckCommit, AckPresence, CancellationRecord, ComponentStatePayload,
    DeadlineRecord, DeadlineState, DeviceAckEffect, DomainState,
    PhaseRelationRecord, PhaseEvidenceBindingRecord,
    InterruptLine, InterruptRecord, InterruptTransition,
    InterruptTransitionState, LineToken, MachineState, ReplayInputEffect,
    PendingMicrostepRecord, ReplayLogEntry, RestoreRegistry, SnapshotArtifact,
    SnapshotCode,
    TransactionRecord, TransactionState, WaitCycleRecord, WaitCycleState,
    WaitSampleRecord, WaitSource, build_component_payload, build_replay_log,
    capture, restore as restore_operation, validate_line_token,
)


def machine(**changes):
    values = dict(
        profile="SMS-NTSC",
        model_version="R1-0.3.22",
        domains=(DomainState("cpu", Fraction(10), Fraction(1, 3)),),
        watermark=Fraction(8),
        deadlines=(),
        transactions=(),
        interrupts=InterruptRecord(),
        input_cursor=0,
        replay_id="replay-default",
        rom_sha256="1" * 64,
        initial_state_sha256="2" * 64,
        contract_version="R1-v0.3.22",
        causal_line_id="line-root",
        consumed_input_ids=(),
        consumed_input_effects=(),
        profile_revision="SMS-NTSC-ABSTRACT-R2-1",
        input_contracts=(InputContract("port-write", ("cpu", "vdp")),),
        required_components=(
            "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
        ),
        component_payloads=tuple(
            build_component_payload(
                component_identity=name, component_kind=name,
                profile="SMS-NTSC",
                profile_revision="SMS-NTSC-ABSTRACT-R2-1",
                payload_version="1",
                payload_bytes=f"abstract-fixture:{name}:v1".encode("utf-8"),
            )
            for name in (
                "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
            )
        ),
        replay_log=build_replay_log(
            replay_id="replay-default",
            rom_sha256="1" * 64,
            profile="SMS-NTSC",
            initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22",
            model_version="R1-0.3.22",
            entries=(),
        ),
    )
    values.update(changes)
    return MachineState(**values)


def restore(active_state, artifact, *, expected_profile, expected_version):
    """Test helper supplies an explicit fresh restore operation and source line."""
    return restore_operation(
        active_state, artifact,
        expected_profile=expected_profile,
        expected_version=expected_version,
        restore_operation_id="test-restore-operation",
        parent_causal_line_id=artifact.state.causal_line_id,
        registry=RestoreRegistry(),
    )


class R2T11SnapshotTests(unittest.TestCase):
    def test_every_deadline_lifecycle_state_round_trips(self):
        for status in DeadlineState:
            committed = ("e1",) if status in (DeadlineState.DISPATCHED, DeadlineState.COMPLETED, DeadlineState.FAILED) else ()
            pending = ("e2",) if status in (DeadlineState.DISPATCHED, DeadlineState.FAILED) else ()
            error = "fault" if status is DeadlineState.FAILED else None
            deadline = DeadlineRecord("d", 1, Fraction(9), status, committed, pending, error)
            state = machine(deadlines=(deadline,))
            artifact = capture(state)
            self.assertEqual(artifact.code, SnapshotCode.OK)
            restored = restore(machine(), artifact.artifact, expected_profile="SMS-NTSC", expected_version="R1-0.3.22")
            self.assertEqual(restored.restored_state, replace(state, causal_line_id=restored.restored_state.causal_line_id), "R2-MUTATION: B_snapshot_restore_discards_failed_deadline_state")

    def test_ready_transaction_requires_a_reached_next_marker_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(transactions=(TransactionRecord(
            "tx", 1, TransactionState.READY, Fraction(5),
            next_marker=None,
        ),))
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_ready_transaction_without_marker")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            active, forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

    def test_completed_and_cancelled_transactions_reject_next_marker_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_transactions = (
            TransactionRecord(
                "completed", 1, TransactionState.COMPLETED, Fraction(5),
                next_marker="commit", committed_effects=("write",),
            ),
            TransactionRecord(
                "cancelled", 1, TransactionState.CANCELLED, Fraction(5),
                next_marker="write", pending_effects=("write",),
            ),
        )
        for tx in invalid_transactions:
            invalid_state = machine(transactions=(tx,))
            with self.subTest(state=tx.state):
                captured = capture(invalid_state)
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_terminal_transaction_next_marker")
                self.assertIsNone(captured.artifact)
                self.assertEqual(captured.active_state, invalid_state)

                forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                restored = restore(
                    active, forged, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(restored.active_state, active)
                self.assertIsNone(restored.restored_state)

    def test_scheduled_and_claimed_deadlines_reject_committed_effects_atomically(self):
        active = machine(watermark=Fraction(9))
        for status in (DeadlineState.SCHEDULED, DeadlineState.CLAIMED):
            invalid_state = machine(watermark=Fraction(0), deadlines=(DeadlineRecord(
                "d", 1, Fraction(5), status,
                committed_effects=("already-applied",),
                pending_effects=("still-pending",),
            ),))
            with self.subTest(status=status):
                captured = capture(invalid_state)
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_pre_dispatch_deadline_commits")
                self.assertIsNone(captured.artifact)
                self.assertEqual(captured.active_state, invalid_state)

                forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                restored = restore(
                    active, forged, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(restored.active_state, active)
                self.assertIsNone(restored.restored_state)

    def test_cancelled_and_superseded_deadlines_reject_committed_effects_atomically(self):
        active = machine(watermark=Fraction(9))
        for status in (DeadlineState.CANCELLED, DeadlineState.SUPERSEDED):
            invalid_state = machine(deadlines=(DeadlineRecord(
                "d", 1, Fraction(5), status,
                committed_effects=("already-applied",),
            ),))
            with self.subTest(status=status):
                captured = capture(invalid_state)
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: terminal deadline cannot retain committed effects")
                self.assertIsNone(captured.artifact)
                self.assertEqual(captured.active_state, invalid_state)

                forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                restored = restore(
                    active, forged, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(restored.active_state, active)
                self.assertIsNone(restored.restored_state)

        # Pending effects may remain in the immutable ledger after cancellation;
        # the terminal state, not deletion of history, prevents their dispatch.
        cancelled_pending = machine(deadlines=(DeadlineRecord(
            "d-pending", 1, Fraction(5), DeadlineState.CANCELLED,
            pending_effects=("suppressed-effect",),
        ),))
        self.assertEqual(capture(cancelled_pending).code, SnapshotCode.OK)

    def test_cancelled_transaction_rejects_committed_effects_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(transactions=(TransactionRecord(
            "cancelled", 1, TransactionState.CANCELLED, Fraction(5),
            committed_effects=("already-applied",),
        ),))
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: cancelled transaction cannot retain committed effects")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            active, forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

    def test_cancelled_transaction_preserves_suppressed_pending_effect_ledger(self):
        state = machine(transactions=(TransactionRecord(
            "cancelled-pending", 1, TransactionState.CANCELLED, Fraction(5),
            pending_effects=("suppressed-effect",),
        ),))
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact,
            expected_profile="SMS-NTSC", expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(
            restored.restored_state.transactions[0].pending_effects,
            ("suppressed-effect",),
        )

    def test_every_bus_transaction_control_state_round_trips(self):
        for status in TransactionState:
            error = "fault" if status is TransactionState.FAILED else None
            pending = () if status is TransactionState.COMPLETED else ("w2",)
            not_started = status is TransactionState.CREATED
            cancelled = status is TransactionState.CANCELLED
            tx = TransactionRecord(
                "tx", 2, status, Fraction(0) if not_started else Fraction(5),
                next_marker=(
                    None if status in (TransactionState.COMPLETED, TransactionState.CANCELLED)
                    else "commit"
                ),
                wait_source="fixture_wait" if status is TransactionState.WAITING else None,
                wait_cycle=(
                    WaitCycleRecord(
                        WaitSource.FIXTURE_WAIT, 0, 0, 1,
                        (WaitSampleRecord("sample-1", "T2", Fraction(5), True),),
                        WaitCycleState.WAITING, "TW-1", "wait-token", Fraction(5),
                    )
                    if status is TransactionState.WAITING else None
                ),
                sampled=() if not_started or cancelled else (("read", "0x44"),),
                committed_effects=() if not_started or cancelled else ("w1",),
                pending_effects=pending, error=error,
            )
            state = machine(transactions=(tx,))
            artifact = capture(state)
            self.assertEqual(artifact.code, SnapshotCode.OK)
            restored = restore(
                machine(), artifact.artifact,
                expected_profile="SMS-NTSC", expected_version="R1-0.3.22",
            )
            self.assertEqual(
                restored.restored_state,
                replace(state, causal_line_id=restored.restored_state.causal_line_id),
            )

    def test_pending_ack_commit_cannot_cross_closed_watermark(self):
        active = machine(watermark=Fraction(9))
        for commit_at in (Fraction(7), Fraction(8)):
            invalid_state = machine(
                watermark=Fraction(8),
                interrupts=InterruptRecord(
                    accepted="INT",
                    acknowledge_active=True,
                    acknowledge_started=True,
                    device_effect_presence=AckPresence.PRESENT,
                    device_effect_commit=AckCommit.PENDING,
                    commit_at_common=commit_at,
                    device_effects=(DeviceAckEffect(
                        "VDP", "ack-effect", AckPresence.PRESENT,
                        AckCommit.PENDING, commit_at,
                    ),),
                ),
            )
            with self.subTest(commit_at=commit_at):
                captured = capture(invalid_state)
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_pending_ack_commit_at_closed_watermark")
                self.assertIsNone(captured.artifact)
                self.assertEqual(captured.active_state, invalid_state)

                forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                restored = restore(
                    active, forged, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(restored.active_state, active)
                self.assertIsNone(restored.restored_state)

    def test_pending_ack_commit_requires_active_acknowledge_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(
            watermark=Fraction(8),
            interrupts=InterruptRecord(
                accepted="INT",
                acknowledge_active=False,
                acknowledge_started=True,
                device_effect_presence=AckPresence.PRESENT,
                device_effect_commit=AckCommit.PENDING,
                commit_at_common=Fraction(12),
                device_effects=(DeviceAckEffect(
                    "VDP", "ack-effect", AckPresence.PRESENT,
                    AckCommit.PENDING, Fraction(12),
                ),),
            ),
        )
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_pending_ack_commit_without_active_acknowledge")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            active, forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

        supported_pending = machine(
            interrupts=InterruptRecord(
                accepted="INT",
                acknowledge_active=True,
                acknowledge_started=True,
                device_effect_presence=AckPresence.PRESENT,
                device_effect_commit=AckCommit.PENDING,
                commit_at_common=Fraction(12),
                device_effects=(DeviceAckEffect(
                    "VDP", "ack-effect", AckPresence.PRESENT,
                    AckCommit.PENDING, Fraction(12),
                ),),
            ),
        )
        self.assertEqual(capture(supported_pending).code, SnapshotCode.OK)

    def test_ack_commit_coordinate_requires_a_present_device_effect(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(interrupts=InterruptRecord(
            device_effect_presence=AckPresence.NONE,
            device_effect_commit=AckCommit.NOT_APPLICABLE,
            commit_at_common=Fraction(3),
        ))
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_ack_commit_coordinate_without_effect")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            active, forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

    def test_interrupt_vector_sample_must_be_nonblank_when_present(self):
        active = machine(watermark=Fraction(9))
        for vector in ("", "   "):
            invalid_state = machine(interrupts=InterruptRecord(
                accepted="INT", vector_sampled=vector,
                device_effect_presence=AckPresence.NONE,
                device_effect_commit=AckCommit.NOT_APPLICABLE,
            ))
            with self.subTest(vector=repr(vector)):
                captured = capture(invalid_state)
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_blank_interrupt_vector_sample")
                self.assertIsNone(captured.artifact)
                self.assertEqual(captured.active_state, invalid_state)

                forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                restored = restore(
                    active, forged, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(restored.active_state, active)
                self.assertIsNone(restored.restored_state)

    def test_acknowledge_and_vector_sample_require_accepted_int_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_cases = (
            (machine(interrupts=InterruptRecord(acknowledge_active=True)), "R2-MUTATION: B_snapshot_accepts_acknowledge_without_accepted_int"),
            (machine(interrupts=InterruptRecord(accepted="NMI", acknowledge_active=True)), "R2-MUTATION: B_snapshot_accepts_acknowledge_without_accepted_int"),
            (machine(interrupts=InterruptRecord(vector_sampled="0x38")), "R2-MUTATION: B_snapshot_accepts_vector_without_started_int_acknowledge"),
            (machine(interrupts=InterruptRecord(accepted="NMI", vector_sampled="0x38")), "R2-MUTATION: B_snapshot_accepts_vector_without_started_int_acknowledge"),
        )
        for invalid_state, failure_marker in invalid_cases:
            with self.subTest(interrupts=invalid_state.interrupts):
                captured = capture(invalid_state)
                self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, failure_marker)
                self.assertIsNone(captured.artifact)
                self.assertEqual(captured.active_state, invalid_state)

                forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                restored = restore(
                    active, forged, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(restored.active_state, active)
                self.assertIsNone(restored.restored_state)

        supported_active = machine(interrupts=InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
        ))
        self.assertEqual(capture(supported_active).code, SnapshotCode.OK)
        supported_completed = machine(interrupts=InterruptRecord(
            accepted="INT", acknowledge_active=False, acknowledge_started=True,
            vector_sampled="0x38",
        ))
        self.assertEqual(capture(supported_completed).code, SnapshotCode.OK)

    def test_created_transaction_rejects_consumed_progress_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(transactions=(TransactionRecord(
            "tx", 0, TransactionState.CREATED, Fraction(1),
            next_marker="first-read",
        ),))
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_created_transaction_consumed_progress")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            active, forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

    def test_created_transaction_at_positive_admission_time_round_trips(self):
        state = machine(transactions=(TransactionRecord(
            "tx", 1, TransactionState.CREATED, Fraction(10),
            admitted_at_common=Fraction(10),
        ),))
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact,
            expected_profile="SMS-NTSC", expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state, replace(state, causal_line_id=restored.restored_state.causal_line_id))

    def test_created_transaction_rejects_applied_markers_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(transactions=(TransactionRecord(
            "tx", 0, TransactionState.CREATED, Fraction(0),
            sampled=(("read", "0x44"),), committed_effects=("w1",),
        ),))
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_created_transaction_with_applied_markers")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            active, forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(restored.active_state, active)
        self.assertIsNone(restored.restored_state)

    def test_snapshot_between_sample_and_commit_preserves_sample_and_pending_effect(self):
        tx = TransactionRecord(
            "tx", 0, TransactionState.IN_PROGRESS, Fraction(3), next_marker="commit",
            sampled=(("read-status", "0x81"),), pending_effects=("write-port",),
        )
        state = machine(transactions=(tx,))
        restored = restore(machine(), capture(state).artifact, expected_profile=state.profile, expected_version=state.model_version)
        self.assertEqual(restored.restored_state.transactions[0].sampled, (("read-status", "0x81"),))
        self.assertEqual(restored.restored_state.transactions[0].pending_effects, ("write-port",))

    def test_snapshot_after_commit_preserves_effect_without_reapplication(self):
        tx = TransactionRecord(
            "tx", 0, TransactionState.IN_PROGRESS, Fraction(4),
            committed_effects=("write-port",), pending_effects=("publish-irq",),
        )
        state = machine(transactions=(tx,))
        restored = restore(machine(), capture(state).artifact, expected_profile=state.profile, expected_version=state.model_version)
        self.assertEqual(restored.restored_state.transactions[0].committed_effects, ("write-port",))

    def test_ack_vector_and_device_commit_ledger_are_independent_in_snapshot(self):
        irq = InterruptRecord(
            int_level=True, accepted="INT", acknowledge_active=True,
            acknowledge_started=True, vector_sampled="0x38",
            device_effect_presence=AckPresence.PRESENT, device_effect_commit=AckCommit.PENDING,
            commit_at_common=Fraction(12),
            device_effects=(DeviceAckEffect(
                "VDP", "ack-effect", AckPresence.PRESENT,
                AckCommit.PENDING, Fraction(12),
            ),),
        )
        state = machine(interrupts=irq)
        restored = restore(machine(), capture(state).artifact, expected_profile=state.profile, expected_version=state.model_version)
        self.assertEqual(restored.restored_state.interrupts.vector_sampled, "0x38")
        self.assertEqual(restored.restored_state.interrupts.device_effect_commit, AckCommit.PENDING)

    def test_unknown_ack_effect_presence_returns_unsupported_without_artifact_or_mutation(self):
        irq = InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            device_effect_presence=AckPresence.UNKNOWN, device_effect_commit=AckCommit.UNKNOWN,
            device_effects=(DeviceAckEffect(
                "VDP", "ack-unknown", AckPresence.UNKNOWN, AckCommit.UNKNOWN,
            ),),
        )
        state = machine(interrupts=irq)
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.UNSUPPORTED)
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_unknown_ack_commit_boundary_returns_unsupported_without_artifact(self):
        irq = InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            device_effect_presence=AckPresence.PRESENT,
            device_effect_commit=AckCommit.PENDING, commit_at_common=None,
            device_effects=(DeviceAckEffect(
                "VDP", "ack-pending", AckPresence.PRESENT, AckCommit.PENDING, None,
            ),),
        )
        result = capture(machine(interrupts=irq))
        self.assertEqual(result.code, SnapshotCode.UNSUPPORTED)
        self.assertIsNone(result.artifact)

    def test_unknown_ack_profile_does_not_block_snapshot_outside_ack_window(self):
        irq = InterruptRecord(device_effect_presence=AckPresence.UNKNOWN, device_effect_commit=AckCommit.UNKNOWN)
        state = machine(interrupts=irq)
        self.assertEqual(capture(state).code, SnapshotCode.OK)

    def test_known_profile_with_no_ack_device_effect_is_supported(self):
        irq = InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            vector_sampled="0x38",
        )
        self.assertEqual(capture(machine(interrupts=irq)).code, SnapshotCode.OK)

    def test_wrong_profile_restore_is_atomic(self):
        source = machine()
        artifact = capture(source).artifact
        active = machine(watermark=Fraction(9))
        result = restore(active, artifact, expected_profile="SG-1000", expected_version="R1-0.3.22")
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)

    def test_wrong_model_version_restore_is_atomic(self):
        source = machine()
        artifact = capture(source).artifact
        active = machine(watermark=Fraction(9))
        result = restore(active, artifact, expected_profile="SMS-NTSC", expected_version="other")
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)

    def test_failed_deadline_preserves_error_and_partial_effect_ledger(self):
        deadline = DeadlineRecord("d", 3, Fraction(9), DeadlineState.FAILED, ("effect-1",), ("effect-2",), "bus fault")
        state = machine(deadlines=(deadline,))
        restored = restore(machine(), capture(state).artifact, expected_profile=state.profile, expected_version=state.model_version)
        self.assertEqual(restored.restored_state.deadlines[0], deadline, "R2-MUTATION: B_snapshot_restore_discards_failed_deadline_state")

    def test_cancelled_old_generation_and_new_generation_are_both_preserved(self):
        records = (
            DeadlineRecord(
                "deadline", 1, Fraction(5), DeadlineState.SUPERSEDED,
                owner="vdp", effect_identity="effect-old",
            ),
            DeadlineRecord(
                "deadline", 2, Fraction(8), DeadlineState.SCHEDULED,
                owner="vdp", effect_identity="effect-new",
            ),
        )
        state = machine(watermark=Fraction(3), deadlines=records)
        restored = restore(machine(), capture(state).artifact, expected_profile=state.profile, expected_version=state.model_version)
        self.assertEqual(restored.restored_state.deadlines, records)

    def test_replay_log_owner_must_be_a_declared_participant(self):
        entry = ReplayLogEntry(
            1, "input-1", "port-write", "ghost", Fraction(3),
            "payload", ("cpu", "vdp"),
        )
        log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=(entry,),
        )
        invalid_state = machine(replay_log=log)
        captured = capture(invalid_state)
        self.assertEqual(captured.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: replay owner must belong to declared participants")
        self.assertIsNone(captured.artifact)
        self.assertEqual(captured.active_state, invalid_state)

        forged = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        restored = restore(
            machine(), forged, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.INCOMPATIBLE)
        self.assertIsNone(restored.restored_state)

    def test_replay_log_entries_must_match_profile_input_contract_exactly(self):
        valid = ReplayLogEntry(1, "input-1", "port-write", "cpu", Fraction(3), "payload", ("cpu", "vdp"))
        invalid_entries = (
            replace(valid, input_class="unregistered-class"),
            replace(valid, participants=("cpu",)),
            replace(valid, participants=("cpu", "vdp", "psg")),
        )
        for entry in invalid_entries:
            log = build_replay_log(
                replay_id="replay-default", rom_sha256="1" * 64,
                profile="SMS-NTSC", initial_state_sha256="2" * 64,
                contract_version="R1-v0.3.22", model_version="R1-0.3.22",
                entries=(entry,),
            )
            state = machine(replay_log=log)
            with self.subTest(input_class=entry.input_class, participants=entry.participants):
                result = capture(state)
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: replay entry must match the profile input-class participant set")
                self.assertIsNone(result.artifact)
                self.assertEqual(result.active_state, state)
        reordered = replace(valid, participants=("vdp", "cpu"))
        log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=(reordered,),
        )
        self.assertEqual(capture(machine(replay_log=log)).code, SnapshotCode.OK)

    def test_restore_rejects_profile_input_contract_drift_atomically(self):
        artifact = capture(machine()).artifact
        active = machine(input_contracts=(InputContract("port-write", ("cpu",)),))
        result = restore(active, artifact, expected_profile="SMS-NTSC", expected_version="R1-0.3.22")
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE, "R2-MUTATION: restore must match active profile input contracts")
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)

    def test_replay_cursor_and_domain_residual_are_preserved(self):
        entries = tuple(
            ReplayLogEntry(
                sequence, f"input-{sequence}", "port-write", "cpu",
                Fraction(sequence), f"payload-{sequence}", ("cpu", "vdp"),
                logical_order=sequence,
            )
            for sequence in range(1, 124)
        )
        log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=entries,
        )
        state = machine(
            input_cursor=123,
            consumed_input_ids=tuple(item.identity for item in entries[:123]),
            consumed_input_effects=tuple(
                ReplayInputEffect(item.identity, f"effect-{item.sequence}", "committed")
                for item in entries[:123]
            ),
            replay_log=log,
            domains=(DomainState("cpu", Fraction(11), Fraction(2, 7)),),
        )
        restored = restore(
            machine(), capture(state).artifact,
            expected_profile="SMS-NTSC", expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.restored_state.input_cursor, 123)
        self.assertEqual(restored.restored_state.consumed_input_ids, state.consumed_input_ids)
        self.assertEqual(restored.restored_state.replay_log, log)
        self.assertEqual(restored.restored_state.domains, state.domains)

    def test_replay_cursor_must_match_exact_consumed_log_prefix(self):
        entries = (
            ReplayLogEntry(1, "input-1", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp")),
            ReplayLogEntry(2, "input-2", "port-write", "cpu", Fraction(4), "B", ("cpu", "vdp")),
        )
        log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=entries,
        )
        invalid_states = (
            machine(input_cursor=3, consumed_input_ids=("input-1", "input-2"), replay_log=log),
            machine(
                input_cursor=1, consumed_input_ids=("input-2",), replay_log=log,
                consumed_input_effects=(ReplayInputEffect("input-1", "effect-1", "committed"),),
            ),
            machine(input_cursor=2, consumed_input_ids=("input-1",), replay_log=log),
        )
        for state in invalid_states:
            with self.subTest(cursor=state.input_cursor, consumed=state.consumed_input_ids):
                result = capture(state)
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_ignores_cursor_prefix_divergence")
                self.assertIsNone(result.artifact)
                self.assertEqual(result.active_state, state)

    def test_consumed_input_requires_effect_or_pending_transaction_in_same_cut(self):
        entry = ReplayLogEntry(1, "input-1", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"))
        log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=(entry,),
        )
        missing_effect = machine(
            input_cursor=1, consumed_input_ids=("input-1",), replay_log=log,
        )
        self.assertEqual(capture(missing_effect).code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_consumed_input_without_effect_record")

        pending_tx = TransactionRecord(
            "tx-input-1", 1, TransactionState.IN_PROGRESS, Fraction(3),
            next_marker="commit", pending_effects=("write-port",),
        )
        pending_effect = ReplayInputEffect(
            "input-1", "write-port", "pending_transaction", "tx-input-1",
        )
        supported = machine(
            input_cursor=1, consumed_input_ids=("input-1",),
            consumed_input_effects=(pending_effect,),
            replay_log=log, transactions=(pending_tx,),
        )
        captured = capture(supported)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state.consumed_input_effects, (pending_effect,))
        self.assertEqual(restored.restored_state.transactions, (pending_tx,))

    def test_pending_replay_effect_cannot_reference_cancelled_transaction(self):
        entry = ReplayLogEntry(
            1, "input-1", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"),
        )
        log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=(entry,),
        )
        cancelled = TransactionRecord(
            "tx-input-1", 1, TransactionState.CANCELLED, Fraction(3),
            pending_effects=("write-port",),
        )
        pending_effect = ReplayInputEffect(
            "input-1", "write-port", "pending_transaction", "tx-input-1",
        )
        state = machine(
            input_cursor=1, consumed_input_ids=("input-1",),
            consumed_input_effects=(pending_effect,),
            replay_log=log, transactions=(cancelled,),
        )
        result = capture(state)
        self.assertEqual(
            result.code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: pending replay effect cannot reference a cancelled transaction",
        )
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_replay_log_digest_and_identity_are_validated_before_capture(self):
        entry = ReplayLogEntry(1, "input-1", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"))
        valid_log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=(entry,),
        )
        forged_digest = replace(valid_log, digest="0" * 64)
        forged_identity = replace(valid_log, replay_id="other-replay")
        for log in (forged_digest, forged_identity):
            state = machine(replay_log=log)
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_ignores_replay_log_digest_mismatch")
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)

    def test_replay_log_rejects_ambiguous_or_noncanonical_same_time_order(self):
        invalid_groups = (
            (
                ReplayLogEntry(1, "input-a", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp")),
                ReplayLogEntry(2, "input-b", "port-write", "cpu", Fraction(3), "B", ("cpu", "vdp")),
            ),
            (
                ReplayLogEntry(1, "input-a", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"), logical_order=1),
                ReplayLogEntry(2, "input-b", "port-write", "cpu", Fraction(3), "B", ("cpu", "vdp"), logical_order=1),
            ),
            (
                ReplayLogEntry(1, "input-b", "port-write", "cpu", Fraction(3), "B", ("cpu", "vdp"), logical_order=2),
                ReplayLogEntry(2, "input-a", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"), logical_order=1),
            ),
            (
                ReplayLogEntry(1, "input-z", "port-write", "cpu", Fraction(3), "Z", ("cpu", "vdp"), commutative=True),
                ReplayLogEntry(2, "input-a", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"), commutative=True),
            ),
        )
        for entries in invalid_groups:
            log = build_replay_log(
                replay_id="replay-default", rom_sha256="1" * 64,
                profile="SMS-NTSC", initial_state_sha256="2" * 64,
                contract_version="R1-v0.3.22", model_version="R1-0.3.22",
                entries=entries,
            )
            state = machine(replay_log=log)
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_ambiguous_same_time_replay_entries")
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)

        ordered = (
            ReplayLogEntry(1, "input-a", "port-write", "cpu", Fraction(3), "A", ("cpu", "vdp"), logical_order=1),
            ReplayLogEntry(2, "input-b", "port-write", "cpu", Fraction(3), "B", ("cpu", "vdp"), logical_order=2),
        )
        valid_log = build_replay_log(
            replay_id="replay-default", rom_sha256="1" * 64,
            profile="SMS-NTSC", initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22", model_version="R1-0.3.22",
            entries=ordered,
        )
        self.assertEqual(capture(machine(replay_log=valid_log)).code, SnapshotCode.OK)

    def test_replay_log_identity_must_match_machine_rom_initial_state_and_contract(self):
        for changes in (
            {"rom_sha256": "3" * 64},
            {"initial_state_sha256": "4" * 64},
            {"contract_version": "R1-v0.3.20"},
        ):
            state = machine(**changes)
            with self.subTest(changes=changes):
                result = capture(state)
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_replay_log_with_wrong_rom_identity")
                self.assertIsNone(result.artifact)
                self.assertEqual(result.active_state, state)

    def test_restore_rejects_active_machine_with_different_replay_identity(self):
        artifact = capture(machine()).artifact
        identities = (
            {"rom_sha256": "3" * 64},
            {"initial_state_sha256": "4" * 64},
            {"contract_version": "R1-v0.3.20"},
        )
        for changes in identities:
            rom = changes.get("rom_sha256", "1" * 64)
            initial = changes.get("initial_state_sha256", "2" * 64)
            contract = changes.get("contract_version", "R1-v0.3.22")
            active_log = build_replay_log(
                replay_id="replay-default", rom_sha256=rom,
                profile="SMS-NTSC", initial_state_sha256=initial,
                contract_version=contract, model_version="R1-0.3.22",
                entries=(),
            )
            active = machine(**changes, replay_log=active_log)
            result = restore(
                active, artifact, expected_profile="SMS-NTSC",
                expected_version="R1-0.3.22",
            )
            with self.subTest(changes=changes):
                self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(result.active_state, active)
                self.assertIsNone(result.restored_state)

    def test_missing_replay_log_is_unsupported_without_artifact_or_mutation(self):
        state = machine(replay_log=None)
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.UNSUPPORTED)
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_restore_rejects_artifact_with_divergent_replay_log_atomically(self):
        state = machine()
        artifact = capture(state).artifact
        divergent = replace(artifact, replay_log=None)
        active = machine(watermark=Fraction(9))
        result = restore(
            active, divergent, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)

    def test_invalid_duplicate_deadline_identity_prevents_snapshot(self):
        deadline = DeadlineRecord("same", 0, Fraction(1), DeadlineState.SCHEDULED)
        state = machine(deadlines=(deadline, deadline))
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.INVALID_INPUT)
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_optional_error_metadata_must_be_nonblank_text(self):
        bad_deadline = machine(deadlines=(DeadlineRecord(
            "d", 0, Fraction(5), DeadlineState.SCHEDULED, error=[],
        ),))
        bad_transaction = machine(transactions=(TransactionRecord(
            "tx", 0, TransactionState.CANCELLED, Fraction(5), error=[],
        ),))
        for state in (bad_deadline, bad_transaction):
            with self.subTest(state=state):
                result = capture(state)
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_malformed_optional_error_metadata")
                self.assertIsNone(result.artifact)
                self.assertEqual(result.active_state, state)

    def test_restore_rejects_malformed_optional_error_metadata_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_states = (
            machine(deadlines=(DeadlineRecord(
                "d", 0, Fraction(5), DeadlineState.SCHEDULED, error=[],
            ),)),
            machine(transactions=(TransactionRecord(
                "tx", 0, TransactionState.CANCELLED, Fraction(5), error=[],
            ),)),
        )
        for invalid_state in invalid_states:
            with self.subTest(state=invalid_state):
                artifact = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
                result = restore(
                    active, artifact, expected_profile="SMS-NTSC",
                    expected_version="R1-0.3.22",
                )
                self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
                self.assertEqual(result.active_state, active)
                self.assertIsNone(result.restored_state)

    def test_invalid_transaction_next_marker_prevents_snapshot(self):
        tx = TransactionRecord(
            "tx", 1, TransactionState.IN_PROGRESS, Fraction(5), next_marker=[],
        )
        state = machine(transactions=(tx,))
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_invalid_transaction_next_marker")
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_restore_rejects_invalid_transaction_next_marker_atomically(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(transactions=(TransactionRecord(
            "tx", 1, TransactionState.IN_PROGRESS, Fraction(5), next_marker=[],
        ),))
        artifact = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        result = restore(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)

    def test_failed_transaction_does_not_auto_recover_on_restore(self):
        tx = TransactionRecord(
            "tx", 0, TransactionState.FAILED, Fraction(5),
            committed_effects=("w1",), pending_effects=("w2",), error="fault",
        )
        state = machine(transactions=(tx,))
        restored = restore(machine(), capture(state).artifact, expected_profile=state.profile, expected_version=state.model_version)
        self.assertEqual(restored.restored_state.transactions[0].state, TransactionState.FAILED)
        self.assertEqual(restored.restored_state.transactions[0].committed_effects, ("w1",))

    def test_invalid_artifact_does_not_partially_replace_active_state(self):
        active = machine(watermark=Fraction(9))
        invalid_state = machine(deadlines=(DeadlineRecord("d", -1, Fraction(1), DeadlineState.SCHEDULED),))
        invalid_artifact = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", invalid_state)
        result = restore(active, invalid_artifact, expected_profile="SMS-NTSC", expected_version="R1-0.3.22")
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)


    def test_restore_rejects_forged_unsupported_ack_artifact_atomically(self):
        active = machine(watermark=Fraction(9))
        ambiguous = machine(interrupts=InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            device_effect_presence=AckPresence.UNKNOWN, device_effect_commit=AckCommit.UNKNOWN,
            device_effects=(DeviceAckEffect(
                "VDP", "ack-unknown", AckPresence.UNKNOWN, AckCommit.UNKNOWN,
            ),),
        ))
        artifact = SnapshotArtifact("SMS-NTSC", "R1-0.3.22", ambiguous)
        result = restore(active, artifact, expected_profile="SMS-NTSC", expected_version="R1-0.3.22")
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)


    def test_restore_requires_stable_operation_and_parent_line_ids(self):
        artifact = capture(machine()).artifact
        result = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", registry=RestoreRegistry(),
        )
        self.assertEqual(result.code, SnapshotCode.INVALID_INPUT)
        self.assertEqual(result.active_state, machine())
        self.assertIsNone(result.restored_state)

    def test_restore_requires_explicit_registry(self):
        active = machine()
        artifact = capture(machine()).artifact
        result = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
            restore_operation_id="restore-without-registry",
            parent_causal_line_id="line-root", registry=None,
        )
        self.assertEqual(
            result.code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: restore must reject an omitted registry",
        )
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)
        self.assertEqual(result.restore_registry, RestoreRegistry())

    def test_restore_operation_retry_is_idempotent_for_same_snapshot_and_parent(self):
        artifact = capture(machine()).artifact
        active = machine(watermark=Fraction(9))
        first = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-1",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        retry = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-1",
            parent_causal_line_id="line-root", registry=first.restore_registry,
        )
        self.assertEqual(first.code, SnapshotCode.OK)
        self.assertEqual(retry.code, SnapshotCode.OK)
        self.assertEqual(retry.restored_state, first.restored_state)
        self.assertEqual(retry.restore_registry, first.restore_registry)
        self.assertEqual(len(retry.restore_registry.operations), 1)
        self.assertEqual(first.restored_state.causal_line_id != "line-root", True)

    def test_restore_operation_id_reuse_with_divergent_snapshot_or_parent_is_invalid(self):
        artifact = capture(machine()).artifact
        active = machine()
        first = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-1",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        changed_artifact = capture(
            machine(domains=(DomainState("cpu", Fraction(11), Fraction(1, 3)),))
        ).artifact
        divergent_snapshot = restore_operation(
            active, changed_artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-1",
            parent_causal_line_id="line-root", registry=first.restore_registry,
        )
        divergent_parent = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-1",
            parent_causal_line_id="other-parent", registry=first.restore_registry,
        )
        for result in (divergent_snapshot, divergent_parent):
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_restore_accepts_operation_id_with_divergent_snapshot")
            self.assertEqual(result.active_state, active)
            self.assertIsNone(result.restored_state)
            self.assertEqual(result.restore_registry, first.restore_registry)

    def test_restore_rejects_forged_registry_child_line_atomically(self):
        artifact = capture(machine()).artifact
        active = machine()
        first = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-forged",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        original = first.restore_registry.operations[0]
        forged = replace(original, restored_causal_line_id="line-forged-child")
        forged_registry = RestoreRegistry((forged,))
        result = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-forged",
            parent_causal_line_id="line-root", registry=forged_registry,
        )
        self.assertEqual(
            result.code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: B_restore_accepts_forged_registry_child_line",
        )
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)
        self.assertEqual(result.restore_registry, forged_registry)

    def test_distinct_restore_operations_create_independent_sibling_lines(self):
        artifact = capture(machine()).artifact
        active = machine()
        first = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-A",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        second = restore_operation(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-B",
            parent_causal_line_id="line-root", registry=first.restore_registry,
        )
        self.assertEqual(first.code, SnapshotCode.OK)
        self.assertEqual(second.code, SnapshotCode.OK)
        self.assertNotEqual(
            first.restored_state.causal_line_id,
            second.restored_state.causal_line_id,
        )
        self.assertEqual(artifact.state.causal_line_id, "line-root")
        self.assertEqual(len(second.restore_registry.operations), 2)

    def test_parent_and_sibling_tokens_are_fenced_from_restored_line(self):
        artifact = capture(machine()).artifact
        first = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-A",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        second = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op-B",
            parent_causal_line_id="line-root", registry=first.restore_registry,
        )
        first_state = first.restored_state
        self.assertFalse(validate_line_token(
            first_state, LineToken("parent-token", 1, "line-root"),
        ), "R2-MUTATION: B_restore_accepts_parent_or_sibling_line_token")
        self.assertFalse(validate_line_token(
            first_state, LineToken("sibling-token", 1, second.restored_state.causal_line_id),
        ))
        self.assertTrue(validate_line_token(
            first_state, LineToken("child-token", 1, first_state.causal_line_id),
        ))


    def test_wait_cycle_round_trips_automatic_tw_and_external_wait_payloads(self):
        cycles = (
            WaitCycleRecord(
                WaitSource.AUTOMATIC_TW, 2, 1, 0,
                (WaitSampleRecord("auto-sample", "T2", Fraction(5), False),),
                WaitCycleState.WAITING, "TW-2", "auto-token", Fraction(5),
            ),
            WaitCycleRecord(
                WaitSource.EXTERNAL_WAIT, 0, 0, 2,
                (
                    WaitSampleRecord("ext-sample-1", "T2", Fraction(5), True),
                    WaitSampleRecord("ext-sample-2", "TW", Fraction(6), True),
                ),
                WaitCycleState.WAITING, "T2-next", "external-token", Fraction(5),
            ),
        )
        for cycle in cycles:
            tx = TransactionRecord(
                "tx-wait", 1, TransactionState.WAITING, Fraction(5),
                next_marker="resume", wait_source=cycle.source.value,
                wait_cycle=cycle,
            )
            state = machine(transactions=(tx,))
            captured = capture(state)
            self.assertEqual(captured.code, SnapshotCode.OK)
            restored = restore(
                machine(), captured.artifact, expected_profile="SMS-NTSC",
                expected_version="R1-0.3.22",
            )
            self.assertEqual(restored.code, SnapshotCode.OK)
            self.assertEqual(restored.restored_state.transactions[0].wait_cycle, cycle)

    def test_unknown_wait_source_round_trips_without_inventing_signal_level(self):
        cycle = WaitCycleRecord(
            WaitSource.UNKNOWN, 0, 0, 0,
            (WaitSampleRecord("unknown-sample", "T2", Fraction(5), None),),
            WaitCycleState.WAITING, "T2", "unknown-token", Fraction(5),
        )
        tx = TransactionRecord(
            "tx-unknown-wait", 1, TransactionState.WAITING, Fraction(5),
            next_marker="sample", wait_source="unknown", wait_cycle=cycle,
        )
        state = machine(transactions=(tx,))
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.restored_state.transactions[0].wait_cycle.samples[0].active, None)

    def test_wait_source_string_alone_is_not_a_complete_snapshot_payload(self):
        tx = TransactionRecord(
            "tx-string-only", 1, TransactionState.WAITING, Fraction(5),
            next_marker="sample", wait_source="fixture_wait",
        )
        state = machine(transactions=(tx,))
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_accepts_wait_source_without_typed_payload")
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_invalid_wait_tw_budget_progress_and_unknown_level_reject_atomically(self):
        invalid_cycles = (
            (WaitCycleRecord(
                WaitSource.AUTOMATIC_TW, 1, 2, 0, (),
                WaitCycleState.WAITING, "TW", "token", Fraction(5),
            ), "R2-MUTATION: B_snapshot_allows_consumed_tw_budget_to_exceed_required"),
            (WaitCycleRecord(
                WaitSource.FIXTURE_WAIT, 0, 0, 0, (),
                WaitCycleState.WAITING, "T2", "token", Fraction(4),
            ), None),
            (WaitCycleRecord(
                WaitSource.UNKNOWN, 0, 0, 0,
                (WaitSampleRecord("known-level", "T2", Fraction(5), False),),
                WaitCycleState.WAITING, "T2", "token", Fraction(5),
            ), "R2-MUTATION: B_snapshot_converts_unknown_wait_level_to_known"),
        )
        for cycle, failure_marker in invalid_cycles:
            tx = TransactionRecord(
                "tx-invalid-wait", 1, TransactionState.WAITING, Fraction(5),
                next_marker="sample", wait_source=cycle.source.value,
                wait_cycle=cycle,
            )
            state = machine(transactions=(tx,))
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, failure_marker or "R2-MUTATION: pending microstep owner must be a declared domain")
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)


    def test_iff_ei_delay_and_future_applied_interrupt_transitions_round_trip(self):
        irq = InterruptRecord(
            int_level=True, nmi_level=True, nmi_edge_pending=True,
            iff1=True, iff2=False, ei_delay=1,
            transitions=(
                InterruptTransition(
                    "int-rise-1", InterruptLine.INT, True, Fraction(5),
                    InterruptTransitionState.APPLIED,
                ),
                InterruptTransition(
                    "nmi-fall-2", InterruptLine.NMI, False, Fraction(7),
                    InterruptTransitionState.FUTURE,
                ),
            ),
            last_sample_boundary=Fraction(6),
        )
        state = machine(interrupts=irq)
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.restored_state.interrupts, irq)

    def test_interrupt_transition_identity_and_sample_boundary_are_validated(self):
        valid = InterruptTransition(
            "int-transition", InterruptLine.INT, True, Fraction(5),
            InterruptTransitionState.APPLIED,
        )
        invalid_irqs = (
            InterruptRecord(
                transitions=(valid, valid), last_sample_boundary=Fraction(6),
            ),
            InterruptRecord(
                transitions=(replace(valid, at_common=Fraction(7)),),
                last_sample_boundary=Fraction(6),
            ),
            InterruptRecord(
                transitions=(replace(valid, state=InterruptTransitionState.FUTURE),),
                last_sample_boundary=Fraction(6),
            ),
            InterruptRecord(
                transitions=(valid,), last_sample_boundary=None,
            ),
        )
        for irq in invalid_irqs:
            state = machine(interrupts=irq)
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_future_irq_transition_at_closed_sample_boundary")
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)

    def test_iff_flags_and_ei_delay_are_explicit_and_validated(self):
        for irq in (
            InterruptRecord(iff1=1),
            InterruptRecord(iff2="true"),
            InterruptRecord(ei_delay=-1),
            InterruptRecord(ei_delay=True),
        ):
            result = capture(machine(interrupts=irq))
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT)
            self.assertIsNone(result.artifact)

    def test_per_device_ack_effect_ledger_round_trips_independent_commits(self):
        irq = InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            vector_sampled="0x38",
            device_effect_presence=AckPresence.PRESENT,
            device_effect_commit=AckCommit.PENDING,
            commit_at_common=Fraction(12),
            device_effects=(
                DeviceAckEffect(
                    "VDP", "vdp-ack-effect", AckPresence.PRESENT,
                    AckCommit.PENDING, Fraction(12),
                ),
                DeviceAckEffect(
                    "PSG", "psg-ack-effect", AckPresence.PRESENT,
                    AckCommit.COMMITTED, Fraction(11),
                ),
            ),
        )
        state = machine(interrupts=irq)
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.restored_state.interrupts.device_effects, irq.device_effects)

    def test_unknown_per_device_ack_commit_boundary_is_unsupported(self):
        irq = InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            device_effect_presence=AckPresence.PRESENT,
            device_effect_commit=AckCommit.UNKNOWN,
            device_effects=(
                DeviceAckEffect(
                    "VDP", "vdp-ack-unknown", AckPresence.PRESENT,
                    AckCommit.UNKNOWN, None,
                ),
            ),
        )
        result = capture(machine(interrupts=irq))
        self.assertEqual(result.code, SnapshotCode.UNSUPPORTED)
        self.assertIsNone(result.artifact)

    def test_present_aggregate_ack_effect_requires_per_device_ledger(self):
        irq = InterruptRecord(
            accepted="INT", acknowledge_active=True, acknowledge_started=True,
            device_effect_presence=AckPresence.PRESENT,
            device_effect_commit=AckCommit.PENDING,
            commit_at_common=Fraction(12),
        )
        result = capture(machine(interrupts=irq))
        self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_aggregate_ack_without_per_device_ledger")
        self.assertIsNone(result.artifact)


    def test_deadline_causal_descriptor_and_pending_cancellation_round_trip(self):
        profile = "SMS-NTSC"
        revision = "SMS-NTSC-ABSTRACT-R2-1"
        relation = PhaseRelationRecord(
            relation_id="sms-deadline-order",
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_watermark_group", "deadline_cancel_claim"),
            source_domains=("vdp",),
            phases=(1, 2),
            precedes=((1, 2),),
        )
        deadline_binding = PhaseEvidenceBindingRecord(
            evidence_id="deadline-evidence", relation_id=relation.relation_id,
            profile=profile, profile_revision=revision,
            scopes=("deadline_watermark_group",),
            source="synthetic profile fixture", source_domain="vdp",
        )
        cancellation_binding = PhaseEvidenceBindingRecord(
            evidence_id="cancel-evidence", relation_id=relation.relation_id,
            profile=profile, profile_revision=revision,
            scopes=("deadline_cancel_claim",),
            source="synthetic profile fixture", source_domain="vdp",
        )
        deadline = DeadlineRecord(
            "deadline", 3, Fraction(5), DeadlineState.SCHEDULED,
            owner="vdp", effect_identity="vdp-status-effect",
            commutative=False, phase_order=2,
            phase_evidence="deadline-evidence", microstep=1,
            phase_relation_id=relation.relation_id,
            phase_profile=profile, phase_profile_revision=revision,
        )
        cancellation = CancellationRecord(
            "vdp", "deadline", 3, Fraction(4),
            microstep_level=0, phase_order=1,
            phase_evidence="cancel-evidence",
            phase_relation_id=relation.relation_id,
            phase_profile=profile, phase_profile_revision=revision,
        )
        state = machine(
            watermark=Fraction(3), deadlines=(deadline,),
            pending_cancellations=(cancellation,),
            phase_relations=(relation,),
            phase_evidence_bindings=(deadline_binding, cancellation_binding),
        )
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state.deadlines, (deadline,))
        self.assertEqual(restored.restored_state.pending_cancellations, (cancellation,))

    def test_same_deadline_identity_preserves_terminal_and_new_generations(self):
        records = (
            DeadlineRecord(
                "deadline", 1, Fraction(5), DeadlineState.SUPERSEDED,
                owner="vdp", effect_identity="effect-old",
            ),
            DeadlineRecord(
                "deadline", 2, Fraction(8), DeadlineState.SCHEDULED,
                owner="vdp", effect_identity="effect-new",
            ),
        )
        state = machine(watermark=Fraction(3), deadlines=records)
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.restored_state.deadlines, records)

        invalid = machine(watermark=Fraction(3), deadlines=(
            replace(records[0], state=DeadlineState.SCHEDULED),
            records[1],
        ))
        self.assertEqual(capture(invalid).code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_allows_live_older_deadline_generation")

    def test_unresolved_suppressing_cancellation_prevents_watermark_closure(self):
        deadline = DeadlineRecord(
            "deadline", 1, Fraction(7), DeadlineState.SCHEDULED,
            owner="vdp", effect_identity="effect-1",
        )
        for cancellation_time in (Fraction(4), Fraction(5)):
            state = machine(
                watermark=Fraction(5), deadlines=(deadline,),
                pending_cancellations=(CancellationRecord(
                    "vdp", "deadline", 1, cancellation_time,
                ),),
            )
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_closes_watermark_through_pending_cancellation")
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)

    def test_capture_validates_structure_before_unsupported_replay_cut(self):
        invalid = machine(input_cursor=-1, replay_log=None)
        result = capture(invalid)
        self.assertEqual(
            result.code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: structural snapshot invalidity must precede Unsupported",
        )
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, invalid)

        valid_unsupported = machine(replay_log=None)
        unsupported = capture(valid_unsupported)
        self.assertEqual(unsupported.code, SnapshotCode.UNSUPPORTED)
        self.assertIsNone(unsupported.artifact)
        self.assertEqual(unsupported.active_state, valid_unsupported)

    def test_snapshot_rejects_scheduled_deadline_at_closed_watermark(self):
        deadline = DeadlineRecord(
            "deadline", 1, Fraction(8), DeadlineState.SCHEDULED,
            owner="cpu", effect_identity="effect-1",
        )
        state = machine(watermark=Fraction(8), deadlines=(deadline,))
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: scheduled deadline at/before W must be rejected")
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_pending_cancellation_cannot_be_at_or_behind_closed_watermark(self):
        deadline = DeadlineRecord(
            "deadline", 1, Fraction(9), DeadlineState.SCHEDULED,
            owner="cpu", effect_identity="effect-1",
        )
        cancellation = CancellationRecord(
            "cpu", "deadline", 1, Fraction(8),
        )
        state = machine(
            watermark=Fraction(8), deadlines=(deadline,),
            pending_cancellations=(cancellation,),
        )
        result = capture(state)
        self.assertEqual(
            result.code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: pending cancellation must be later than closed watermark",
        )
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_pending_cancellations_are_unique_and_reference_scheduled_deadlines(self):
        deadline = DeadlineRecord(
            "deadline", 1, Fraction(5), DeadlineState.SCHEDULED,
            owner="cpu", effect_identity="effect-1",
        )
        cancellation = CancellationRecord(
            "cpu", "deadline", 1, Fraction(4),
        )
        invalid_states = (
            machine(watermark=Fraction(3), deadlines=(deadline,), pending_cancellations=(cancellation, cancellation)),
            machine(watermark=Fraction(3), deadlines=(replace(deadline, state=DeadlineState.COMPLETED),),
                    pending_cancellations=(cancellation,)),
            machine(watermark=Fraction(3), deadlines=(), pending_cancellations=(cancellation,)),
        )
        for state in invalid_states:
            with self.subTest(state=state):
                result = capture(state)
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: pending cancellation identity and status must be consistent")
                self.assertIsNone(result.artifact)
                self.assertEqual(result.active_state, state)

    def test_waiting_transaction_and_wait_cycle_must_agree(self):
        waiting_cycle = WaitCycleRecord(
            WaitSource.FIXTURE_WAIT, 0, 0, 0, (),
            WaitCycleState.WAITING, "T2", "wait-token", Fraction(5),
        )
        running_cycle = replace(waiting_cycle, state=WaitCycleState.RUNNING)
        invalid_transactions = (
            TransactionRecord(
                "tx-wait", 1, TransactionState.WAITING, Fraction(5),
                next_marker="resume", wait_source="fixture_wait",
                wait_cycle=running_cycle,
            ),
            TransactionRecord(
                "tx-active", 1, TransactionState.IN_PROGRESS, Fraction(5),
                next_marker="resume", wait_source="fixture_wait",
                wait_cycle=waiting_cycle,
            ),
        )
        for transaction in invalid_transactions:
            state = machine(transactions=(transaction,))
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: transaction and WAIT-cycle states must agree")
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)

    def test_snapshot_preserves_negative_phase_order_and_provenance(self):
        profile = "SMS-NTSC"
        revision = "SMS-NTSC-ABSTRACT-R2-1"
        relation = PhaseRelationRecord(
            relation_id="sms-deadline-order",
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_watermark_group", "deadline_cancel_claim"),
            source_domains=("cpu",),
            phases=(-3, -2),
            precedes=((-3, -2),),
        )
        deadline_binding = PhaseEvidenceBindingRecord(
            evidence_id="deadline-evidence",
            relation_id=relation.relation_id,
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_watermark_group",),
            source="synthetic profile fixture",
            source_domain="cpu",
        )
        cancellation_binding = PhaseEvidenceBindingRecord(
            evidence_id="cancel-evidence",
            relation_id=relation.relation_id,
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_cancel_claim",),
            source="synthetic profile fixture",
            source_domain="cpu",
        )
        deadline = DeadlineRecord(
            "deadline", 1, Fraction(9), DeadlineState.SCHEDULED,
            owner="cpu", effect_identity="effect-1",
            phase_order=-2, phase_evidence="deadline-evidence",
            phase_relation_id=relation.relation_id,
            phase_profile=profile, phase_profile_revision=revision,
        )
        cancellation = CancellationRecord(
            "cpu", "deadline", 1, Fraction(17, 2),
            phase_order=-3, phase_evidence="cancel-evidence",
            phase_relation_id=relation.relation_id,
            phase_profile=profile, phase_profile_revision=revision,
        )
        state = machine(
            deadlines=(deadline,),
            pending_cancellations=(cancellation,),
            phase_relations=(relation,),
            phase_evidence_bindings=(deadline_binding, cancellation_binding),
        )
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        restored = restore_operation(
            machine(), captured.artifact, expected_profile=profile,
            expected_version="R1-0.3.22",
            restore_operation_id="restore-negative-phase-order",
            parent_causal_line_id=captured.artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        restored_deadline = restored.restored_state.deadlines[0]
        restored_cancellation = restored.restored_state.pending_cancellations[0]
        self.assertEqual(restored_deadline.phase_order, -2)
        self.assertEqual(restored_deadline.phase_relation_id, relation.relation_id)
        self.assertEqual(restored_deadline.phase_profile_revision, revision)
        self.assertEqual(restored_cancellation.phase_order, -3)
        self.assertEqual(restored_cancellation.phase_relation_id, relation.relation_id)
        self.assertEqual(restored_cancellation.phase_profile_revision, revision)

        stale_revision = replace(
            state,
            deadlines=(replace(deadline, phase_profile_revision="stale-profile-revision"),),
        )
        self.assertEqual(
            capture(stale_revision).code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: snapshot must validate deadline phase profile revision",
        )
        missing_binding = replace(
            state,
            phase_evidence_bindings=(cancellation_binding,),
        )
        self.assertEqual(
            capture(missing_binding).code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: snapshot must validate registered deadline phase evidence",
        )


    def test_restore_descriptor_precedes_snapshot_compatibility(self):
        active = machine()
        incompatible = SnapshotArtifact(
            "GG", "different-version", machine(),
        )
        invalid_operation = restore_operation(
            active, incompatible, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        self.assertEqual(invalid_operation.code, SnapshotCode.INVALID_INPUT)
        self.assertEqual(invalid_operation.active_state, active)
        self.assertEqual(invalid_operation.restore_registry, RestoreRegistry())

        invalid_parent = restore_operation(
            active, incompatible, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="restore-op",
            parent_causal_line_id="wrong-parent", registry=RestoreRegistry(),
        )
        self.assertEqual(invalid_parent.code, SnapshotCode.INVALID_INPUT)
        self.assertEqual(invalid_parent.active_state, active)
        self.assertEqual(invalid_parent.restore_registry, RestoreRegistry())

    def test_deadline_phase_microstep_and_owner_effect_metadata_are_validated(self):
        profile = "SMS-NTSC"
        revision = "SMS-NTSC-ABSTRACT-R2-1"
        relation = PhaseRelationRecord(
            relation_id="sms-single-phase",
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_watermark_group",),
            source_domains=("vdp",),
            phases=(1,),
            precedes=(),
        )
        binding = PhaseEvidenceBindingRecord(
            evidence_id="profile-evidence", relation_id=relation.relation_id,
            profile=profile, profile_revision=revision,
            scopes=("deadline_watermark_group",),
            source="synthetic profile fixture", source_domain="vdp",
        )
        deadline = DeadlineRecord(
            "deadline", 1, Fraction(5), DeadlineState.SCHEDULED,
            owner="vdp", effect_identity="effect-1",
            phase_order=1, phase_evidence="profile-evidence", microstep=1,
            phase_relation_id=relation.relation_id,
            phase_profile=profile, phase_profile_revision=revision,
        )
        invalid_records = (
            replace(deadline, owner=""),
            replace(deadline, effect_identity=""),
            replace(deadline, microstep=-1),
            replace(deadline, phase_order=None),
            replace(deadline, phase_evidence=None),
        )
        for invalid in invalid_records:
            result = capture(machine(
                watermark=Fraction(0), deadlines=(invalid,),
                phase_relations=(relation,), phase_evidence_bindings=(binding,),
            ))
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, "R2-MUTATION: B_snapshot_drops_deadline_phase_evidence_consistency")
            self.assertIsNone(result.artifact)

        stale_revision = replace(
            deadline, phase_profile_revision="SMS-NTSC-ABSTRACT-R2-STALE",
        )
        stale_result = capture(machine(
            watermark=Fraction(0), deadlines=(stale_revision,),
            phase_relations=(relation,), phase_evidence_bindings=(binding,),
        ))
        self.assertEqual(
            stale_result.code, SnapshotCode.INVALID_INPUT,
            "R2-MUTATION: snapshot must validate deadline phase profile revision",
        )
        self.assertIsNone(stale_result.artifact)



    def test_phase_registry_requires_nonempty_scopes_and_source_domains(self):
        profile = "SMS-NTSC"
        revision = "SMS-NTSC-ABSTRACT-R2-1"
        relation = PhaseRelationRecord(
            relation_id="sms-phase-registry",
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_watermark_group",),
            source_domains=("cpu",),
            phases=(1, 2),
            precedes=((1, 2),),
        )
        binding = PhaseEvidenceBindingRecord(
            evidence_id="phase-evidence",
            relation_id=relation.relation_id,
            profile=profile,
            profile_revision=revision,
            scopes=("deadline_watermark_group",),
            source="synthetic registry validation fixture",
            source_domain="cpu",
        )
        cases = (
            (
                replace(relation, scopes=()),
                None,
                "R2-MUTATION: phase relation scopes must be non-empty",
            ),
            (
                replace(relation, source_domains=()),
                None,
                "R2-MUTATION: phase relation source domains must be non-empty",
            ),
            (
                relation,
                replace(binding, scopes=()),
                "R2-MUTATION: phase evidence binding scopes must be non-empty",
            ),
            (
                relation,
                replace(binding, source_domain="vdp"),
                "R2-MUTATION: phase evidence source domain must belong to relation",
            ),
        )
        for invalid_relation, invalid_binding, message in cases:
            with self.subTest(message=message):
                state = machine(
                    phase_relations=(invalid_relation,),
                    phase_evidence_bindings=(
                        () if invalid_binding is None else (invalid_binding,)
                    ),
                )
                result = capture(state)
                self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, message)
                self.assertIsNone(result.artifact)
                self.assertEqual(result.active_state, state)

    def test_required_component_payloads_round_trip_as_opaque_versioned_records(self):
        state = machine()
        captured = capture(state)
        self.assertEqual(captured.code, SnapshotCode.OK)
        self.assertEqual(
            tuple(item.component_identity for item in captured.artifact.state.component_payloads),
            state.required_components,
        )
        restored = restore(
            machine(), captured.artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(restored.code, SnapshotCode.OK)
        self.assertEqual(restored.restored_state.component_payloads, state.component_payloads)

    def test_missing_required_component_payload_is_unsupported_without_artifact(self):
        state = machine(component_payloads=())
        result = capture(state)
        self.assertEqual(result.code, SnapshotCode.UNSUPPORTED, "R2-MUTATION: B_snapshot_accepts_missing_required_component_payload")
        self.assertIsNone(result.artifact)
        self.assertEqual(result.active_state, state)

    def test_component_payload_digest_version_and_profile_revision_are_validated(self):
        state = machine()
        first = state.component_payloads[0]
        invalid_payload_sets = (
            ((replace(first, payload_bytes=b"tampered"),) + state.component_payloads[1:], "R2-MUTATION: B_snapshot_ignores_component_payload_digest_mismatch"),
            ((replace(first, payload_version="2"),) + state.component_payloads[1:], None),
            ((replace(first, profile_revision="other-profile-revision"),) + state.component_payloads[1:], "R2-MUTATION: B_snapshot_ignores_component_profile_revision_mismatch"),
        )
        for payloads, failure_marker in invalid_payload_sets:
            invalid_state = machine(component_payloads=payloads)
            result = capture(invalid_state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, failure_marker)
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, invalid_state)

    def test_restore_rejects_different_component_profile_revision_atomically(self):
        artifact = capture(machine()).artifact
        revision = "SMS-NTSC-ABSTRACT-R2-2"
        payloads = tuple(
            build_component_payload(
                component_identity=name, component_kind=name,
                profile="SMS-NTSC", profile_revision=revision,
                payload_version="1",
                payload_bytes=f"active-revision:{name}:v1".encode("utf-8"),
            )
            for name in (
                "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
            )
        )
        active = machine(profile_revision=revision, component_payloads=payloads)
        result = restore(
            active, artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
        )
        self.assertEqual(result.code, SnapshotCode.INCOMPATIBLE)
        self.assertEqual(result.active_state, active)
        self.assertIsNone(result.restored_state)


    def test_pending_microsteps_round_trip_and_are_renewed_on_restore_forks(self):
        pending = PendingMicrostepRecord(
            "microstep-1", "cpu", "bus-tx-1", 2,
            Fraction(10), 3, "line-root",
        )
        state = machine(pending_microsteps=(pending,))
        artifact = capture(state).artifact
        first = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="microstep-fork-a",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        second = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="microstep-fork-b",
            parent_causal_line_id="line-root", registry=RestoreRegistry(),
        )
        self.assertNotEqual(first.restored_state.causal_line_id, second.restored_state.causal_line_id)
        self.assertEqual(len(first.restored_state.pending_microsteps), 1, "R2-MUTATION: B_snapshot_restore_drops_pending_microsteps")
        self.assertEqual(len(second.restored_state.pending_microsteps), 1)
        self.assertEqual(
            first.restored_state.pending_microsteps[0].causal_line_id,
            first.restored_state.causal_line_id,
        )
        self.assertEqual(
            second.restored_state.pending_microsteps[0].causal_line_id,
            second.restored_state.causal_line_id,
        )
        self.assertEqual(state.pending_microsteps, (pending,))
        self.assertEqual(pending.causal_line_id, "line-root")

    def test_pending_microstep_rejects_stale_invalid_and_cross_line_records(self):
        valid = PendingMicrostepRecord(
            "microstep-1", "cpu", "bus-tx-1", 2,
            Fraction(10), 3, "line-root",
        )
        invalid_cases = (
            (machine(pending_microsteps=(valid, valid)), None),
            (machine(watermark=Fraction(10), pending_microsteps=(valid,)), "R2-MUTATION: B_snapshot_allows_pending_microstep_at_closed_watermark"),
            (machine(pending_microsteps=(replace(valid, microstep=-1),)), None),
            (machine(pending_microsteps=(replace(valid, generation=-1),)), None),
            (machine(pending_microsteps=(replace(valid, causal_line_id="line-sibling"),)), "R2-MUTATION: B_snapshot_accepts_pending_microstep_from_parent_line"),
            (machine(pending_microsteps=(replace(valid, owner=""),)), None),
        )
        for state, failure_marker in invalid_cases:
            result = capture(state)
            self.assertEqual(result.code, SnapshotCode.INVALID_INPUT, failure_marker)
            self.assertIsNone(result.artifact)
            self.assertEqual(result.active_state, state)

    def test_pending_microstep_payload_is_preserved_across_idempotent_restore_retry(self):
        pending = PendingMicrostepRecord(
            "microstep-2", "cpu", "tx-2", 1,
            Fraction(10), 1, "line-root",
        )
        state = machine(pending_microsteps=(pending,))
        artifact = capture(state).artifact
        registry = RestoreRegistry()
        first = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="microstep-restore",
            parent_causal_line_id="line-root", registry=registry,
        )
        retry = restore_operation(
            machine(), artifact, expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22", restore_operation_id="microstep-restore",
            parent_causal_line_id="line-root", registry=first.restore_registry,
        )
        self.assertEqual(retry.restored_state, first.restored_state, "R2-MUTATION: B_snapshot_restore_drops_pending_microsteps")
        self.assertEqual(retry.restored_state.pending_microsteps, first.restored_state.pending_microsteps)


if __name__ == "__main__":
    unittest.main(verbosity=2)
