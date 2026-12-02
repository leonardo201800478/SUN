"""R2-T14 tests for parent-provenance dispatch and same-instant watermark closure."""
import unittest
from dataclasses import replace
from fractions import Fraction

from chronos_reference import (
    ClockDomain, DispatchParentChildRelation, PhaseEvidenceBinding,
    PhaseRelation, make_state,
)
from deadline_reference import DeadlineBook, DeadlineCode, DeadlineStatus, publish_deadline
from dispatch_cycle_reference import (
    DispatchEventStatus,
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
            phase_evidence_bindings=(), dispatch_parent_child_relations=None):
    """Build a one-domain abstract fixture with complete deadline input classes."""
    return make_state(
        profile="SMS-NTSC-ABSTRACT",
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
        profile_revision="candidate-r1-0.3.19",
        phase_relations=phase_relations,
        phase_evidence_bindings=phase_evidence_bindings,
        dispatch_parent_child_relations=(
            dispatch_parent_child_relations
            if dispatch_parent_child_relations is not None
            else (DispatchParentChildRelation(
                relation_id="cpu-parent-child",
                profile="SMS-NTSC-ABSTRACT",
                profile_revision="candidate-r1-0.3.19",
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
        self.assertEqual(len(child.cycle.parent_receipts), 1)
        self.assertEqual(len(child.cycle.issued_tokens), 1)
        self.assertEqual(child.cycle.parent_receipts[0].relation_id, "cpu-parent-child")
        self.assertEqual(child.cycle.parent_receipts[0].token_id, token.token_id)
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

    def test_child_emission_outside_dispatch_or_with_forged_token_is_rejected(self):
        cycle, state = published_roots()
        forged = DispatchToken(99, 0, "root", 1, Fraction(10), 0)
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
        stale = emit_child(
            finished.cycle, token, state, owner="cpu", identity="late-child",
            generation=1, effect_id="effect:late-child:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, finished.cycle)
        self.assertEqual(stale.diagnostic.operation, "emit_child")
        self.assertEqual(stale.diagnostic.token_id, token.token_id)
        self.assertEqual(stale.diagnostic.cycle_generation, token.cycle_generation)

    def test_snapshot_restore_preserves_dispatch_and_invalidates_old_token(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        old_token = begun.token
        captured = snapshot_dispatch_cycle(begun.cycle)
        self.assertEqual(captured.code, DeadlineCode.ACCEPTED)

        restored = restore_dispatch_cycle(captured.snapshot)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED)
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

    def test_snapshot_after_child_emission_restores_ancestry_without_duplicate_child(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        captured = snapshot_dispatch_cycle(child.cycle)
        restored = restore_dispatch_cycle(captured.snapshot)
        self.assertEqual(restored.code, DeadlineCode.ACCEPTED)
        self.assertEqual(restored.cycle.parent_links, (("child", 1, "root", 1),))
        self.assertEqual(len(restored.cycle.parent_receipts), 1)
        self.assertEqual(len(restored.cycle.issued_tokens), 2)
        token = active_dispatch_token(restored.cycle, identity="root", generation=1)
        duplicate = emit_child(
            restored.cycle, token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertNotEqual(duplicate.code, DeadlineCode.ACCEPTED)
        self.assertEqual(duplicate.cycle, restored.cycle)

    def test_child_emission_requires_profile_owned_protocol_declaration(self):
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
        self.assertEqual(rejected.diagnostic.owner, "cpu")
        self.assertEqual(rejected.diagnostic.event_identity, "child")
        self.assertEqual(rejected.diagnostic.token_id, begun.token.token_id)

    def test_ancestry_without_token_receipt_is_indeterminate(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        forged = replace(child.cycle, parent_receipts=())
        finished = finish_dispatch(forged, begun.token)
        rejected = claim_dispatch_event(
            finished.cycle, state, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, finished.cycle)
        self.assertEqual(rejected.diagnostic.operation, "claim_dispatch_event")
        self.assertEqual(rejected.diagnostic.event_identity, "child")
        self.assertEqual(rejected.diagnostic.event_generation, 1)
        self.assertEqual(rejected.diagnostic.owner, "cpu")
        self.assertEqual(rejected.diagnostic.causal_chain, (("root", 1), ("child", 1)))

    def test_transitive_ancestry_requires_a_receipt_for_every_edge(self):
        cycle, state = published_roots()
        root_claim = claim_dispatch_event(cycle, state, identity="root", generation=1)
        root_begin = begin_dispatch(root_claim.cycle, identity="root", generation=1)
        child = emit_child(
            root_begin.cycle, root_begin.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        root_finish = finish_dispatch(child.cycle, root_begin.token)
        child_claim = claim_dispatch_event(
            root_finish.cycle, state, identity="child", generation=1
        )
        self.assertEqual(child_claim.code, DeadlineCode.ACCEPTED)
        child_begin = begin_dispatch(child_claim.cycle, identity="child", generation=1)
        grandchild = emit_child(
            child_begin.cycle, child_begin.token, state, owner="cpu",
            identity="grandchild", generation=1, effect_id="effect:grandchild:1",
        )
        child_finish = finish_dispatch(grandchild.cycle, child_begin.token)

        accepted = claim_dispatch_event(
            child_finish.cycle, state, identity="grandchild", generation=1
        )
        self.assertEqual(accepted.code, DeadlineCode.ACCEPTED)

        # Keep only the grandchild->child receipt. The direct edge is valid,
        # but the root->child edge in the transitive chain is no longer proven.
        forged = replace(
            child_finish.cycle,
            parent_receipts=tuple(
                item for item in child_finish.cycle.parent_receipts
                if item.child_identity == "grandchild"
            ),
        )
        rejected = claim_dispatch_event(
            forged, state, identity="grandchild", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, forged)

    def test_commutative_ancestry_without_receipt_is_not_authenticated(self):
        cycle, state = published_roots(
            descriptors=(("root", 1, 0, True),)
        )
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1", commutative=True,
        )
        forged = replace(child.cycle, parent_receipts=())
        finished = finish_dispatch(forged, begun.token)
        rejected = claim_dispatch_event(
            finished.cycle, state, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, finished.cycle)

    def test_parent_receipt_without_issued_token_provenance_is_indeterminate(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)
        unbacked = replace(finished.cycle, issued_tokens=())
        rejected = claim_dispatch_event(
            unbacked, state, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, unbacked)
        self.assertEqual(
            rejected.diagnostic.causal_chain, (("root", 1), ("child", 1))
        )

    def test_existing_ancestry_without_profile_declaration_is_indeterminate(self):
        cycle, state = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        child = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        finished = finish_dispatch(child.cycle, begun.token)
        no_declaration = machine(dispatch_parent_child_relations=())
        rejected = claim_dispatch_event(
            finished.cycle, no_declaration, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, finished.cycle)
        self.assertEqual(rejected.diagnostic.causal_chain, (("root", 1), ("child", 1)))

    def test_existing_ancestry_with_incompatible_profile_scope_is_indeterminate(self):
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
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            scopes=frozenset({"some_other_scope"}),
            parent_owners=frozenset({"cpu"}),
            child_owners=frozenset({"cpu"}),
        )
        incompatible_state = machine(dispatch_parent_child_relations=(incompatible,))
        rejected = claim_dispatch_event(
            finished.cycle, incompatible_state, identity="child", generation=1
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, finished.cycle)

    def test_protocol_declaration_scope_mismatch_is_indeterminate(self):
        relation = DispatchParentChildRelation(
            relation_id="wrong-scope",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            scopes=frozenset({"some_other_scope"}),
            parent_owners=frozenset({"cpu"}),
            child_owners=frozenset({"cpu"}),
        )
        state = machine(dispatch_parent_child_relations=(relation,))
        cycle, _ = published_roots()
        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        rejected = emit_child(
            begun.cycle, begun.token, state, owner="cpu", identity="child",
            generation=1, effect_id="effect:child:1",
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.cycle, begun.cycle)

    def test_invalid_profile_protocol_declaration_is_invalid_input(self):
        relation = DispatchParentChildRelation(
            relation_id="wrong-profile",
            profile="OTHER-PROFILE",
            profile_revision="candidate-r1-0.3.19",
            scopes=frozenset({"deadline_watermark_group"}),
            parent_owners=frozenset({"cpu"}),
            child_owners=frozenset({"cpu"}),
        )
        state = machine(dispatch_parent_child_relations=(relation,))
        cycle, _ = published_roots()
        rejected = claim_dispatch_event(cycle, state, identity="root", generation=1)
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.cycle, cycle)
        self.assertEqual(rejected.diagnostic.code, DeadlineCode.INVALID_INPUT)

    def test_dispatch_diagnostic_fields_cover_missing_token_and_blocked_watermark(self):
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
        blocked = finalize_dispatch_watermark(
            begun.cycle, state, target_common=Fraction(10)
        )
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

    def test_dispatch_diagnostic_identifies_stale_token_and_invalid_child_descriptor(self):
        cycle, state = published_roots()
        forged = DispatchToken(99, 0, "root", 1, Fraction(10), 0)
        stale = emit_child(
            cycle, forged, state, owner="cpu", identity="orphan",
            generation=1, effect_id="effect:orphan:1",
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(stale.cycle, cycle)
        self.assertEqual(stale.diagnostic.operation, "emit_child")
        self.assertEqual(stale.diagnostic.owner, "cpu")
        self.assertEqual(stale.diagnostic.event_identity, "orphan")
        self.assertEqual(stale.diagnostic.token_id, 99)
        self.assertEqual(stale.diagnostic.cycle_generation, 0)

        claimed = claim_dispatch_event(cycle, state, identity="root", generation=1)
        begun = begin_dispatch(claimed.cycle, identity="root", generation=1)
        wrong_generation = replace(begun.token, cycle_generation=begun.token.cycle_generation + 1)
        generation_rejected = emit_child(
            begun.cycle, wrong_generation, state, owner="cpu", identity="wrong-generation",
            generation=1, effect_id="effect:wrong-generation:1",
        )
        self.assertEqual(generation_rejected.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(generation_rejected.cycle, begun.cycle)
        self.assertEqual(
            generation_rejected.diagnostic.cycle_generation,
            wrong_generation.cycle_generation,
        )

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


if __name__ == "__main__":
    unittest.main()
