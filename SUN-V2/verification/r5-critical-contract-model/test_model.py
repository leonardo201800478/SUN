import unittest
from dataclasses import replace

from model import (
    AdmissionBook, AdmissionSpec, Blocked, BoundaryProvenance,
    EffectLedger, EffectSpec, ExactClockConverter, IndeterminateCausalOrder, InputEntry,
    InterruptRecord, InvalidInput, LateInput, Participant, ReplayEnvelope,
    ReplayIdentity, RestoreRegistry, SnapshotArtifact, UnsupportedSnapshot,
    WaitRecord, ParticipantPayload, apply_atomic_effects, capture_snapshot,
    digest, restore_snapshot, validate_boundary,
)


class ExactClockConversionTests(unittest.TestCase):
    def test_chunked_advance_preserves_integer_remainder_and_phase(self):
        whole = ExactClockConverter(numerator=2, denominator=3, remainder=1)
        chunked = ExactClockConverter(numerator=2, denominator=3, remainder=1)

        whole_result = whole.advance(7)
        chunked.advance(2)
        chunked_result = chunked.advance(5)

        self.assertEqual(whole_result, chunked_result)
        self.assertEqual(whole_result, (5, 0))
        self.assertEqual(whole.common_progress, chunked.common_progress)
        self.assertEqual(whole.remainder, chunked.remainder)

    def test_snapshot_restore_preserves_conversion_remainder(self):
        uninterrupted = ExactClockConverter(numerator=5, denominator=7, remainder=3)
        resumed = ExactClockConverter(numerator=5, denominator=7, remainder=3)

        uninterrupted.advance(11)
        resumed.advance(4)
        resumed = ExactClockConverter.restore(resumed.snapshot())
        self.assertEqual(resumed.advance(7), (
            uninterrupted.common_progress, uninterrupted.remainder
        ))

    def test_invalid_conversion_rejects_without_mutating_phase(self):
        converter = ExactClockConverter(numerator=1, denominator=0, remainder=0)
        before = (converter.common_progress, converter.remainder)
        with self.assertRaises(IndeterminateCausalOrder):
            converter.advance(10)
        self.assertEqual((converter.common_progress, converter.remainder), before)


    def test_fractional_and_boolean_clock_values_are_rejected_atomically(self):
        cases = (
            (ExactClockConverter(2, 3), 1.5),
            (ExactClockConverter(2, 3), True),
            (ExactClockConverter(2.0, 3), 1),
            (ExactClockConverter(2, 3, remainder=0.5), 1),
        )
        for converter, ticks in cases:
            before = converter.snapshot()
            with self.subTest(converter=converter, ticks=ticks):
                with self.assertRaises(IndeterminateCausalOrder):
                    converter.advance(ticks)
                self.assertEqual(converter.snapshot(), before)

    def test_restore_rejects_fractional_or_boolean_clock_state(self):
        for state in ((2.0, 3, 0, 0), (2, 3, 0.5, 0), (2, 3, 0, True)):
            with self.subTest(state=state), self.assertRaises(InvalidInput):
                ExactClockConverter.restore(state)


