"""R2-T14 tests for parent-provenance dispatch and same-instant watermark closure."""
import unittest
from dataclasses import replace
from fractions import Fraction

from chronos_reference import (
    ClockDomain, DispatchParentChildRelation, PhaseEvidenceBinding,
    PhaseRelation, make_state,
)
from deadline_reference import Deadline, DeadlineBook, DeadlineCode, DeadlineStatus, publish_deadline
from dispatch_cycle_reference import (
    DispatchEventStatus,
    DispatchSnapshot,
    DispatchToken,
    active_dispatch_token,
    begin_dispatch,
    claim_dispatch_event,
    emit_child,
    finish_dispatch,
    finalize_dispatch_watermark,
    new_dispatch_cycle,
    restore_dispatch_cycle,
    snapshot_dispatch_cycle,
)


def machine(*, progress=0, watermark=None, phase_relations=(),
            phase_evidence_bindings=(), profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            dispatch_parent_child_relations=None):
    """Build a one-domain abstract fixture with complete deadline input classes."""
    return make_state(
        profile=profile,
        domains=[
            ClockDomain(
                "cpu", Fraction(1), progress_local=Fraction(progress),
                horizon_local=Fraction(100),
            )
        ],
        expected_participants=("cpu",),
        watermark_common=None if watermark is None else Fraction(watermark),
        input_participants=(
            ("deadline_publish", frozenset({"cpu"})),
            ("deadline_cancel", frozenset({"cpu"})),
            ("deadline_replace", frozenset({"cpu"})),
        ),
        profile_revision=profile_revision,
        phase_relations=phase_relations,
        phase_evidence_bindings=phase_evidence_bindings,
        dispatch_parent_child_relations=(
            dispatch_parent_child_relations
            if dispatch_parent_child_relations is not None
            else (DispatchParentChildRelation(
                relation_id="cpu-parent-child",
                profile=profile,
                profile_revision=profile_revision,
                scopes=frozenset({"deadline_watermark_group"}),
                parent_owners=frozenset({"cpu"}),
                child_owners=frozenset({"cpu"}),
            ),)
        ),
    )


def published_roots(*, descriptors=(("root", 1, 0, False),), max_microsteps=4):
    """Publish fixture roots; descriptors are identity, generation, level, commutative."""
    state = machine()
    book = DeadlineBook(max_microsteps=max_microsteps)
    for identity, generation, microstep, commutative in descriptors:
        result = publish_deadline(
            book, state, owner="cpu", identity=identity, generation=generation,
            at_common=Fraction(10), effect_id=f"effect:{identity}:{generation}",
            microstep=microstep > 0,
            microstep_level=microstep if microstep > 0 else None,
            commutative=commutative,
        )
        if result.code is not DeadlineCode.ACCEPTED:
            raise AssertionError(result.detail)
        book = result.book
    cycle = new_dispatch_cycle(book, at_common=Fraction(10))
    if cycle.code is not DeadlineCode.ACCEPTED:
        raise AssertionError(cycle.detail)
    return cycle.cycle, state


