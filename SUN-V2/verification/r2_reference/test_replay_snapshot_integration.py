"""End-to-end R2-T11/T12 replay admission, snapshot, restore and resume."""
import unittest
from dataclasses import replace
from fractions import Fraction

from replay_reference import (
    ExternalInput, InputContract, Participant, ReplayCode, ReplayIdentity,
    ReplayState, replay,
)
from snapshot_reference import (
    DomainState, InterruptRecord, MachineState, ReplayInputEffect,
    ReplayLogEntry, SnapshotCode, build_component_payload, build_replay_log,
    capture, restore, RestoreRegistry,
)
from replay_resume_reference import restore_replay_state_from_snapshot


def replay_initial():
    return ReplayState(
        "SMS-NTSC",
        (
            Participant("cpu", Fraction(1), Fraction(10)),
            Participant("vdp", Fraction(2), Fraction(10)),
        ),
        (InputContract("port-write", ("cpu", "vdp")),),
        Fraction(2),
        replay_identity=ReplayIdentity(
            replay_id="r2-t12-replay",
            rom_sha256="1" * 64,
            initial_state_sha256="2" * 64,
            contract_version="R1-v0.3.22",
            model_version="R1-0.3.22",
            profile_revision="SMS-NTSC-ABSTRACT-R2-1",
        ),
    )


def event(identity, at, order):
    return ExternalInput(
        identity, "port-write", "cpu", Fraction(at), f"payload-{identity}",
        ("cpu", "vdp"), order, False,
    )


def accepted_inputs():
    return event("a", 5, 1), event("b", 6, 2)


def replay_to(target):
    result = replay(replay_initial(), accepted_inputs(), target=Fraction(target))
    if result.code is not ReplayCode.OK:
        raise AssertionError(result.detail)
    return result.state


def restored_fixture(admission_state, restore_operation_id):
    """Capture and restore one admission state, returning its lineage proof."""
    source_machine = machine_from_admission(admission_state)
    captured = capture(source_machine)
    if captured.code is not SnapshotCode.OK:
        raise AssertionError(captured.detail)
    active_machine = machine_from_admission(replay_initial())
    restored = restore(
        active_machine,
        captured.artifact,
        expected_profile="SMS-NTSC",
        expected_version="R1-0.3.22",
        restore_operation_id=restore_operation_id,
        parent_causal_line_id=captured.artifact.state.causal_line_id,
        registry=RestoreRegistry(),
    )
    if restored.code is not SnapshotCode.OK:
        raise AssertionError(restored.detail)
    record = restored.restore_registry.operations[0]
    return captured.artifact, restored.restored_state, record, restored.restore_registry


def machine_from_admission(replay_state):
    """Project the shared T11/T12 replay state into the snapshot model."""
    if replay_state.recalculate_required or replay_state.pending_obligations:
        raise AssertionError("fixture must be at a resumable causal cut")
    if any(
        participant.progress_common is None or not participant.conversion_valid
        for participant in replay_state.participants
    ):
        raise AssertionError("fixture requires complete exact participant progress")

    identity = replay_state.replay_identity
    if identity is None:
        raise AssertionError("fixture requires an immutable replay identity")

    entries = tuple(
        ReplayLogEntry(
            sequence=item.sequence,
            identity=item.event.identity,
            input_class=item.event.input_class,
            owner=item.event.owner,
            at_common=item.event.at_common,
            payload=item.event.payload,
            participants=item.event.participants,
            logical_order=item.event.logical_order,
            commutative=item.event.commutative,
        )
        for item in replay_state.accepted
    )
    log = build_replay_log(
        replay_id=identity.replay_id,
        rom_sha256=identity.rom_sha256,
        profile=replay_state.profile,
        initial_state_sha256=identity.initial_state_sha256,
        contract_version=identity.contract_version,
        model_version=identity.model_version,
        entries=entries,
    )
    consumed = tuple(replay_state.applied_ids)
    effects = tuple(
        ReplayInputEffect(
            input_identity=identity,
            effect_identity=f"replay-input:{replay_state.profile}:{identity}",
            disposition="committed",
            transaction_identity=None,
        )
        for identity in consumed
    )
    required = (
        "cpu-microsequence", "bus-transactions", "vdp", "psg", "irq-nmi",
    )
    payloads = tuple(
        build_component_payload(
            component_identity=name,
            component_kind=name,
            profile=replay_state.profile,
            profile_revision="SMS-NTSC-ABSTRACT-R2-1",
            payload_version="1",
            payload_bytes=f"abstract-fixture:{name}:v1".encode("utf-8"),
        )
        for name in required
    )
    return MachineState(
        profile=replay_state.profile,
        model_version=identity.model_version,
        domains=tuple(
            DomainState(item.name, item.progress_common, Fraction(0))
            for item in replay_state.participants
        ),
        watermark=replay_state.watermark,
        deadlines=(),
        transactions=(),
        interrupts=InterruptRecord(),
        input_cursor=len(consumed),
        replay_id=identity.replay_id,
        causal_line_id=replay_state.causal_line_id,
        consumed_input_ids=consumed,
        consumed_input_effects=effects,
        replay_log=log,
        rom_sha256=identity.rom_sha256,
        initial_state_sha256=identity.initial_state_sha256,
        contract_version=identity.contract_version,
        profile_revision=identity.profile_revision,
        required_components=required,
        component_payloads=payloads,
        input_contracts=replay_state.contracts,
    )