class AdmissionFrontierTests(unittest.TestCase):
    def make_book(self):
        return AdmissionBook(
            AdmissionSpec("cpu", ("cpu", "vdp", "psg"), watermark_common=80),
            {
                "cpu": Participant("cpu", 91),
                "vdp": Participant("vdp", 88),
                "psg": Participant("psg", 84),
            },
            safe_horizons={"cpu": 120, "vdp": 130, "psg": 140},
        )

    def test_incomplete_participant_set_blocks_without_mutation(self):
        book = self.make_book()
        del book.participants["psg"]
        before = book.state_digest()
        with self.assertRaises(Blocked):
            book.accept("input-1", 100, "payload")
        self.assertEqual(book.state_digest(), before)

    def test_participant_map_identity_mismatch_is_invalid(self):
        book = self.make_book()
        book.participants["psg"] = Participant("vdp", 84)
        before = book.state_digest()
        with self.assertRaises(InvalidInput):
            book.accept("input-1", 100, "payload")
        self.assertEqual(book.state_digest(), before)

    def test_malformed_batch_is_rejected_before_mutation(self):
        book = self.make_book()
        before = book.state_digest()
        with self.assertRaises(InvalidInput):
            book.accept_batch((("valid", 92, "A"), ("", 93, "B")))
        self.assertEqual(book.state_digest(), before)

    def test_invalid_conversion_is_indeterminate_not_partial_maximum(self):
        book = self.make_book()
        book.participants["psg"] = Participant("psg", 84, conversion_valid=False)
        before = book.state_digest()
        with self.assertRaises(IndeterminateCausalOrder):
            book.accept("input-1", 1000, "payload")
        self.assertEqual(book.state_digest(), before)

    def test_AE_uses_all_participants_and_watermark(self):
        book = self.make_book()
        self.assertEqual(book.frontier(), 91)
        accepted = book.accept("input-1", 92, "payload")
        self.assertEqual(accepted, ("input-1", 92, "payload"))

    def test_cancellation_admission_uses_same_global_AE_before_mutation(self):
        book = self.make_book()
        before = book.state_digest()
        with self.assertRaises(LateInput):
            book.admit_cancel("cancel-1", 91, "cancel-payload")
        self.assertEqual(book.state_digest(), before)

        accepted = book.admit_cancel("cancel-1", 92, "cancel-payload")
        self.assertEqual(accepted, ("cancel:cancel-1", 92, "cancel-payload"))
        self.assertEqual(book.safe_horizons, {"cpu": None, "vdp": None, "psg": None})

    def test_new_accepted_input_invalidates_all_participant_horizons(self):
        book = self.make_book()
        book.accept("input-1", 92, "payload")
        self.assertEqual(book.safe_horizons, {"cpu": None, "vdp": None, "psg": None})

    def test_idempotent_input_retry_does_not_mutate_horizons_again(self):
        book = self.make_book()
        accepted = book.accept("input-1", 92, "payload")
        before = book.state_digest()
        self.assertEqual(book.accept("input-1", 92, "payload"), accepted)
        self.assertEqual(book.state_digest(), before)

    def test_equal_or_earlier_timestamp_is_late_without_mutation(self):
        book = self.make_book()
        before = book.state_digest()
        for instant in (91, 80, 90):
            with self.subTest(instant=instant):
                with self.assertRaises(LateInput):
                    book.accept(f"input-{instant}", instant, "payload")
                self.assertEqual(book.state_digest(), before)

    def test_batch_validation_is_atomic(self):
        book = self.make_book()
        before = book.state_digest()
        batch = (
            ("first", 92, "a"),
            ("invalid-middle", 91, "b"),
            ("last", 95, "c"),
        )
        with self.assertRaises(LateInput):
            book.accept_batch(batch)
        self.assertEqual(book.state_digest(), before)
        self.assertEqual(book.accepted, [])
        self.assertEqual(book.safe_horizons, {"cpu": 120, "vdp": 130, "psg": 140})

    def test_batch_duplicate_identity_rejected_before_mutation(self):
        book = self.make_book()
        before = book.state_digest()
        with self.assertRaises(InvalidInput):
            book.accept_batch((("same", 92, "a"), ("same", 93, "b")))
        self.assertEqual(book.state_digest(), before)

    def test_full_batch_retry_is_idempotent_partial_overlap_is_invalid(self):
        book = self.make_book()
        batch = (("a", 92, "A"), ("b", 93, "B"))
        self.assertEqual(book.accept_batch(batch), batch)
        before = book.state_digest()
        self.assertEqual(book.accept_batch(batch), batch)
        self.assertEqual(book.state_digest(), before)
        with self.assertRaises(InvalidInput):
            book.accept_batch((("a", 92, "A"), ("c", 94, "C")))
        self.assertEqual(book.state_digest(), before)


    def test_non_integer_participant_or_watermark_coordinate_is_invalid(self):
        cases = (
            ("cpu-progress", lambda book: book.participants.__setitem__("cpu", Participant("cpu", 91.5))),
            ("bool-progress", lambda book: book.participants.__setitem__("vdp", Participant("vdp", True))),
            ("float-watermark", lambda book: setattr(book, "spec", AdmissionSpec("cpu", ("cpu", "vdp", "psg"), 80.5))),
        )
        for label, mutate in cases:
            with self.subTest(label=label):
                book = self.make_book()
                mutate(book)
                before = book.state_digest()
                with self.assertRaises(InvalidInput):
                    book.accept("input-invalid-coordinate", 100, "payload")
                self.assertEqual(book.state_digest(), before)


