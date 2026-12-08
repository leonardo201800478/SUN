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
        causal_line_id="line-root",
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
        resumed_admission = restore_replay_state_from_snapshot(
            prefix.state, restored_machine,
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
        self.assertEqual(resumed.state, continuous.state)

        # Repeating the same completed target is an idempotent replay no-op.
        retried = replay(resumed.state, (), target=Fraction(7))
        self.assertEqual(retried.code, ReplayCode.OK, retried.detail)
        self.assertEqual(retried.state, resumed.state)

    def test_restore_bridge_rejects_forged_cursor_prefix_without_mutation(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        machine = machine_from_admission(prefix.state)
        forged = replace(machine, consumed_input_ids=())
        with self.assertRaises(ValueError):
            restore_replay_state_from_snapshot(prefix.state, forged)
        self.assertEqual(forged.consumed_input_ids, ())

    def test_restore_bridge_rejects_replay_log_payload_drift(self):
        prefix = replay(replay_initial(), accepted_inputs(), target=Fraction(5))
        self.assertEqual(prefix.code, ReplayCode.OK, prefix.detail)
        machine = machine_from_admission(prefix.state)
        forged_entry = replace(machine.replay_log.entries[1], payload="tampered")
        forged_log = replace(
            machine.replay_log,
            entries=(machine.replay_log.entries[0], forged_entry),
        )
        forged = replace(machine, replay_log=forged_log)
        with self.assertRaises(ValueError):
            restore_replay_state_from_snapshot(prefix.state, forged)
        self.assertEqual(machine.replay_log.entries[1].payload, "payload-b")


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
                        foreign_admission, restored.restored_state,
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
                admission_without_identity, restored.restored_state,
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
