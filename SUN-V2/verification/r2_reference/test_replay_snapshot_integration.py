"""End-to-end R2-T11/T12 replay-log snapshot/restore/resume composition."""
import unittest
from dataclasses import replace
from fractions import Fraction

from replay_reference import (
    ExternalInput, InputContract, Participant, ReplayCode, ReplayState,
    accept_batch, advance_to, recalculate_horizon,
)
from snapshot_reference import (
    DomainState, InterruptRecord, MachineState,
    ReplayInputEffect, ReplayLogEntry, SnapshotCode, build_component_payload,
    build_replay_log, capture, restore, RestoreRegistry,
)
from replay_resume_reference import (
    ReplayResumeCode, consume_next_replay_entry,
)


def replay_initial():
    return ReplayState(
        "SMS-NTSC",
        (
            Participant("cpu", Fraction(1), Fraction(10)),
            Participant("vdp", Fraction(2), Fraction(10)),
        ),
        (InputContract("port-write", ("cpu", "vdp")),),
        Fraction(2),
    )


def event(identity, at, order):
    return ExternalInput(
        identity, "port-write", "cpu", Fraction(at), f"payload-{identity}",
        ("cpu", "vdp"), order, False,
    )


def machine_from_admission(replay_state):
    """Project only T11/T12's accepted log, consumed prefix and exact P_d/W.

    This is intentionally not a serializer for all ReplayState fields:
    horizons, pending obligations and batch-reservation metadata have their
    own admission-model semantics and are not represented by MachineState.
    The fixture below requires those admission obligations to be resolved.
    """
    if replay_state.recalculate_required or replay_state.pending_obligations:
        raise AssertionError("fixture must be at a resumable causal cut")
    if any(
        participant.progress_common is None or not participant.conversion_valid
        for participant in replay_state.participants
    ):
        raise AssertionError("fixture requires complete exact participant progress")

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
        replay_id="r2-t12-replay",
        rom_sha256="1" * 64,
        profile=replay_state.profile,
        initial_state_sha256="2" * 64,
        contract_version="R1-v0.3.21",
        model_version="R1-0.3.21",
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
        model_version="R1-0.3.21",
        domains=tuple(
            DomainState(item.name, item.progress_common, Fraction(0))
            for item in replay_state.participants
        ),
        watermark=replay_state.watermark,
        deadlines=(),
        transactions=(),
        interrupts=InterruptRecord(),
        input_cursor=len(consumed),
        replay_id="r2-t12-replay",
        causal_line_id="line-root",
        consumed_input_ids=consumed,
        consumed_input_effects=effects,
        replay_log=log,
        rom_sha256="1" * 64,
        initial_state_sha256="2" * 64,
        contract_version="R1-v0.3.21",
        profile_revision="SMS-NTSC-ABSTRACT-R2-1",
        required_components=required,
        component_payloads=payloads,
        input_contracts=replay_state.contracts,
    )


def admit_and_apply_prefix(target):
    state = replay_initial()
    admitted = accept_batch(state, (event("a", 5, 1), event("b", 6, 2)))
    if admitted.code is not ReplayCode.OK:
        raise AssertionError(admitted.detail)
    state = admitted.state
    for name in tuple(state.recalculate_required):
        participant = next(item for item in state.participants if item.name == name)
        result = recalculate_horizon(state, name, participant.horizon_common)
        if result.code is not ReplayCode.OK:
            raise AssertionError(result.detail)
        state = result.state
    advanced = advance_to(state, Fraction(target))
    if advanced.code is not ReplayCode.OK:
        raise AssertionError(advanced.detail)
    return advanced.state


class R2T11T12ReplaySnapshotCompositionTests(unittest.TestCase):
    def test_accepted_replay_prefix_survives_capture_restore_and_suffix_resume(self):
        # Reference execution consumes both accepted inputs without interruption.
        continuous_admission = admit_and_apply_prefix(7)
        continuous_machine = machine_from_admission(continuous_admission)
        while True:
            step = consume_next_replay_entry(continuous_machine)
            if step.code is ReplayResumeCode.COMPLETE:
                break
            self.assertEqual(step.code, ReplayResumeCode.OK, "R2-MUTATION: replay cursor must advance after consumption; consumed input effect must advance with cursor")
            continuous_machine = step.state

        # Interrupted execution consumes only the first input before snapshot.
        prefix_admission = admit_and_apply_prefix(5)
        prefix_machine = machine_from_admission(prefix_admission)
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
            expected_version="R1-0.3.21",
            restore_operation_id="r2-t11-t12-resume",
            parent_causal_line_id=artifact.state.causal_line_id,
            registry=RestoreRegistry(),
        )
        self.assertEqual(restored.code, SnapshotCode.OK, restored.detail)
        resumed_machine = restored.restored_state
        self.assertIsNotNone(resumed_machine)

        # Restore must retain the immutable suffix and exact consumed prefix.
        self.assertEqual(resumed_machine.replay_log, continuous_machine.replay_log)
        self.assertEqual(resumed_machine.input_cursor, 1)
        self.assertEqual(resumed_machine.consumed_input_ids, ("a",))
        self.assertEqual(
            tuple(item.identity for item in resumed_machine.replay_log.entries[1:]),
            ("b",),
        )

        # Resume consumes the suffix once, in its accepted sequence order.
        resumed = consume_next_replay_entry(resumed_machine)
        self.assertEqual(resumed.code, ReplayResumeCode.OK, resumed.detail)
        self.assertEqual(resumed.entry.identity, "b")
        resumed_machine = resumed.state
        completed = consume_next_replay_entry(resumed_machine)
        self.assertEqual(completed.code, ReplayResumeCode.COMPLETE, "R2-MUTATION: replay cursor must advance after consumption; consumed input effect must advance with cursor")
        self.assertEqual(completed.state, resumed_machine)

        # Compare replay-relevant state. The restore intentionally creates a
        # new causal line, so only that lineage field is excluded.
        self.assertEqual(resumed_machine.replay_log, continuous_machine.replay_log)
        self.assertEqual(resumed_machine.input_cursor, continuous_machine.input_cursor)
        self.assertEqual(resumed_machine.consumed_input_ids, continuous_machine.consumed_input_ids)
        self.assertEqual(
            resumed_machine.consumed_input_effects,
            continuous_machine.consumed_input_effects,
        )
        self.assertNotEqual(resumed_machine.causal_line_id, continuous_machine.causal_line_id)

    def test_resume_rejects_forged_cursor_prefix_without_mutation(self):
        state = machine_from_admission(admit_and_apply_prefix(5))
        forged = replace(state, consumed_input_ids=())
        result = consume_next_replay_entry(forged)
        self.assertEqual(result.code, ReplayResumeCode.INVALID_INPUT)
        self.assertEqual(result.state, forged)

    def test_end_of_log_is_idempotent(self):
        state = machine_from_admission(admit_and_apply_prefix(7))
        while True:
            result = consume_next_replay_entry(state)
            if result.code is ReplayResumeCode.COMPLETE:
                break
            self.assertEqual(result.code, ReplayResumeCode.OK, result.detail)
            state = result.state
        retry = consume_next_replay_entry(state)
        self.assertEqual(retry.code, ReplayResumeCode.COMPLETE)
        self.assertEqual(retry.state, state)


if __name__ == "__main__":
    unittest.main()