class EffectAtomicityAndCancellationTests(unittest.TestCase):
    def test_staged_atomic_effect_failure_does_not_publish_prefix(self):
        initial = {"device": [0]}
        def first(state):
            state["device"].append(1)
            return state
        def failing(state):
            state["device"].append(2)
            raise RuntimeError("injected-between-subeffects")
        with self.assertRaises(RuntimeError):
            apply_atomic_effects(initial, (first, failing))
        self.assertEqual(initial, {"device": [0]})

    def test_partial_effect_failure_preserves_prefix_and_recovery_runs_suffix(self):
        ledger = EffectLedger(
            owner="bus",
            plan=(EffectSpec("read-sample", False), EffectSpec("write-commit", True)),
        )
        calls = []
        ledger.apply_next(lambda: calls.append("sample") or 0x5A)
        ledger.fail("injected-after-sample")
        before = ledger.retry()
        self.assertEqual(before["committed"], (("read-sample", 0x5A),))
        self.assertEqual(before["pending"], ("write-commit",))
        self.assertEqual(ledger.retry(), before)
        self.assertEqual(calls, ["sample"])

        ledger.recover("bus", {"write-commit": lambda: calls.append("commit") or "written"})
        self.assertEqual(calls, ["sample", "commit"])
        self.assertEqual(ledger.status, "pending")
        self.assertEqual(tuple(ledger.committed), ("read-sample", "write-commit"))

    def test_closure_failure_after_external_prefix_is_ambiguous_and_not_recoverable(self):
        ledger = EffectLedger("bus", (EffectSpec("write", True),))
        external = []
        def partial_then_raise():
            external.append("prefix-applied")
            raise RuntimeError("failed-inside-closure")
        with self.assertRaisesRegex(RuntimeError, "failed-inside-closure"):
            ledger.apply_next(partial_then_raise)
        self.assertEqual(ledger.status, "failed")
        self.assertEqual(ledger.pending, ["write"])
        retry_record = ledger.retry()
        self.assertEqual(retry_record["status"], "failed")
        self.assertEqual(retry_record["ambiguous_effect"], "write")
        self.assertEqual(retry_record["terminal_result"], ("indeterminate", "write", "failed-inside-closure"))
        before_cancel = ledger.retry()
        with self.assertRaises(InvalidInput):
            ledger.cancel("unsafe")
        self.assertEqual(ledger.retry(), before_cancel)
        with self.assertRaises(Blocked):
            ledger.recover("bus", {"write": lambda: external.append("duplicated")})
        self.assertEqual(external, ["prefix-applied"])

    def test_reversible_committed_effect_does_not_automatically_close_cancel_window(self):
        ledger = EffectLedger(
            owner="bus",
            plan=(EffectSpec("reversible-stage", False), EffectSpec("later-effect", True)),
        )
        ledger.apply_next(lambda: "reversible-result")
        result = ledger.cancel("owner-cancelled")
        self.assertEqual(result, ("cancelled", "owner-cancelled"))
        self.assertEqual(ledger.committed, {"reversible-stage": "reversible-result"})

    def test_cancel_after_first_irreversible_effect_is_rejected_without_mutation(self):
        ledger = EffectLedger(
            owner="bus",
            plan=(EffectSpec("reversible", False), EffectSpec("irreversible", True)),
        )
        ledger.apply_next(lambda: "r")
        ledger.apply_next(lambda: "i")
        before = ledger.retry()
        with self.assertRaises(LateInput):
            ledger.cancel("too-late")
        self.assertEqual(ledger.retry(), before)


