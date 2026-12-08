"""R2-T07 UNKNOWN-order and explicit causal partial-order regressions."""
import unittest
from dataclasses import replace
from itertools import permutations
from fractions import Fraction

from causal_reference import CausalState, Device, SyncCode, Transition, synchronize

from chronos_reference import (
    ClockDomain, PhaseEvidenceBinding, PhaseRelation, make_state,
)
from deadline_reference import (
    Deadline, DeadlineBook, DeadlineCode, arbitrate_cancellations,
    cancel_deadline, close_watermark, publish_deadline,
)


def machine():
    return make_state(
        profile="SMS-NTSC-ABSTRACT",
        domains=(ClockDomain("cpu", Fraction(1), progress_local=Fraction(2), horizon_local=Fraction(100)),),
        expected_participants=("cpu",),
    )



def state(*devices):
    return CausalState(tuple(devices))


def device(name, *, progress=0, transitions=(), applied=()):
    return Device(name, Fraction(progress), tuple(transitions), tuple(applied))


class R2T07PartialOrderTests(unittest.TestCase):
    def phase_state(self):
        relation = PhaseRelation(
            relation_id="sms-deadline-order",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="R1-v0.3.21",
            scopes=frozenset({
                "deadline_watermark_group", "deadline_cancel_claim",
            }),
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2, 3}),
            precedes=frozenset({(1, 2), (1, 3), (2, 3)}),
        )
        bindings = tuple(
            PhaseEvidenceBinding(
                evidence_id=evidence,
                relation_id=relation.relation_id,
                profile=relation.profile,
                profile_revision=relation.profile_revision,
                scopes=relation.scopes,
                source="synthetic discriminating fixture",
                source_domain="cpu",
            )
            for evidence in ("deadline-a", "deadline-b", "cancel-before", "cancel-after")
        )
        base = machine()
        return make_state(
            profile=base.profile,
            domains=base.domains,
            expected_participants=base.expected_participants,
            profile_revision="R1-v0.3.21",
            phase_relations=(relation,),
            phase_evidence_bindings=bindings,
        )

    def test_unbound_phase_labels_cannot_be_used_as_causal_proof(self):
        book = DeadlineBook()
        rejected = publish_deadline(
            book, machine(), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), effect_id="effect:evt:1",
            phase_order=2, phase_evidence="capture-A",
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.book, book)


    def test_phase_registry_requires_nonempty_scopes_and_source_domains(self):
        base = machine()
        relation = PhaseRelation(
            relation_id="sms-phase-registry",
            profile=base.profile,
            profile_revision=base.profile_revision,
            scopes=frozenset({"deadline_watermark_group"}),
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2}),
            precedes=frozenset({(1, 2)}),
        )
        binding = PhaseEvidenceBinding(
            evidence_id="phase-evidence",
            relation_id=relation.relation_id,
            profile=base.profile,
            profile_revision=base.profile_revision,
            scopes=frozenset({"deadline_watermark_group"}),
            source="synthetic registry validation fixture",
            source_domain="cpu",
        )
        cases = (
            (
                replace(relation, scopes=frozenset()),
                None,
                "R2-MUTATION: phase relation scopes must be non-empty",
            ),
            (
                replace(relation, source_domains=frozenset()),
                None,
                "R2-MUTATION: phase relation source domains must be non-empty",
            ),
            (
                relation,
                replace(binding, scopes=frozenset()),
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
                state = make_state(
                    profile=base.profile,
                    domains=base.domains,
                    expected_participants=base.expected_participants,
                    profile_revision=base.profile_revision,
                    phase_relations=(invalid_relation,),
                    phase_evidence_bindings=(
                        () if invalid_binding is None else (invalid_binding,)
                    ),
                )
                result = publish_deadline(
                    DeadlineBook(), state, owner="cpu", identity="evt",
                    generation=1, at_common=Fraction(10),
                    effect_id="effect:evt:1", phase_order=1,
                    phase_evidence="phase-evidence",
                    phase_relation_id=relation.relation_id,
                )
                self.assertEqual(result.code, DeadlineCode.INVALID_INPUT, message)
                self.assertEqual(result.book, DeadlineBook())

    def test_phase_metadata_cannot_close_without_profile_registry(self):
        deadline = Deadline(
            owner="cpu", identity="unbound", generation=1,
            at_common=Fraction(10), effect_id="effect-unbound",
            phase_order=1, phase_evidence="orphan-evidence",
        )
        book = DeadlineBook(deadlines=(deadline,))
        result = close_watermark(book, Fraction(10))
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, book)

    def test_distinct_unbound_phase_labels_do_not_close_watermark(self):
        book = DeadlineBook()
        first = publish_deadline(
            book, machine(), owner="cpu", identity="a", generation=1,
            at_common=Fraction(10), effect_id="effect-a",
        )
        self.assertEqual(first.code, DeadlineCode.ACCEPTED)
        second = publish_deadline(
            first.book, machine(), owner="cpu", identity="b", generation=1,
            at_common=Fraction(10), effect_id="effect-b",
        )
        self.assertEqual(second.code, DeadlineCode.ACCEPTED)
        before = second.book

        closed = close_watermark(before, Fraction(10))
        self.assertEqual(closed.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(closed.book, before)
        self.assertIsNone(closed.book.watermark_common)
        self.assertEqual(closed.claimed, ())

    def test_profile_owned_phase_relation_orders_noncommutative_deadlines(self):
        state = self.phase_state()
        book = DeadlineBook()
        first = publish_deadline(
            book, state, owner="cpu", identity="a", generation=1,
            at_common=Fraction(10), effect_id="effect-a",
            phase_order=1, phase_evidence="deadline-a",
            phase_relation_id="sms-deadline-order",
        )
        self.assertEqual(first.code, DeadlineCode.ACCEPTED)
        second = publish_deadline(
            first.book, state, owner="cpu", identity="b", generation=1,
            at_common=Fraction(10), effect_id="effect-b",
            phase_order=2, phase_evidence="deadline-b",
            phase_relation_id="sms-deadline-order",
        )
        self.assertEqual(second.code, DeadlineCode.ACCEPTED)
        closed = close_watermark(second.book, Fraction(10), state)
        self.assertEqual(
            closed.code, DeadlineCode.ACCEPTED,
            "R2-MUTATION: profile-owned strict phase edge must order non-commutative deadlines",
        )
        self.assertEqual(
            closed.claimed, (("a", 1), ("b", 1)),
        )

    def test_cancellation_at_deadline_requires_profile_owned_relation(self):
        state = self.phase_state()
        published = publish_deadline(
            DeadlineBook(), state, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), effect_id="effect:evt:1",
            phase_order=2, phase_evidence="deadline-a",
            phase_relation_id="sms-deadline-order",
        )
        self.assertEqual(published.code, DeadlineCode.ACCEPTED)
        accepted = cancel_deadline(
            published.book, state, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), phase_order=1,
            phase_evidence="cancel-before",
            phase_relation_id="sms-deadline-order",
        )
        self.assertEqual(accepted.code, DeadlineCode.ACCEPTED)
        arbitrated = arbitrate_cancellations(accepted.book, state)
        self.assertEqual(arbitrated.code, DeadlineCode.ACCEPTED)
        self.assertEqual(arbitrated.book.deadlines[0].status.value, "Cancelled")

    def test_cancellation_after_deadline_phase_is_late(self):
        state = self.phase_state()
        published = publish_deadline(
            DeadlineBook(), state, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), effect_id="effect:evt:1",
            phase_order=2, phase_evidence="deadline-a",
            phase_relation_id="sms-deadline-order",
        )
        result = cancel_deadline(
            published.book, state, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), phase_order=3,
            phase_evidence="cancel-after",
            phase_relation_id="sms-deadline-order",
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, published.book)

    def test_phase_relation_scope_mismatch_is_indeterminate(self):
        state = self.phase_state()
        wrong_scope = replace(
            state,
            phase_relations=(
                replace(state.phase_relations[0], scopes=frozenset({"unrelated"})),
            ),
            phase_evidence_bindings=(),
        )
        result = publish_deadline(
            DeadlineBook(), wrong_scope, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), effect_id="effect:evt:1",
            phase_order=1, phase_evidence="not-bound",
            phase_relation_id="sms-deadline-order",
        )
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, DeadlineBook())

    def test_unknown_noncommutative_tie_never_closes_watermark_under_insertion_permutation(self):
        def attempt(order):
            book = DeadlineBook()
            for identity in order:
                result = publish_deadline(
                    book, machine(), owner="cpu", identity=identity,
                    generation=1, at_common=Fraction(10),
                    effect_id=f"effect:{identity}:1", commutative=False,
                )
                self.assertEqual(result.code, DeadlineCode.ACCEPTED)
                book = result.book
            before = book
            result = close_watermark(book, Fraction(10))
            self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
            self.assertEqual(result.book, before)
            self.assertIsNone(result.book.watermark_common)
            self.assertEqual(result.claimed, ())
            return tuple(sorted((item.identity, item.status) for item in result.book.deadlines))

        self.assertEqual(attempt(("a", "b")), attempt(("b", "a")))


    def test_all_120_permutations_of_five_commutative_events_are_equivalent(self):
        events = tuple(
            device(
                f"d{index}",
                transitions=(Transition(f"e{index}", Fraction(5), commutative=True),),
            )
            for index in range(5)
        )
        expected = tuple(f"e{index}" for index in range(5))
        for ordering in permutations(events):
            result = synchronize(
                state(*ordering),
                target_device="d0",
                at_common=Fraction(5),
                observes=("d1", "d2", "d3", "d4"),
            )
            self.assertEqual(result.code, SyncCode.SYNCHRONIZED)
            self.assertEqual(result.applied_order, expected)

    def test_all_120_permutations_of_five_noncommutative_unknown_events_stay_indeterminate(self):
        events = tuple(
            device(
                f"d{index}",
                transitions=(Transition(f"e{index}", Fraction(5)),),
            )
            for index in range(5)
        )
        for ordering in permutations(events):
            initial = state(*ordering)
            result = synchronize(
                initial,
                target_device="d0",
                at_common=Fraction(5),
                observes=("d1", "d2", "d3", "d4"),
            )
            self.assertEqual(result.code, SyncCode.INDETERMINATE)
            self.assertEqual(result.state, initial)
            self.assertEqual(result.applied_order, ())

    def test_all_120_permutations_preserve_five_event_explicit_dependency_order(self):
        events = tuple(
            device(
                f"d{index}",
                transitions=(Transition(
                    f"e{index}",
                    Fraction(5),
                    () if index == 0 else (f"e{index - 1}",),
                ),),
            )
            for index in range(5)
        )
        expected = ("e0", "e1", "e2", "e3", "e4")
        for ordering in permutations(events):
            result = synchronize(
                state(*ordering),
                target_device="d0",
                at_common=Fraction(5),
                observes=("d1", "d2", "d3", "d4"),
            )
            self.assertEqual(result.code, SyncCode.SYNCHRONIZED)
            self.assertEqual(result.applied_order, expected)


    def test_all_120_permutations_preserve_partial_order_with_commutative_siblings(self):
        events = (
            device("d0", transitions=(Transition("e0", Fraction(5)),)),
            device("d1", transitions=(Transition("e1", Fraction(5), ("e0",), True),)),
            device("d2", transitions=(Transition("e2", Fraction(5), ("e0",), True),)),
            device("d3", transitions=(Transition("e3", Fraction(5), ("e1", "e2")),)),
            device("d4", transitions=(Transition("e4", Fraction(5), ("e3",)),)),
        )
        expected = ("e0", "e1", "e2", "e3", "e4")
        for ordering in permutations(events):
            result = synchronize(
                state(*ordering),
                target_device="d0",
                at_common=Fraction(5),
                observes=("d1", "d2", "d3", "d4"),
            )
            self.assertEqual(result.code, SyncCode.SYNCHRONIZED)
            self.assertEqual(result.applied_order, expected)


if __name__ == "__main__":
    unittest.main(verbosity=2)