class R2T14DispatchProvenanceTests(unittest.TestCase):
    def test_claim_dispatch_child_finish_and_watermark_form_one_cycle(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        self.assertEqual(claimed.code, DeadlineCode.ACCEPTED)
        self.assertIsNone(claimed.cycle.book.watermark_common)

        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        self.assertEqual(begun.code, DeadlineCode.ACCEPTED)
        token = begun.token
        blocked_open = finalize_dispatch_watermark(
            begun.cycle, state, target_common=Fraction(10)
        )
        self.assertEqual(blocked_open.code, DeadlineCode.BLOCKED)
        self.assertEqual(blocked_open.cycle, begun.cycle)

        child = emit_child(
            begun.cycle, token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        child_event = next(item for item in child.cycle.book.deadlines
                           if item.identity == "child")
        self.assertEqual(child_event.microstep, 1)
        self.assertEqual(child.cycle.parent_links, (("child", 1, "root", 1),))
        self.assertIsNone(child.cycle.book.watermark_common)

        finished_root = finish_dispatch(child.cycle, token)
        self.assertEqual(finished_root.code, DeadlineCode.ACCEPTED)
        root = next(item for item in finished_root.cycle.book.deadlines
                    if item.identity == "root")
        self.assertEqual(root.status, DeadlineStatus.SCHEDULED)
        self.assertIn(("root", 1, DispatchEventStatus.COMPLETED),
                      finished_root.cycle.event_states)
        self.assertEqual(finish_dispatch(finished_root.cycle, token).code,
                         DeadlineCode.STALE_IGNORED)

        blocked_child = finalize_dispatch_watermark(
            finished_root.cycle, state, target_common=Fraction(10)
        )
        self.assertEqual(blocked_child.code, DeadlineCode.BLOCKED)

        claimed_child = claim_dispatch_event(
            finished_root.cycle, state, identity="child", generation=1
        )
        self.assertEqual(claimed_child.code, DeadlineCode.ACCEPTED)
        begun_child = begin_dispatch(
            claimed_child.cycle, identity="child", generation=1
        )
        self.assertEqual(begun_child.code, DeadlineCode.ACCEPTED)
        finished_child = finish_dispatch(begun_child.cycle, begun_child.token)
        self.assertEqual(finished_child.code, DeadlineCode.ACCEPTED)

        closed = finalize_dispatch_watermark(
            finished_child.cycle, state, target_common=Fraction(10)
        )
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        self.assertEqual(closed.cycle.book.watermark_common, Fraction(10))
        completed = {
            (item.identity, item.generation): item.status
            for item in closed.cycle.book.deadlines
        }
        self.assertEqual(completed[("root", 1)], DeadlineStatus.COMPLETED)
        self.assertEqual(completed[("child", 1)], DeadlineStatus.COMPLETED)

    def test_unrelated_roots_at_different_microsteps_are_not_ordered_by_number(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, False), ("root-b", 1, 1, False))
        )
        before = cycle
        result = claim_dispatch_event(cycle, state, identity="root-a", generation=1)
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.cycle, before)

    def test_unrelated_noncommutative_roots_same_level_remain_indeterminate(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, False), ("root-b", 1, 0, False))
        )
        result = claim_dispatch_event(cycle, state, identity="root-a", generation=1)
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.cycle, cycle)

    def test_independent_commutative_roots_can_be_processed(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, True), ("root-b", 1, 1, True))
        )
        first = claim_dispatch_event(cycle, state, identity="root-a", generation=1)
        self.assertEqual(first.code, DeadlineCode.ACCEPTED)
        started = begin_dispatch(first.cycle, identity="root-a", generation=1)
        finished = finish_dispatch(started.cycle, started.token)
        second = claim_dispatch_event(
            finished.cycle, state, identity="root-b", generation=1
        )
        self.assertEqual(second.code, DeadlineCode.ACCEPTED)


    def test_profile_owned_phase_order_can_order_unrelated_noncommutative_roots(self):
        relation = PhaseRelation(
            relation_id="dispatch-phase-order",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            scopes=frozenset({"deadline_watermark_group"}),
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2}),
            precedes=frozenset({(1, 2)}),
        )
        bindings = tuple(
            PhaseEvidenceBinding(
                evidence_id=evidence_id,
                relation_id=relation.relation_id,
                profile=relation.profile,
                profile_revision=relation.profile_revision,
                scopes=relation.scopes,
                source="synthetic dispatch-order fixture",
                source_domain="cpu",
            )
            for evidence_id in ("phase-first", "phase-second")
        )
        state = machine(
            phase_relations=(relation,),
            phase_evidence_bindings=bindings,
        )
        first = publish_deadline(
            DeadlineBook(), state, owner="cpu", identity="phase-first",
            generation=1, at_common=Fraction(10), effect_id="effect:first",
            phase_relation_id=relation.relation_id, phase_order=1,
            phase_evidence="phase-first",
        )
        second = publish_deadline(
            first.book, state, owner="cpu", identity="phase-second",
            generation=1, at_common=Fraction(10), effect_id="effect:second",
            phase_relation_id=relation.relation_id, phase_order=2,
            phase_evidence="phase-second",
        )
        cycle = new_dispatch_cycle(second.book, at_common=Fraction(10))
        claimed_first = claim_dispatch_event(
            cycle.cycle, state, identity="phase-first", generation=1
        )
        self.assertEqual(claimed_first.code, DeadlineCode.ACCEPTED)
        started = begin_dispatch(
            claimed_first.cycle, identity="phase-first", generation=1
        )
        finished = finish_dispatch(started.cycle, started.token)
        claimed_second = claim_dispatch_event(
            finished.cycle, state, identity="phase-second", generation=1
        )
        self.assertEqual(claimed_second.code, DeadlineCode.ACCEPTED)
        states = {
            (identity, generation): status
            for identity, generation, status in claimed_second.cycle.event_states
        }
        self.assertEqual(states[("phase-first", 1)], DispatchEventStatus.COMPLETED)
        self.assertEqual(states[("phase-second", 1)], DispatchEventStatus.CLAIMED)

    def test_dispatch_token_is_bound_to_profile_and_revision(self):
        cycle_a, state_a = published_roots()
        claimed_a = claim_dispatch_event(
            cycle_a, state_a, identity="root", generation=1
        )
        begun_a = begin_dispatch(
            claimed_a.cycle, identity="root", generation=1
        )
        token_a = begun_a.token

        alternate_profiles = (
            machine(
                profile="SMS-PAL-ABSTRACT",
                profile_revision=state_a.profile_revision,
            ),
            machine(
                profile=state_a.profile,
                profile_revision="candidate-r1-0.3.20",
            ),
        )
        for state_b in alternate_profiles:
            with self.subTest(
                profile=state_b.profile,
                revision=state_b.profile_revision,
            ):
                cycle_b_result = new_dispatch_cycle(
                    cycle_a.book, at_common=Fraction(10)
                )
                self.assertEqual(cycle_b_result.code, DeadlineCode.ACCEPTED)
                claimed_b = claim_dispatch_event(
                    cycle_b_result.cycle, state_b,
                    identity="root", generation=1,
                )
                self.assertEqual(claimed_b.code, DeadlineCode.ACCEPTED)
                begun_b = begin_dispatch(
                    claimed_b.cycle, identity="root", generation=1
                )
                self.assertEqual(begun_b.code, DeadlineCode.ACCEPTED)
                self.assertNotEqual(token_a, begun_b.token)

                rejected = emit_child(
                    begun_b.cycle, token_a, state_b, owner="cpu",
                    identity="foreign-child", generation=1,
                    effect_id="effect:foreign-child:1",
                )
                self.assertEqual(rejected.code, DeadlineCode.STALE_IGNORED)
                self.assertEqual(rejected.cycle, begun_b.cycle)

    def test_missing_or_obsolete_parent_generation_cannot_dispatch(self):
        cycle, state = published_roots()
        missing = begin_dispatch(cycle, identity="missing", generation=1)
        obsolete_claim = claim_dispatch_event(
            cycle, state, identity="root", generation=0
        )
        self.assertEqual(missing.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(obsolete_claim.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(missing.cycle, cycle)
        self.assertEqual(obsolete_claim.cycle, cycle)

    def test_snapshot_restore_emission_finish_child_and_replay_as_one_history(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        emitted = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(emitted.code, DeadlineCode.ACCEPTED)
        receipt = next(
            entry for entry in emitted.cycle.dispatch_log if entry[0] == "emit"
        )
        self.assertEqual(receipt[7], "cpu-parent-child")

        captured = snapshot_dispatch_cycle(emitted.cycle)
        self.assertEqual(captured.code, DeadlineCode.ACCEPTED)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=emitted.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")

        stale = emit_child(
            restored.cycle, begun.token, state, owner="cpu",
            identity="stale-child", generation=1,
            effect_id="effect:stale-child:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, restored.cycle)

        renewed = active_dispatch_token(
            restored.cycle, identity="root", generation=1
        )
        self.assertIsNotNone(renewed)
        self.assertEqual(renewed.cycle_generation, 1)
        self.assertEqual(renewed.token_id, begun.token.token_id)

        root_finished = finish_dispatch(restored.cycle, renewed)
        self.assertEqual(root_finished.code, DeadlineCode.ACCEPTED)
        child_claimed = claim_dispatch_event(
            root_finished.cycle, state, identity="child", generation=1
        )
        self.assertEqual(child_claimed.code, DeadlineCode.ACCEPTED)
        child_started = begin_dispatch(
            child_claimed.cycle, identity="child", generation=1
        )
        self.assertEqual(child_started.code, DeadlineCode.ACCEPTED)
        child_finished = finish_dispatch(
            child_started.cycle, child_started.token
        )
        self.assertEqual(child_finished.code, DeadlineCode.ACCEPTED)

        replayed_snapshot = snapshot_dispatch_cycle(child_finished.cycle)
        self.assertEqual(replayed_snapshot.code, DeadlineCode.ACCEPTED)
        self.assertEqual(replayed_snapshot.snapshot.cycle, child_finished.cycle)
        self.assertEqual(
            sum(entry[0] == "emit" for entry in child_finished.cycle.dispatch_log),
            1,
        )
        self.assertEqual(
            sum(entry[0] == "restore" for entry in child_finished.cycle.dispatch_log),
            1,
        )
        self.assertEqual(
            sum(entry[0] == "renew" for entry in child_finished.cycle.dispatch_log),
            1,
        )

    def test_replay_rejects_wrong_parent_child_relation_receipt_identity(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)
        forged_log = tuple(
            (*entry[:7], "forged-relation", entry[8], entry[9], entry[10]) if entry[0] == "emit" else entry
            for entry in finished.cycle.dispatch_log
        )
        forged = replace(finished.cycle, dispatch_log=forged_log)
        rejected = claim_dispatch_event(
            forged, state, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: A_replay_ignores_recorded_relation_identity")
        self.assertIn("does not identify the unique applicable", rejected.detail)
        self.assertEqual(rejected.cycle, forged)

    def test_child_emission_outside_dispatch_or_with_forged_token_is_rejected(self):
        cycle, state = published_roots()
        forged = DispatchToken(
            99, 0, "root", 1, Fraction(10), 0,
            state.profile, state.profile_revision,
        )
        rejected = emit_child(
            cycle, forged, state, owner="cpu", identity="orphan",
            generation=1, effect_id="effect:orphan:1",
        )
        self.assertEqual(rejected.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(rejected.cycle, cycle)

    def test_dispatch_token_is_single_use_and_child_rejection_is_atomic(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        token = begun.token
        child = emit_child(
            begun.cycle, token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        duplicate = emit_child(
            child.cycle, token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertNotEqual(duplicate.code, DeadlineCode.ACCEPTED)
        self.assertEqual(duplicate.cycle, child.cycle)
        finished = finish_dispatch(child.cycle, token)
        self.assertEqual(finished.code, DeadlineCode.ACCEPTED)
        self.assertEqual(finished.cycle.active_tokens, (), "R2B-MUTATION: B_finish_retains_consumed_token")
        repeated_finish = finish_dispatch(finished.cycle, token)
        self.assertEqual(repeated_finish.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(repeated_finish.cycle, finished.cycle)
        stale = emit_child(
            finished.cycle, token, state, owner="cpu", identity="late-child",
            generation=1, effect_id="effect:late-child:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, finished.cycle)

    def test_snapshot_restore_preserves_dispatch_and_invalidates_old_token(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        old_token = begun.token
        captured = snapshot_dispatch_cycle(begun.cycle)
        self.assertEqual(captured.code, DeadlineCode.ACCEPTED)

        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=begun.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(
            restored.cycle.cycle_generation,
            captured.snapshot.cycle.cycle_generation + 1,
            "R2B-MUTATION: B_restore_does_not_advance_token_generation",
        )
        self.assertEqual(
            restored.cycle.restore_epoch,
            begun.cycle.restore_epoch + 1,
        )
        new_token = active_dispatch_token(
            restored.cycle, identity="root", generation=1
        )
        self.assertIsNotNone(new_token)
        self.assertNotEqual(old_token.cycle_generation, new_token.cycle_generation)

        stale = emit_child(
            restored.cycle, old_token, state, owner="cpu", identity="stale-child",
            generation=1, effect_id="effect:stale-child:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, restored.cycle)

        child = emit_child(
            restored.cycle, new_token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        self.assertEqual(child.cycle.parent_links, (("child", 1, "root", 1),))

    def test_multiple_snapshot_restores_renew_active_token_generations(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        first_snapshot = snapshot_dispatch_cycle(begun.cycle)
        first_restore = restore_dispatch_cycle(first_snapshot.snapshot, active_cycle=begun.cycle)
        self.assertEqual(first_restore.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        first_token = active_dispatch_token(
            first_restore.cycle, identity="root", generation=1
        )
        self.assertEqual(first_token.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")

        second_snapshot = snapshot_dispatch_cycle(first_restore.cycle)
        self.assertEqual(second_snapshot.code, DeadlineCode.ACCEPTED)
        second_restore = restore_dispatch_cycle(second_snapshot.snapshot, active_cycle=first_restore.cycle)
        self.assertEqual(second_restore.code, DeadlineCode.ACCEPTED)
        second_token = active_dispatch_token(
            second_restore.cycle, identity="root", generation=1
        )
        self.assertEqual(second_token.cycle_generation, 2)
        self.assertNotEqual(first_token, second_token)

        child = emit_child(
            second_restore.cycle, second_token, state, owner="cpu",
            identity="child", generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        finished = finish_dispatch(child.cycle, second_token)
        self.assertEqual(finished.code, DeadlineCode.ACCEPTED)

    def test_restore_of_older_snapshot_cannot_reuse_prior_restore_generation(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        old_snapshot = snapshot_dispatch_cycle(begun.cycle)
        self.assertEqual(old_snapshot.code, DeadlineCode.ACCEPTED)

        first_restore = restore_dispatch_cycle(old_snapshot.snapshot, active_cycle=begun.cycle)
        self.assertEqual(first_restore.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(first_restore.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        first_token = active_dispatch_token(
            first_restore.cycle, identity="root", generation=1
        )
        self.assertIsNotNone(first_token, "R2B-MUTATION: B_restore_does_not_advance_token_generation")

        newer_snapshot = snapshot_dispatch_cycle(first_restore.cycle)
        second_restore = restore_dispatch_cycle(newer_snapshot.snapshot, active_cycle=first_restore.cycle)
        self.assertEqual(second_restore.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(second_restore.cycle.cycle_generation, 2)
        self.assertEqual(second_restore.cycle.restore_epoch, 2)

        # Rolling back again from the older immutable snapshot must create a
        # fresh cut generation; it must not resurrect the first restore token.
        replayed_old = restore_dispatch_cycle(old_snapshot.snapshot, active_cycle=second_restore.cycle)
        self.assertEqual(replayed_old.code, DeadlineCode.ACCEPTED)
        self.assertEqual(replayed_old.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(replayed_old.cycle.restore_epoch, 3, "R2B-MUTATION: B_restore_reuses_snapshot_restore_epoch")
        stale = emit_child(
            replayed_old.cycle, first_token, state, owner="cpu",
            identity="stale-branch-child", generation=1,
            effect_id="effect:stale-branch-child:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, replayed_old.cycle)

    def test_restore_preserves_cancelled_terminal_deadline(self):
        state = machine()
        identity = "terminal-cancelled"
        deadline = Deadline(
            owner="cpu", identity=identity, generation=1,
            at_common=Fraction(10), effect_id="effect:terminal-cancelled:1",
            status=DeadlineStatus.CANCELLED,
        )
        created = new_dispatch_cycle(
            DeadlineBook(deadlines=(deadline,)), at_common=Fraction(10)
        )
        self.assertEqual(created.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            created.cycle.event_states,
            ((identity, 1, DispatchEventStatus.CANCELLED),),
        )

        captured = snapshot_dispatch_cycle(created.cycle)
        self.assertEqual(captured.code, DeadlineCode.ACCEPTED)
        restored = restore_dispatch_cycle(
            captured.snapshot, active_cycle=created.cycle
        )
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(
            restored.cycle.event_states,
            ((identity, 1, DispatchEventStatus.CANCELLED),),
            "R2B-MUTATION: B_restore_resurrects_cancelled_terminal_deadline",
        )
        self.assertEqual(restored.cycle.book.deadlines, (deadline,))

        claim = claim_dispatch_event(
            restored.cycle, state, identity=identity, generation=1
        )
        self.assertEqual(claim.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(claim.cycle, restored.cycle)

    def test_restore_does_not_reset_sequential_token_allocator(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, True), ("root-b", 1, 0, True))
        )
        first_claim = claim_dispatch_event(
            cycle, state, identity="root-a", generation=1
        )
        first_begin = begin_dispatch(
            first_claim.cycle, identity="root-a", generation=1
        )
        self.assertEqual(first_begin.token.token_id, 1)
        first_finish = finish_dispatch(first_begin.cycle, first_begin.token)
        self.assertEqual(first_finish.code, DeadlineCode.ACCEPTED)

        captured = snapshot_dispatch_cycle(first_finish.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=first_finish.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.next_token_id, 2, "R2B-MUTATION: B_restore_resets_sequential_token_allocator")

        second_claim = claim_dispatch_event(
            restored.cycle, state, identity="root-b", generation=1
        )
        second_begin = begin_dispatch(
            second_claim.cycle, identity="root-b", generation=1
        )
        self.assertEqual(second_begin.code, DeadlineCode.ACCEPTED)
        self.assertEqual(second_begin.token.token_id, 2, "R2B-MUTATION: B_restore_resets_sequential_token_allocator")
        self.assertEqual(second_begin.cycle.next_token_id, 3)

        # A forged post-restore receipt cannot recycle the already consumed ID.
        forged_log = list(second_begin.cycle.dispatch_log)
        begin_index = next(
            index for index, entry in enumerate(forged_log)
            if entry[0] == "begin" and entry[1] == "root-b"
        )
        begin_receipt = forged_log[begin_index]
        forged_log[begin_index] = (*begin_receipt[:5], 1, begin_receipt[6], begin_receipt[7], begin_receipt[8], begin_receipt[9], begin_receipt[10])
        forged_token = replace(second_begin.token, token_id=1)
        forged = replace(
            second_begin.cycle,
            active_tokens=(forged_token,),
            dispatch_log=tuple(forged_log),
        )
        rejected = snapshot_dispatch_cycle(forged)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("token", rejected.detail.lower())
        self.assertEqual(rejected.cycle, forged)

    def test_begin_dispatch_rejects_boolean_generation(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        rejected = begin_dispatch(
            claimed.cycle, identity="root", generation=True
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, claimed.cycle)
        self.assertIsNone(rejected.token)

    def test_replay_rejects_forged_nonsequential_token_identity(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        self.assertEqual(begun.code, DeadlineCode.ACCEPTED)

        forged_token = replace(begun.token, token_id=7)
        forged_log = list(begun.cycle.dispatch_log)
        begin_receipt = forged_log[1]
        forged_log[1] = (*begin_receipt[:5], 7, begin_receipt[6], begin_receipt[7], begin_receipt[8], begin_receipt[9], begin_receipt[10])
        forged = replace(
            begun.cycle,
            next_token_id=8,
            active_tokens=(forged_token,),
            dispatch_log=tuple(forged_log),
        )

        rejected = snapshot_dispatch_cycle(forged)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, forged)
        self.assertIn("token", rejected.detail.lower())

    def test_active_dispatch_token_rejects_float_instant(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        forged_token = replace(begun.token, at_common=10.0)
        forged_cycle = replace(
            begun.cycle, active_tokens=(forged_token,)
        )
        rejected = snapshot_dispatch_cycle(forged_cycle)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("active dispatch token descriptor", rejected.detail)

    def test_first_claim_rejects_reference_watermark_not_bound_to_initial_book(self):
        cycle, _state = published_roots()
        mismatched_state = machine(watermark=5)
        rejected = claim_dispatch_event(
            cycle, mismatched_state, identity="root", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, cycle)
        self.assertIsNone(rejected.cycle.authorization_state)

    def test_first_claim_rejects_non_reference_state_without_dereference(self):
        cycle, _state = published_roots()
        rejected = claim_dispatch_event(
            cycle, object(), identity="root", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, cycle)

    def test_authorization_state_watermark_is_bound_to_initial_publication(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        forged = replace(
            claimed.cycle,
            authorization_state=replace(
                state, watermark_common=Fraction(5)
            ),
        )
        rejected = begin_dispatch(
            forged, identity="root", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("authorization watermark differs", rejected.detail)

    def test_state_less_claim_history_is_rejected_even_when_state_is_supplied(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        forged = replace(begun.cycle, authorization_state=None)
        rejected = emit_child(
            forged, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("missing its authorization state", rejected.detail)
        self.assertEqual(rejected.cycle, forged)

    def test_state_less_claim_history_cannot_close_watermark_with_external_state(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        finished = finish_dispatch(begun.cycle, begun.token)
        self.assertEqual(finished.code, DeadlineCode.ACCEPTED)

        forged = replace(finished.cycle, authorization_state=None)
        rejected = finalize_dispatch_watermark(
            forged, state, target_common=Fraction(10)
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("missing its authorization state", rejected.detail)
        self.assertEqual(rejected.cycle, forged)
        self.assertIsNone(rejected.cycle.book.watermark_common)

    def test_state_less_transition_rejects_claim_history_without_authorization_state(self):
        cycle, state = published_roots()
        forged = replace(
            cycle,
            event_states=(("root", 1, DispatchEventStatus.CLAIMED),),
            dispatch_log=(
                ("claim", "root", 1, "", -1, 0, 0, "", "", "", None),
            ),
        )
        rejected = begin_dispatch(
            forged, identity="root", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("missing its authorization state", rejected.detail)

    def test_claim_receipt_must_match_cycle_restore_generation(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        forged = replace(
            claimed.cycle,
            dispatch_log=((
                "claim", "root", 1, "", -1, 0, 99, "", "", "", None,
            ),),
        )
        rejected = begin_dispatch(
            forged, identity="root", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("current generation", rejected.detail)

    def test_emit_child_revalidates_claim_authorization_with_reference_state(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, False), ("root-b", 1, 0, False))
        )
        forged = replace(
            cycle,
            event_states=(
                ("root-a", 1, DispatchEventStatus.CLAIMED),
                ("root-b", 1, DispatchEventStatus.PENDING),
            ),
            next_token_id=2,
            active_tokens=(
                DispatchToken(
                    1, 0, "root-a", 1, Fraction(10), 0,
                    state.profile, state.profile_revision,
                ),
            ),
            dispatch_log=(
                ("claim", "root-a", 1, "", -1, 0, 0, "", "", "", None),
                ("begin", "root-a", 1, "", -1, 1, 0, "", "", "", None),
            ),
            authorization_state=state,
        )
        result = emit_child(
            forged, forged.active_tokens[0], state, owner="cpu",
            identity="child", generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("claim receipt bypasses causal/profile ordering", result.detail)
        self.assertEqual(result.cycle, forged)

    def test_restore_renewal_batch_cannot_be_interleaved_with_dispatch(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, True), ("root-b", 1, 0, True))
        )
        claimed = claim_dispatch_event(
            cycle, state, identity="root-a", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root-a", generation=1
        )
        captured = snapshot_dispatch_cycle(begun.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=begun.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        renew = restored.cycle.dispatch_log[-1]
        marker_and_prefix = restored.cycle.dispatch_log[:-1]
        forged = replace(
            restored.cycle,
            next_token_id=3,
            active_tokens=restored.cycle.active_tokens + (
                DispatchToken(
                    2, 1, "root-b", 1, Fraction(10), 0,
                    state.profile, state.profile_revision, 1,
                ),
            ),
            event_states=(
                ("root-a", 1, DispatchEventStatus.DISPATCHING),
                ("root-b", 1, DispatchEventStatus.DISPATCHING),
            ),
            dispatch_log=marker_and_prefix + (
                ("claim", "root-b", 1, "", -1, 0, 1, "", "", "", None),
                ("begin", "root-b", 1, "", -1, 2, 1, "", "", "", None),
                renew,
            ),
        )
        rejected = snapshot_dispatch_cycle(forged)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT, "R2B-MUTATION: B_restore_allows_interleaved_dispatch")
        self.assertIn("restore receipt must renew all active tokens", rejected.detail)
        self.assertIsNone(rejected.snapshot)

    def test_restore_must_renew_every_active_token(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        captured = snapshot_dispatch_cycle(begun.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=begun.cycle)
        token = active_dispatch_token(
            restored.cycle, identity="root", generation=1
        )
        forged = replace(
            restored.cycle,
            dispatch_log=restored.cycle.dispatch_log[:-1],
        )
        rejected = finish_dispatch(forged, token)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, forged)

    def test_restore_advances_cycle_generation_without_active_tokens(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        finished = finish_dispatch(begun.cycle, begun.token)
        captured = snapshot_dispatch_cycle(finished.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=finished.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.dispatch_log[-1][0], "restore")

    def test_restore_renews_all_active_tokens_in_one_generation(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, True), ("root-b", 1, 0, True))
        )
        first_claim = claim_dispatch_event(
            cycle, state, identity="root-a", generation=1
        )
        first_begin = begin_dispatch(
            first_claim.cycle, identity="root-a", generation=1
        )
        second_claim = claim_dispatch_event(
            first_begin.cycle, state, identity="root-b", generation=1
        )
        second_begin = begin_dispatch(
            second_claim.cycle, identity="root-b", generation=1
        )
        captured = snapshot_dispatch_cycle(second_begin.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=second_begin.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(
            {token.cycle_generation for token in restored.cycle.active_tokens},
            {1},
            "R2B-MUTATION: B_restore_does_not_advance_token_generation",
        )
        current = restored.cycle
        for identity in ("root-a", "root-b"):
            token = active_dispatch_token(
                current, identity=identity, generation=1
            )
            finished = finish_dispatch(current, token)
            self.assertEqual(finished.code, DeadlineCode.ACCEPTED)
            current = finished.cycle

    def test_snapshot_after_child_emission_restores_ancestry_without_duplicate_child(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        captured = snapshot_dispatch_cycle(child.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=child.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED)
        self.assertEqual(restored.cycle.parent_links, (("child", 1, "root", 1),))
        token = active_dispatch_token(restored.cycle, identity="root", generation=1)
        duplicate = emit_child(
            restored.cycle, token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertNotEqual(duplicate.code, DeadlineCode.ACCEPTED)
        self.assertEqual(duplicate.cycle, restored.cycle)

    def test_child_emission_requires_profile_owned_relation(self):
        cycle, _ = published_roots()
        state = machine(dispatch_parent_child_relations=())
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        rejected = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, begun.cycle)
        self.assertEqual(rejected.diagnostic.operation, "emit_child")
        self.assertEqual(rejected.diagnostic.event_identity, "child")
        self.assertEqual(rejected.diagnostic.owner, "cpu")

    def test_emit_log_without_relation_receipt_is_indeterminate(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)
        forged_log = tuple(
            (*entry[:7], "", entry[8], entry[9], entry[10]) if entry[0] == "emit" else entry
            for entry in finished.cycle.dispatch_log
        )
        forged = replace(finished.cycle, dispatch_log=forged_log)
        rejected = claim_dispatch_event(forged, state, identity="child", generation=1)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, forged)

    def test_replay_rejects_multiple_applicable_parent_child_relations(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)

        duplicate_applicable = DispatchParentChildRelation(
            relation_id="cpu-parent-child-alias",
            profile=state.profile,
            profile_revision=state.profile_revision,
            scopes=frozenset({"deadline_watermark_group"}),
            parent_owners=frozenset({"cpu"}),
            child_owners=frozenset({"cpu"}),
        )
        ambiguous_state = replace(
            state,
            dispatch_parent_child_relations=(
                *state.dispatch_parent_child_relations,
                duplicate_applicable,
            ),
        )
        forged = replace(finished.cycle, authorization_state=ambiguous_state)
        rejected = claim_dispatch_event(
            forged, ambiguous_state, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: A_replay_accepts_multiple_applicable_parent_child_relations")
        self.assertIn("exactly one applicable", rejected.detail)
        self.assertEqual(rejected.cycle, forged)


    def test_replay_rejects_child_receipt_from_another_profile_revision(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        finished = finish_dispatch(child.cycle, begun.token)
        self.assertEqual(finished.code, DeadlineCode.ACCEPTED)

        next_revision = "candidate-r1-0.3.20"
        next_relation = replace(
            state.dispatch_parent_child_relations[0],
            profile_revision=next_revision,
        )
        changed_state = replace(
            state,
            profile_revision=next_revision,
            dispatch_parent_child_relations=(next_relation,),
        )
        forged = replace(finished.cycle, authorization_state=changed_state)
        rejected = snapshot_dispatch_cycle(forged)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: A_replay_ignores_recorded_profile_revision")
        self.assertIn("recorded emission binding", rejected.detail)
        self.assertIsNone(rejected.snapshot)
        self.assertEqual(rejected.cycle, forged)

    def test_replay_authenticates_parent_owner_and_relation_descriptor(self):
        state = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain(
                    "cpu", Fraction(1), progress_local=Fraction(0),
                    horizon_local=Fraction(100),
                ),
                ClockDomain(
                    "other", Fraction(1), progress_local=Fraction(0),
                    horizon_local=Fraction(100),
                ),
            ],
            expected_participants=("cpu", "other"),
            input_participants=(
                ("deadline_publish", frozenset({"cpu", "other"})),
                ("deadline_cancel", frozenset({"cpu", "other"})),
                ("deadline_replace", frozenset({"cpu", "other"})),
            ),
            profile_revision="candidate-r1-0.3.19",
            dispatch_parent_child_relations=(DispatchParentChildRelation(
                relation_id="other-parent-cpu-child",
                profile="SMS-NTSC-ABSTRACT",
                profile_revision="candidate-r1-0.3.19",
                scopes=frozenset({"deadline_watermark_group"}),
                parent_owners=frozenset({"other"}),
                child_owners=frozenset({"cpu"}),
            ),),
        )
        published = publish_deadline(
            DeadlineBook(max_microsteps=4), state, owner="other",
            identity="root", generation=1, at_common=Fraction(10),
            effect_id="effect:root:1",
        )
        self.assertEqual(published.code, DeadlineCode.ACCEPTED)
        created = new_dispatch_cycle(published.book, at_common=Fraction(10))
        self.assertEqual(created.code, DeadlineCode.ACCEPTED)

        claimed = claim_dispatch_event(
            created.cycle, state, identity="root", generation=1
        )
        self.assertEqual(claimed.code, DeadlineCode.ACCEPTED)
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        self.assertEqual(begun.code, DeadlineCode.ACCEPTED)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        finished = finish_dispatch(child.cycle, begun.token)
        self.assertEqual(finished.code, DeadlineCode.ACCEPTED)

        def change_root_owner(book):
            return replace(
                book,
                deadlines=tuple(
                    replace(item, owner="cpu")
                    if item.identity == "root" and item.generation == 1
                    else item
                    for item in book.deadlines
                ),
            )

        forged_parent_owner = replace(
            finished.cycle,
            initial_book=change_root_owner(finished.cycle.initial_book),
            book=change_root_owner(finished.cycle.book),
        )
        rejected = snapshot_dispatch_cycle(forged_parent_owner)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: A_replay_ignores_parent_owner_binding")
        self.assertIn("exactly one applicable", rejected.detail)
        self.assertIsNone(rejected.snapshot)
        self.assertEqual(rejected.cycle, forged_parent_owner)

        broadened_relation = replace(
            state.dispatch_parent_child_relations[0],
            parent_owners=frozenset({"other", "cpu"}),
        )
        broadened_state = replace(
            state, dispatch_parent_child_relations=(broadened_relation,)
        )
        forged_descriptor = replace(
            finished.cycle, authorization_state=broadened_state
        )
        descriptor_drift = snapshot_dispatch_cycle(forged_descriptor)
        self.assertEqual(descriptor_drift.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: A_replay_ignores_recorded_relation_shape")
        self.assertIn("recorded scope/owner binding", descriptor_drift.detail)
        self.assertIsNone(descriptor_drift.snapshot)
        self.assertEqual(descriptor_drift.cycle, forged_descriptor)

    def test_profile_scope_mismatch_is_indeterminate(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)
        incompatible = DispatchParentChildRelation(
            relation_id="cpu-parent-child",
            profile=state.profile,
            profile_revision=state.profile_revision,
            scopes=frozenset({"some_other_scope"}),
            parent_owners=frozenset({"cpu"}),
            child_owners=frozenset({"cpu"}),
        )
        changed_state = machine(dispatch_parent_child_relations=(incompatible,))
        forged = replace(finished.cycle, authorization_state=changed_state)
        rejected = claim_dispatch_event(forged, changed_state, identity="child", generation=1)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, forged)

    def test_invalid_profile_relation_descriptor_is_invalid_input(self):
        cycle, _ = published_roots()
        invalid_relation = DispatchParentChildRelation(
            relation_id="cpu-parent-child",
            profile="OTHER-PROFILE",
            profile_revision="candidate-r1-0.3.19",
            scopes=frozenset({"deadline_watermark_group"}),
            parent_owners=frozenset({"cpu"}),
            child_owners=frozenset({"cpu"}),
        )
        invalid_state = machine(dispatch_parent_child_relations=(invalid_relation,))
        rejected = claim_dispatch_event(cycle, invalid_state, identity="root", generation=1)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, cycle)

    def test_transitive_ancestry_requires_a_receipt_on_every_edge(self):
        cycle, state = published_roots()
        root_claim = claim_dispatch_event(cycle, state, identity="root", generation=1)
        root_begin = begin_dispatch(root_claim.cycle, identity="root", generation=1)
        child = emit_child(
            root_begin.cycle, root_begin.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        root_finish = finish_dispatch(child.cycle, root_begin.token)
        child_claim = claim_dispatch_event(root_finish.cycle, state, identity="child", generation=1)
        child_begin = begin_dispatch(child_claim.cycle, identity="child", generation=1)
        grandchild = emit_child(
            child_begin.cycle, child_begin.token, state, owner="cpu",
            identity="grandchild", generation=1, effect_id="effect:grandchild:1",
        )
        child_finish = finish_dispatch(grandchild.cycle, child_begin.token)
        accepted = claim_dispatch_event(child_finish.cycle, state, identity="grandchild", generation=1)
        self.assertEqual(accepted.code, DeadlineCode.ACCEPTED)

        forged_log = tuple(
            (*entry[:7], "", entry[8], entry[9], entry[10]) if entry[0] == "emit" and entry[1] == "child" else entry
            for entry in child_finish.cycle.dispatch_log
        )
        forged = replace(child_finish.cycle, dispatch_log=forged_log)
        rejected = claim_dispatch_event(forged, state, identity="grandchild", generation=1)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, forged)

    def test_commutative_ancestry_requires_matching_relation_receipt(self):
        cycle, state = published_roots(descriptors=(("root", 1, 0, True),))
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1", commutative=True,
        )
        forged_log = tuple(
            (*entry[:7], "forged-relation", entry[8], entry[9], entry[10]) if entry[0] == "emit" else entry
            for entry in child.cycle.dispatch_log
        )
        forged = replace(child.cycle, dispatch_log=forged_log)
        finished = finish_dispatch(forged, begun.token)
        rejected = claim_dispatch_event(finished.cycle, state, identity="child", generation=1)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: A_commutativity_bypasses_ancestry_authentication")
        self.assertEqual(rejected.cycle, finished.cycle)

    def test_dispatch_diagnostics_cover_unknown_target_and_blocked_watermark(self):
        cycle, state = published_roots()
        missing = begin_dispatch(cycle, identity="missing", generation=7)
        self.assertEqual(missing.code, DeadlineCode.STALE_IGNORED)
        diag = missing.diagnostic
        self.assertEqual(diag.at_common, Fraction(10))
        self.assertEqual(diag.operation, "begin_dispatch")
        self.assertEqual(diag.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(diag.owner_state.value, "Unknown")
        self.assertEqual(diag.event_identity, "missing")
        self.assertEqual(diag.event_generation, 7)

        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        blocked = finalize_dispatch_watermark(begun.cycle, state, target_common=Fraction(10))
        self.assertEqual(blocked.code, DeadlineCode.BLOCKED)
        diag = blocked.diagnostic
        self.assertEqual(diag.operation, "finalize_dispatch_watermark")
        self.assertEqual(diag.owner, "cpu")
        self.assertEqual(diag.owner_state.value, "Known")
        self.assertEqual(diag.event_identity, "root")
        self.assertEqual(diag.event_generation, 1)
        self.assertEqual(diag.token_id, begun.token.token_id)
        self.assertEqual(diag.cycle_generation, begun.token.cycle_generation)
        self.assertIn("finalize_dispatch_watermark", diag.presentation)

    def test_dispatch_diagnostics_capture_stale_token_and_invalid_child(self):
        cycle, state = published_roots()
        forged_token = DispatchToken(
            99, 0, "root", 1, Fraction(10), 0,
            state.profile, state.profile_revision,
        )
        stale = emit_child(
            cycle, forged_token, state, owner="cpu", identity="orphan",
            generation=1, effect_id="effect:orphan:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, cycle)
        self.assertEqual(stale.diagnostic.operation, "emit_child")
        self.assertEqual(stale.diagnostic.owner, "cpu")
        self.assertEqual(stale.diagnostic.event_identity, "orphan")
        self.assertEqual(stale.diagnostic.token_id, 99)

        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        invalid = emit_child(
            begun.cycle, begun.token, state, owner="", identity="bad",
            generation=1, effect_id="effect:bad:1",
        )
        self.assertEqual(invalid.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(invalid.cycle, begun.cycle)
        self.assertEqual(invalid.diagnostic.owner_state.value, "Unknown")
        self.assertEqual(invalid.diagnostic.event_identity, "bad")

    def test_watermark_cannot_close_with_active_dispatch_or_pending_child(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        active = finalize_dispatch_watermark(
            begun.cycle, state, target_common=Fraction(10)
        )
        self.assertEqual(active.code, DeadlineCode.BLOCKED)

        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)
        pending = finalize_dispatch_watermark(
            finished.cycle, state, target_common=Fraction(10)
        )
        self.assertEqual(pending.code, DeadlineCode.BLOCKED)
        self.assertIsNone(pending.cycle.book.watermark_common)


    def test_fabricated_emission_cannot_reclassify_an_initial_root_as_child(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, False), ("root-b", 1, 1, False))
        )
        forged = replace(
            cycle,
            authorization_state=state,
            root_events=(("root-a", 1),),
            parent_links=(("root-b", 1, "root-a", 1),),
            next_token_id=3,
            event_states=(
                ("root-a", 1, DispatchEventStatus.COMPLETED),
                ("root-b", 1, DispatchEventStatus.COMPLETED),
            ),
            dispatch_log=(
                ("claim", "root-a", 1, "", -1, 0, 0, "", "", "", None),
                ("begin", "root-a", 1, "", -1, 1, 0, "", "", "", None),
                ("emit", "root-b", 1, "root-a", 1, 1, 0, "cpu-parent-child", "SMS-NTSC-ABSTRACT", "candidate-r1-0.3.19", (("deadline_watermark_group",), ("cpu",), ("cpu",))),
                ("finish", "root-a", 1, "", -1, 1, 0, "", "", "", None),
                ("claim", "root-b", 1, "", -1, 0, 0, "", "", "", None),
                ("begin", "root-b", 1, "", -1, 2, 0, "", "", "", None),
                ("finish", "root-b", 1, "", -1, 2, 0, "", "", "", None),
            ),
        )
        result = finalize_dispatch_watermark(
            forged, state, target_common=Fraction(10)
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("root event descriptors do not match", result.detail)
        self.assertEqual(result.cycle, forged)
        self.assertIsNone(result.cycle.book.watermark_common)

    def test_fabricated_transition_log_cannot_bypass_claim_arbitration(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, False), ("root-b", 1, 0, False))
        )
        forged_log = (
            ("claim", "root-a", 1, "", -1, 0, 0, "", "", "", None),
            ("begin", "root-a", 1, "", -1, 1, 0, "", "", "", None),
            ("finish", "root-a", 1, "", -1, 1, 0, "", "", "", None),
            ("claim", "root-b", 1, "", -1, 0, 0, "", "", "", None),
            ("begin", "root-b", 1, "", -1, 2, 0, "", "", "", None),
            ("finish", "root-b", 1, "", -1, 2, 0, "", "", "", None),
        )
        forged = replace(
            cycle,
            authorization_state=state,
            next_token_id=3,
            event_states=(
                ("root-a", 1, DispatchEventStatus.COMPLETED),
                ("root-b", 1, DispatchEventStatus.COMPLETED),
            ),
            dispatch_log=forged_log,
        )
        result = finalize_dispatch_watermark(
            forged, state, target_common=Fraction(10)
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("claim receipt bypasses causal/profile ordering", result.detail)
        self.assertEqual(result.cycle, forged)
        self.assertIsNone(result.cycle.book.watermark_common)

    def test_snapshot_rejects_closed_watermark_with_unresolved_claim(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1,
        )
        self.assertEqual(claimed.code, DeadlineCode.ACCEPTED)
        forged_book = replace(
            claimed.cycle.book,
            deadlines=tuple(
                replace(item, status=DeadlineStatus.COMPLETED)
                for item in claimed.cycle.book.deadlines
            ),
            watermark_common=Fraction(10),
        )
        forged_cycle = replace(claimed.cycle, book=forged_book)
        result = snapshot_dispatch_cycle(forged_cycle)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT, "R2B-MUTATION: B_snapshot_accepts_closed_cycle_with_unresolved_claim")
        self.assertEqual(result.cycle, forged_cycle)
        self.assertIsNone(result.snapshot)

    def test_restore_rejects_forged_closed_cycle_without_replacing_active_cycle(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1,
        )
        forged_book = replace(
            claimed.cycle.book,
            deadlines=tuple(
                replace(item, status=DeadlineStatus.COMPLETED)
                for item in claimed.cycle.book.deadlines
            ),
            watermark_common=Fraction(10),
        )
        forged_cycle = replace(claimed.cycle, book=forged_book)
        result = restore_dispatch_cycle(
            DispatchSnapshot(forged_cycle), active_cycle=claimed.cycle,
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT, "R2B-MUTATION: B_restore_returns_forged_snapshot_cycle_on_validation_error")
        self.assertEqual(result.cycle, claimed.cycle, "R2B-MUTATION: B_restore_returns_forged_snapshot_cycle_on_validation_error")

    def test_restore_wrong_snapshot_type_preserves_active_cycle(self):
        cycle, _state = published_roots()
        result = restore_dispatch_cycle(object(), active_cycle=cycle)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT, "R2B-MUTATION: B_restore_discards_active_cycle_for_wrong_snapshot_type")
        self.assertEqual(result.cycle, cycle, "R2B-MUTATION: B_restore_discards_active_cycle_for_wrong_snapshot_type")

    def test_forged_completed_lifecycle_without_transition_receipts_is_rejected(self):
        cycle, state = published_roots()
        forged = replace(
            cycle,
            event_states=(("root", 1, DispatchEventStatus.COMPLETED),),
        )
        result = finalize_dispatch_watermark(
            forged, state, target_common=Fraction(10)
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.cycle, forged)
        self.assertIsNone(result.cycle.book.watermark_common)

    def test_forged_completion_cannot_close_independent_noncommutative_roots(self):
        cycle, state = published_roots(
            descriptors=(("root-a", 1, 0, False), ("root-b", 1, 0, False))
        )
        forged = replace(
            cycle,
            event_states=(
                ("root-a", 1, DispatchEventStatus.COMPLETED),
                ("root-b", 1, DispatchEventStatus.COMPLETED),
            ),
        )
        result = finalize_dispatch_watermark(
            forged, state, target_common=Fraction(10)
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.cycle, forged)
        self.assertIsNone(result.cycle.book.watermark_common)

    def test_snapshot_rejects_duplicate_parent_links_atomically(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        finished = finish_dispatch(child.cycle, begun.token)
        self.assertEqual(finished.code, DeadlineCode.ACCEPTED)
        self.assertEqual(len(finished.cycle.parent_links), 1)

        duplicate_link = finished.cycle.parent_links[0]
        forged = replace(
            finished.cycle,
            parent_links=finished.cycle.parent_links + (duplicate_link,),
        )
        rejected = snapshot_dispatch_cycle(forged)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT, "R2B-MUTATION: A_replay_accepts_duplicate_parent_links")
        self.assertIn("parent links do not match", rejected.detail)
        self.assertIsNone(rejected.snapshot)
        self.assertEqual(rejected.cycle, forged)

    def test_replay_rejects_emission_parent_identity_mismatch(self):
        cycle, state = published_roots(
            descriptors=(
                ("root", 1, 0, True),
                ("other", 1, 0, True),
            )
        )
        claimed_root = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun_root = begin_dispatch(
            claimed_root.cycle, identity="root", generation=1
        )
        claimed_other = claim_dispatch_event(
            begun_root.cycle, state, identity="other", generation=1
        )
        begun_other = begin_dispatch(
            claimed_other.cycle, identity="other", generation=1
        )
        child = emit_child(
            begun_other.cycle,
            begun_root.token,
            state,
            owner="cpu",
            identity="child",
            generation=1,
            effect_id="effect:child:1",
            commutative=True,
        )
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)

        forged_log = tuple(
            (*entry[:3], "other", 1, *entry[5:])
            if entry[0] == "emit"
            else entry
            for entry in child.cycle.dispatch_log
        )
        forged_links = tuple(
            ("child", 1, "other", 1) if link[0] == "child" else link
            for link in child.cycle.parent_links
        )
        forged = replace(
            child.cycle,
            dispatch_log=forged_log,
            parent_links=forged_links,
        )
        rejected = snapshot_dispatch_cycle(forged)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT, "R2B-MUTATION: A_replay_ignores_emission_parent_identity_binding")
        self.assertIn("matching active parent dispatch token", rejected.detail)
        self.assertIsNone(rejected.snapshot)
        self.assertEqual(rejected.cycle, forged)

    def test_parent_link_without_token_backed_emission_receipt_is_rejected(self):
        cycle, state = published_roots(
            descriptors=(("root", 1, 0, False), ("orphan", 1, 1, False))
        )
        forged = replace(
            cycle,
            root_events=(("root", 1),),
            parent_links=(("orphan", 1, "root", 1),),
        )
        result = claim_dispatch_event(
            forged, state, identity="root", generation=1
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.cycle, forged)

    def test_valid_transition_log_is_preserved_through_finalize(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        finished = finish_dispatch(begun.cycle, begun.token)
        self.assertEqual(
            tuple(item[0] for item in finished.cycle.dispatch_log),
            ("claim", "begin", "finish"),
        )
        closed = finalize_dispatch_watermark(
            finished.cycle, state, target_common=Fraction(10)
        )
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            tuple(item[0] for item in closed.cycle.dispatch_log),
            ("claim", "begin", "finish"),
        )


    def test_active_dispatch_token_rejects_boolean_cycle_generation(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        captured = snapshot_dispatch_cycle(begun.cycle)
        restored = restore_dispatch_cycle(captured.snapshot, active_cycle=begun.cycle)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertEqual(restored.cycle.cycle_generation, 1, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        token = active_dispatch_token(
            restored.cycle, identity="root", generation=1
        )
        self.assertIsNotNone(token, "R2B-MUTATION: B_restore_does_not_advance_token_generation")
        self.assertIsNone(active_dispatch_token(
            restored.cycle, identity="root", generation=True
        ))
        forged_token = replace(token, cycle_generation=True)
        forged_cycle = replace(
            restored.cycle, active_tokens=(forged_token,)
        )
        rejected = snapshot_dispatch_cycle(forged_cycle)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertIn("active dispatch token descriptor", rejected.detail)


    def test_finish_dispatch_rejects_boolean_aliased_token_fields(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        for forged in (
            replace(begun.token, cycle_generation=True),
            replace(begun.token, token_id=True),
        ):
            with self.subTest(forged=forged):
                result = finish_dispatch(begun.cycle, forged)
                self.assertEqual(result.code, DeadlineCode.STALE_IGNORED)
                self.assertEqual(result.cycle, begun.cycle)

    def test_emit_child_rejects_boolean_aliased_token_fields(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(
            cycle, state, identity="root", generation=1
        )
        begun = begin_dispatch(
            claimed.cycle, identity="root", generation=1
        )
        for forged in (
            replace(begun.token, cycle_generation=True),
            replace(begun.token, token_id=True),
        ):
            with self.subTest(forged=forged):
                result = emit_child(
                    begun.cycle, forged, state, owner="cpu", identity="child",
                    generation=1, effect_id="effect:child:1",
                )
                self.assertEqual(result.code, DeadlineCode.STALE_IGNORED)
                self.assertEqual(result.cycle, begun.cycle)



if __name__ == "__main__":
    unittest.main()