class BoundaryProvenanceTests(unittest.TestCase):
    def test_exact_device_profile_revision_operation_is_required(self):
        provenance = BoundaryProvenance(
            "sms-vdp", "SMS1-NTSC", "315-5124-r1", "data-port-write",
            "evidence-001", "OBSERVATION", "R1-v0.3.22",
        )
        self.assertTrue(validate_boundary(
            provenance, device_id="sms-vdp", profile="SMS1-NTSC",
            revision="315-5124-r1", operation="data-port-write",
        ))
        with self.assertRaises(InvalidInput):
            validate_boundary(
                provenance, device_id="sms-vdp", profile="SG1000-NTSC",
                revision="315-5124-r1", operation="data-port-write",
            )

    def test_hypothesis_and_inference_cannot_authorize_effect(self):
        for classification in ("HYPOTHESIS", "INFERENCE", "HYPOTHESIS/INFERENCE"):
            provenance = BoundaryProvenance(
                "sms-vdp", "SMS1-NTSC", "315-5124-r1", "data-port-write",
                "evidence-001", classification, "R1-v0.3.22",
            )
            with self.subTest(classification=classification), self.assertRaises(Blocked):
                validate_boundary(
                    provenance, device_id="sms-vdp", profile="SMS1-NTSC",
                    revision="315-5124-r1", operation="data-port-write",
                )

    def test_unknown_boundary_cannot_authorize_effect(self):
        provenance = BoundaryProvenance(
            "sms-vdp", "SMS1-NTSC", "315-5124-r1", "data-port-write",
            "evidence-unknown", "UNKNOWN", "R1-v0.3.22",
        )
        with self.assertRaises(Blocked):
            validate_boundary(
                provenance, device_id="sms-vdp", profile="SMS1-NTSC",
                revision="315-5124-r1", operation="data-port-write",
            )