class R2T11T12ReplaySnapshotCompositionTests(unittest.TestCase):
    def test_accepted_replay_prefix_survives_capture_restore_and_same_replay_resume(self):
        # Continuous oracle execution is the reference result.
        continuous = replay(replay_initial(), accepted_inputs(), target=Fraction(7))
        self.assertEqual(continuous.code, ReplayCode.OK, continuous.detail)

        # The interrupted oracle reaches the causal cut after only input "a".
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        prefix_machine = machine_from_admission(prefix.state)
        self.assertEqual(prefix_machine.input_cursor, 1)
        self.assertEqual(prefix_machine.consumed_input_ids, ("a",))

        captured = capture(prefix_machine)
        self.assertEqual(captured.code, SnapshotCode.OK, captured.detail)
        artifact = captured.artifact
        self.assertIsNotNone(artifact)
        self.assertEqual(artifact.replay_log, prefix_machine.replay_log)

        restored = restore(
            machine_from_admission(replay_initial()),
            artifact,
            expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
            restore_operation_id="r2-t11-t12-resume",
            parent_causal_line_id=artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(restored.code, SnapshotCode.OK, restored.detail)
        restored_machine = restored.restored_state
        self.assertIsNotNone(restored_machine)
        self.assertNotEqual(restored_machine.causal_line_id, prefix_machine.causal_line_id)
        self.assertEqual(restored_machine.replay_log, prefix_machine.replay_log)
        self.assertEqual(restored_machine.input_cursor, 1)
        self.assertEqual(restored_machine.consumed_input_ids, ("a",))

        # Rebind the actual R2 ReplayState cursor/effect prefix from the restored
        # snapshot, then invoke the same replay() implementation for the suffix.
        restore_operation = restored.restore_registry.operations[0]
        resumed_admission = restore_replay_state_from_snapshot(
            prefix.state,
            restored_machine,
            source_snapshot=artifact,
            restore_operation=restore_operation,
            restore_registry=restored.restore_registry,
        )
        self.assertEqual(
            resumed_admission.applied_ids,
            prefix.state.applied_ids,
            "R2-MUTATION: restored replay cursor must bind the consumed log prefix",
        )
        self.assertEqual(
            resumed_admission.virtual_effects,
            prefix.state.virtual_effects,
            "R2-MUTATION: restored effect ledger must bind the consumed log prefix",
        )
        resumed = replay(resumed_admission, (), target=Fraction(7))
        self.assertEqual(resumed.code, ReplayCode.OK, resumed.detail)
        self.assertNotEqual(resumed.state.causal_line_id, continuous.state.causal_line_id)
        self.assertEqual(
            replace(resumed.state, causal_line_id=continuous.state.causal_line_id),
            continuous.state,
            "virtual replay result must match while causal lineage remains distinct",
        )

        # Repeating the same completed target is an idempotent replay no-op.
        retried = replay(resumed.state, (), target=Fraction(7))
        self.assertEqual(retried.code, ReplayCode.OK, retried.detail)
        self.assertEqual(retried.state, resumed.state)

    def test_restore_bridge_rejects_forged_cursor_prefix_without_mutation(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        artifact, restored_machine, restore_operation, restore_registry = restored_fixture(
            prefix.state, "r2-forged-cursor-restore",
        )
        forged = replace(restored_machine, consumed_input_ids=())
        with self.assertRaises(ValueError):
            restore_replay_state_from_snapshot(
                prefix.state, forged,
                source_snapshot=artifact,
                restore_operation=restore_operation,
                restore_registry=restore_registry,
            )
        self.assertEqual(forged.consumed_input_ids, ())

    def test_restore_bridge_rejects_replay_log_payload_drift(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        artifact, restored_machine, restore_operation, restore_registry = restored_fixture(
            prefix.state, "r2-log-drift-restore",
        )
        forged_entry = replace(restored_machine.replay_log.entries[1], payload="tampered")
        forged_log = replace(
            restored_machine.replay_log,
            entries=(restored_machine.replay_log.entries[0], forged_entry),
        )
        forged = replace(restored_machine, replay_log=forged_log)
        with self.assertRaises(ValueError):
            restore_replay_state_from_snapshot(
                prefix.state, forged,
                source_snapshot=artifact,
                restore_operation=restore_operation,
                restore_registry=restore_registry,
            )
        self.assertEqual(restored_machine.replay_log.entries[1].payload, "payload-b")


    def test_restore_rejects_active_machine_with_different_replay_id(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        prefix_machine = machine_from_admission(prefix.state)
        captured = capture(prefix_machine)
        self.assertEqual(captured.code, SnapshotCode.OK, captured.detail)

        foreign_identity = replace(
            replay_initial().replay_identity,
            replay_id="r2-foreign-replay",
        )
        foreign_active = machine_from_admission(
            replace(replay_initial(), replay_identity=foreign_identity),
        )
        result = restore(
            foreign_active,
            captured.artifact,
            expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
            restore_operation_id="r2-cross-replay-restore",
            parent_causal_line_id=captured.artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(
            result.code,
            SnapshotCode.INCOMPATIBLE,
            "R2-MUTATION: restore must reject a snapshot from another replay ID",
        )
        self.assertIsNone(result.restored_state)
        self.assertEqual(result.active_state, foreign_active)

    def test_restore_bridge_rejects_foreign_admission_identity(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        prefix_machine = machine_from_admission(prefix.state)
        captured = capture(prefix_machine)
        self.assertEqual(captured.code, SnapshotCode.OK, captured.detail)

        restored = restore(
            machine_from_admission(replay_initial()),
            captured.artifact,
            expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
            restore_operation_id="r2-identity-bridge-restore",
            parent_causal_line_id=captured.artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(restored.code, SnapshotCode.OK, restored.detail)
        self.assertIsNotNone(restored.restored_state)

        identity = prefix.state.replay_identity
        foreign_values = (
            ("replay_id", "r2-foreign-replay"),
            ("rom_sha256", "3" * 64),
            ("initial_state_sha256", "4" * 64),
            ("contract_version", "R1-v0.3.999"),
            ("model_version", "R2-foreign-model"),
            ("profile_revision", "SMS-NTSC-FOREIGN-REVISION"),
        )
        for field, value in foreign_values:
            with self.subTest(field=field):
                foreign_identity = replace(identity, **{field: value})
                foreign_admission = replace(
                    prefix.state, replay_identity=foreign_identity,
                )
                try:
                    restore_replay_state_from_snapshot(
                        foreign_admission,
                        restored.restored_state,
                        source_snapshot=captured.artifact,
                        restore_operation=restored.restore_registry.operations[0],
                        restore_registry=restored.restore_registry,
                    )
                except ValueError as exc:
                    self.assertIn("replay identity differs", str(exc))
                except Exception as exc:
                    self.fail(
                        f"R2-MUTATION: bridge must reject {field} mismatch; "
                        f"unexpected {type(exc).__name__}",
                    )
                else:
                    self.fail(f"R2-MUTATION: bridge must reject {field} mismatch")


    def test_restore_bridge_rejects_missing_identity(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        captured = capture(machine_from_admission(prefix.state))
        self.assertEqual(captured.code, SnapshotCode.OK, captured.detail)
        restored = restore(
            machine_from_admission(replay_initial()),
            captured.artifact,
            expected_profile="SMS-NTSC",
            expected_version="R1-0.3.22",
            restore_operation_id="r2-missing-identity-restore",
            parent_causal_line_id=captured.artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(restored.code, SnapshotCode.OK, restored.detail)
        self.assertIsNotNone(restored.restored_state)

        admission_without_identity = replace(
            prefix.state, replay_identity=None,
        )
        try:
            restore_replay_state_from_snapshot(
                admission_without_identity,
                restored.restored_state,
                source_snapshot=captured.artifact,
                restore_operation=restored.restore_registry.operations[0],
                restore_registry=restored.restore_registry,
            )
        except ValueError as exc:
            self.assertIn("no immutable replay identity", str(exc))
        except Exception as exc:
            self.fail(
                "R2-MUTATION: bridge must reject missing replay identity; "
                f"unexpected {type(exc).__name__}",
            )
        else:
            self.fail("R2-MUTATION: bridge must reject missing replay identity")

    def test_restore_bridge_requires_registry_membership(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        artifact, restored_machine, restore_operation, registry = restored_fixture(
            prefix.state, "r2-registry-membership-restore",
        )

        try:
            restore_replay_state_from_snapshot(
                prefix.state, restored_machine,
                source_snapshot=artifact,
                restore_operation=restore_operation,
                restore_registry=RestoreRegistry(),
            )
        except ValueError as exc:
            self.assertIn("not a member", str(exc))
        else:
            self.fail(
                "R2-MUTATION: bridge must require restore registry membership",
            )

        duplicate_registry = RestoreRegistry(
            registry.operations + registry.operations,
        )
        with self.assertRaisesRegex(ValueError, "invalid restore registry"):
            restore_replay_state_from_snapshot(
                prefix.state, restored_machine,
                source_snapshot=artifact,
                restore_operation=restore_operation,
                restore_registry=duplicate_registry,
            )

    def test_restore_bridge_forks_admission_state_onto_distinct_causal_lines(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        source_machine = machine_from_admission(prefix.state)
        captured = capture(source_machine)
        self.assertEqual(captured.code, SnapshotCode.OK, captured.detail)
        artifact = captured.artifact
        active_machine = machine_from_admission(replay_initial())

        first = restore(
            active_machine, artifact,
            expected_profile="SMS-NTSC", expected_version="R1-0.3.22",
            restore_operation_id="r2-causal-fork-a",
            parent_causal_line_id=artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(first.code, SnapshotCode.OK, first.detail)
        second = restore(
            active_machine, artifact,
            expected_profile="SMS-NTSC", expected_version="R1-0.3.22",
            restore_operation_id="r2-causal-fork-b",
            parent_causal_line_id=artifact.state.causal_line_id,
            registry=first.restore_registry,
        )
        self.assertEqual(second.code, SnapshotCode.OK, second.detail)
        self.assertNotEqual(
            first.restored_state.causal_line_id,
            second.restored_state.causal_line_id,
        )

        first_record = next(
            item for item in second.restore_registry.operations
            if item.restore_operation_id == "r2-causal-fork-a"
        )
        second_record = next(
            item for item in second.restore_registry.operations
            if item.restore_operation_id == "r2-causal-fork-b"
        )
        resumed_a = restore_replay_state_from_snapshot(
            prefix.state, first.restored_state,
            source_snapshot=artifact, restore_operation=first_record,
            restore_registry=second.restore_registry,
        )
        resumed_b = restore_replay_state_from_snapshot(
            prefix.state, second.restored_state,
            source_snapshot=artifact, restore_operation=second_record,
            restore_registry=second.restore_registry,
        )
        self.assertEqual(resumed_a.causal_line_id, first.restored_state.causal_line_id)
        self.assertEqual(resumed_b.causal_line_id, second.restored_state.causal_line_id)
        self.assertNotEqual(resumed_a.causal_line_id, resumed_b.causal_line_id)

        try:
            restore_replay_state_from_snapshot(
                resumed_a, second.restored_state,
                source_snapshot=artifact, restore_operation=second_record,
                restore_registry=second.restore_registry,
            )
        except ValueError as exc:
            self.assertIn("causal line", str(exc))
        else:
            self.fail(
                "R2-MUTATION: bridge must reject admission state rebound to a sibling causal line",
            )

    def test_restore_bridge_rejects_machine_from_other_causal_line(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        artifact, restored_machine, restore_operation, restore_registry = restored_fixture(
            prefix.state, "r2-forged-line-restore",
        )
        forged_machine = replace(restored_machine, causal_line_id="line-forged-child")
        try:
            restore_replay_state_from_snapshot(
                prefix.state, forged_machine,
                source_snapshot=artifact,
                restore_operation=restore_operation,
                restore_registry=restore_registry,
            )
        except ValueError as exc:
            self.assertIn("registry-backed snapshot fork", str(exc))
        else:
            self.fail(
                "R2-MUTATION: bridge must reject machine state from another causal line",
            )

    def test_replay_rejects_malformed_identity(self):
        invalid_identity = replace(
            replay_initial().replay_identity,
            rom_sha256="not-a-sha256",
        )
        invalid_state = replace(
            replay_initial(), replay_identity=invalid_identity,
        )
        result = replay(
            invalid_state, accepted_inputs(), target=Fraction(5),
        )
        self.assertEqual(
            result.code,
            ReplayCode.INVALID_INPUT,
            "R2-MUTATION: malformed replay identity must be invalid",
        )
        self.assertIn("invalid replay identity", result.detail)


if __name__ == "__main__":
    unittest.main()