class CompositeSnapshotTests(unittest.TestCase):
    PROFILE = "SMS1-NTSC"
    REQUIRED = ("chronos", "cpu", "bus", "wait", "irq", "deadlines", "memory", "mapper", "vdp", "psg")

    def make_wait(self):
        return WaitRecord(
            "fixture_wait", 2, 1, 1,
            (("T2", 100, True), ("TW1", 101, True)),
            "WAITING", "TW2", "progress-token-1",
        )

    def make_irq(self):
        return InterruptRecord(
            "INT", True, True, False, "present", "pending",
            iff1=False, iff2=False, ei_delay=1,
            int_line_asserted=True, nmi_line_asserted=False,
            pending_transitions=(("int-transition-2", "INT", False, 155),),
            pending_nmi_edge=True,
            last_sample_boundary="z80-int-sample-1",
        )

    def make_replay(self):
        identity = ReplayIdentity(
            "replay-1", "a" * 64, "b" * 64, "R1-v0.3.22",
            "R2-model-v1", self.PROFILE, "315-5124-r1", "line-root",
        )
        entries = (
            InputEntry(1, "input-1", 100, "p1"),
            InputEntry(2, "input-2", 101, "p2"),
            InputEntry(3, "input-3", 102, "p3"),
        )
        return ReplayEnvelope(
            identity, entries, 2, ("input-1", "input-2"),
            ReplayEnvelope.expected_digest(entries),
        )

    def make_payloads(self, cut_id="cut-100"):
        return tuple(
            ParticipantPayload(name, 1, self.PROFILE, cut_id, digest(name))
            for name in self.REQUIRED
        )

    def make_snapshot(self):
        return capture_snapshot(
            self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
            self.make_wait(), self.make_irq(), self.make_replay(),
        )

    def test_missing_required_component_is_unsupported(self):
        payloads = self.make_payloads()[:-1]
        with self.assertRaises(UnsupportedSnapshot):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, payloads,
                self.make_wait(), self.make_irq(), self.make_replay(),
            )

    def test_inconsistent_causal_cut_is_unsupported(self):
        payloads = self.make_payloads()
        payloads = payloads[:-1] + (
            ParticipantPayload("psg", 1, self.PROFILE, "cut-other", "sha-psg"),
        )
        with self.assertRaises(UnsupportedSnapshot):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, payloads,
                self.make_wait(), self.make_irq(), self.make_replay(),
            )

    def test_wait_unknown_is_not_converted_to_inactive(self):
        wait = replace(self.make_wait(), source="UNKNOWN")
        with self.assertRaises(UnsupportedSnapshot):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                wait, self.make_irq(), self.make_replay(),
            )

    def test_wait_cross_field_invariants_reject_missing_samples_auto_external_and_bool(self):
        cases = (
            replace(self.make_wait(), external_tws_consumed=7, samples=()),
            replace(self.make_wait(), source="automatic_tw", external_tws_consumed=1),
            replace(self.make_wait(), automatic_tws_required=True),
            replace(self.make_wait(), samples=(("T2", 100, 1),)),
            replace(self.make_wait(), samples=(("bad",),)),
        )
        for wait in cases:
            with self.subTest(wait=wait), self.assertRaises((InvalidInput, UnsupportedSnapshot)):
                wait.validate()

    def test_waiting_snapshot_preserves_source_budget_samples_and_resume_point(self):
        artifact = self.make_snapshot()
        self.assertEqual(artifact.wait.source, "fixture_wait")
        self.assertEqual(artifact.wait.automatic_tws_consumed, 1)
        self.assertEqual(artifact.wait.external_tws_consumed, 1)
        self.assertEqual(artifact.wait.next_sample_point, "TW2")
        self.assertEqual(artifact.wait.progress_token, "progress-token-1")

    def test_irq_unreachable_state_and_unknown_effect_are_rejected(self):
        invalid = replace(self.make_irq(), accepted="NMI")
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), invalid, self.make_replay(),
            )
        unknown = replace(self.make_irq(), device_effect_presence="unknown")
        with self.assertRaises(UnsupportedSnapshot):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), unknown, self.make_replay(),
            )

    def test_interrupt_snapshot_preserves_cpu_latches_lines_and_edges(self):
        artifact = self.make_snapshot()
        restored = artifact.interrupt
        self.assertEqual(restored.iff1, False)
        self.assertEqual(restored.iff2, False)
        self.assertEqual(restored.ei_delay, 1)
        self.assertTrue(restored.int_line_asserted)
        self.assertTrue(restored.pending_nmi_edge)
        self.assertEqual(restored.last_sample_boundary, "z80-int-sample-1")
        self.assertEqual(restored.pending_transitions, (("int-transition-2", "INT", False, 155),))

    def test_acknowledge_cannot_start_without_accepted_INT(self):
        impossible = replace(self.make_irq(), accepted=None, acknowledge_active=False)
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), impossible, self.make_replay(),
            )

    def test_closed_ack_with_pending_required_effect_is_rejected(self):
        impossible = replace(self.make_irq(), acknowledge_active=False)
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), impossible, self.make_replay(),
            )

    def test_absent_interrupt_device_effect_requires_none_commit(self):
        impossible = replace(
            self.make_irq(), device_effect_presence="none", device_effect_commit="pending"
        )
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), impossible, self.make_replay(),
            )

    def test_replay_cursor_is_consumed_prefix_and_future_inputs_remain(self):
        artifact = self.make_snapshot()
        self.assertEqual(artifact.replay.input_cursor, 2)
        self.assertEqual(artifact.replay.consumed_ids, ("input-1", "input-2"))
        self.assertEqual(artifact.replay.entries[2].input_id, "input-3")

    def test_replay_profile_and_hardware_revision_are_distinct(self):
        replay = self.make_replay()
        self.assertEqual(replay.identity.profile, self.PROFILE)
        self.assertEqual(replay.identity.profile_revision, "315-5124-r1")

        wrong_profile = replace(
            replay, identity=replace(replay.identity, profile="SG1000-NTSC")
        )
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), self.make_irq(), wrong_profile,
            )

        missing_revision = replace(
            replay, identity=replace(replay.identity, profile_revision="")
        )
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), self.make_irq(), missing_revision,
            )

    def test_replay_duplicate_input_identity_is_rejected(self):
        replay = self.make_replay()
        duplicate_entries = (
            InputEntry(1, "same", 100, "p1"),
            InputEntry(2, "same", 101, "p2"),
        )
        invalid = replace(
            replay, entries=duplicate_entries, input_cursor=0, consumed_ids=(),
            log_digest=ReplayEnvelope.expected_digest(duplicate_entries),
        )
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), self.make_irq(), invalid,
            )

    def test_replay_digest_and_cursor_mismatch_are_rejected(self):
        replay = self.make_replay()
        bad_digest = replace(replay, log_digest="0" * 64)
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), self.make_irq(), bad_digest,
            )
        bad_cursor = replace(replay, input_cursor=1)
        with self.assertRaises(InvalidInput):
            capture_snapshot(
                self.PROFILE, "cut-100", self.REQUIRED, self.make_payloads(),
                self.make_wait(), self.make_irq(), bad_cursor,
            )

    def test_restore_requires_registry_and_returns_only_complete_state(self):
        artifact = self.make_snapshot()
        with self.assertRaises(InvalidInput):
            restore_snapshot(
                artifact, expected_profile=self.PROFILE, parent_line="line-root",
                restore_operation_id="restore-1", new_line_id="line-child-1",
                registry=None,
            )

        machine, registry = restore_snapshot(
            artifact, expected_profile=self.PROFILE, parent_line="line-root",
            restore_operation_id="restore-1", new_line_id="line-child-1",
            registry=RestoreRegistry(),
        )
        self.assertEqual(machine.causal_line_id, "line-child-1")
        self.assertEqual(machine.input_cursor, 2)
        self.assertEqual(machine.wait, artifact.wait)
        self.assertEqual(machine.interrupt, artifact.interrupt)
        self.assertEqual(machine.replay, artifact.replay)
        self.assertEqual(machine.replay.identity.profile, self.PROFILE)
        self.assertEqual(machine.replay.identity.profile_revision, "315-5124-r1")
        self.assertEqual(len(registry.records), 1)

    def test_restore_retry_is_idempotent_and_conflicting_reuse_rejected(self):
        artifact = self.make_snapshot()
        machine, registry = restore_snapshot(
            artifact, expected_profile=self.PROFILE, parent_line="line-root",
            restore_operation_id="restore-1", new_line_id="line-child-1",
            registry=RestoreRegistry(),
        )
        retry, same_registry = restore_snapshot(
            artifact, expected_profile=self.PROFILE, parent_line="line-root",
            restore_operation_id="restore-1", new_line_id="line-child-1",
            registry=registry,
        )
        self.assertEqual(retry, machine)
        self.assertEqual(same_registry, registry)

        with self.assertRaises(InvalidInput):
            restore_snapshot(
                artifact, expected_profile=self.PROFILE, parent_line="line-root",
                restore_operation_id="restore-1", new_line_id="line-child-conflict",
                registry=registry,
            )

    def test_distinct_restore_operation_creates_sibling_line(self):
        artifact = self.make_snapshot()
        _, registry = restore_snapshot(
            artifact, expected_profile=self.PROFILE, parent_line="line-root",
            restore_operation_id="restore-a", new_line_id="line-a",
            registry=RestoreRegistry(),
        )
        sibling, registry2 = restore_snapshot(
            artifact, expected_profile=self.PROFILE, parent_line="line-root",
            restore_operation_id="restore-b", new_line_id="line-b",
            registry=registry,
        )
        self.assertEqual(sibling.causal_line_id, "line-b")
        self.assertEqual(len(registry2.records), 2)
        self.assertNotEqual(registry2.records[0].child_line, registry2.records[1].child_line)

    def test_restore_rejects_replaced_payload_with_stale_digest_without_mutation(self):
        artifact = self.make_snapshot()
        original_digest = artifact.artifact_digest
        modified_payloads = (replace(artifact.payloads[0], payload_digest="f" * 64),) + artifact.payloads[1:]
        tampered = replace(artifact, payloads=modified_payloads)
        registry = RestoreRegistry()
        with self.assertRaises(InvalidInput):
            restore_snapshot(
                tampered, expected_profile=self.PROFILE, parent_line="line-root",
                restore_operation_id="restore-tampered", new_line_id="line-child",
                registry=registry,
            )
        self.assertEqual(registry, RestoreRegistry())
        self.assertEqual(tampered.artifact_digest, original_digest)

    def test_restore_rejects_profile_mismatch_without_publishing(self):
        artifact = self.make_snapshot()
        with self.assertRaises(InvalidInput):
            restore_snapshot(
                artifact, expected_profile="SG1000-NTSC", parent_line="line-root",
                restore_operation_id="restore-1", new_line_id="line-child",
                registry=RestoreRegistry(),
            )


if __name__ == "__main__":
    unittest.main()
