"""R2-T07 UNKNOWN-order and explicit causal partial-order regressions."""
import unittest
from itertools import permutations
from fractions import Fraction

from causal_reference import CausalState, Device, SyncCode, Transition, synchronize

from chronos_reference import (
    ClockDomain, PhaseEvidenceBinding, PhaseRelation, ResultKind, advance, make_state,
)
from deadline_reference import (
    DeadlineBook, DeadlineCode, cancel_deadline, close_watermark,
    publish_deadline,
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
    def test_advance_rejects_phase_evidence_from_undeclared_source_domain(self):
        scopes = frozenset({"deadline_watermark_group"})
        relation = PhaseRelation(
            relation_id="capture-relation",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            scopes=scopes,
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2}),
            precedes=frozenset({(1, 2)}),
        )
        invalid_binding = PhaseEvidenceBinding(
            evidence_id="capture",
            relation_id=relation.relation_id,
            profile=relation.profile,
            profile_revision=relation.profile_revision,
            scopes=scopes,
            source="synthetic fixture",
            source_domain="vdp",
        )
        initial = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=(ClockDomain(
                "cpu", Fraction(1), progress_local=Fraction(2),
                horizon_local=Fraction(100),
            ),),
            expected_participants=("cpu",),
            profile_revision="candidate-r1-0.3.19",
            phase_relations=(relation,),
            phase_evidence_bindings=(invalid_binding,),
        )
        rejected = advance(initial, Fraction(5))
        self.assertEqual(rejected.result.kind, ResultKind.INVALID_INPUT)
        self.assertEqual(rejected.state, initial)

    def test_incompatible_profile_relations_do_not_create_precedence(self):
        scopes = frozenset({"deadline_watermark_group", "deadline_cancel_claim"})
        relation_a = PhaseRelation(
            relation_id="capture-relation-A",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            scopes=scopes,
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2}),
            precedes=frozenset({(1, 2)}),
        )
        relation_b = PhaseRelation(
            relation_id="capture-relation-B",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="candidate-r1-0.3.19",
            scopes=scopes,
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2}),
            precedes=frozenset({(1, 2)}),
        )
        bindings = (
            PhaseEvidenceBinding(
                evidence_id="capture-A", relation_id=relation_a.relation_id,
                profile=relation_a.profile,
                profile_revision=relation_a.profile_revision,
                scopes=scopes, source="synthetic fixture", source_domain="cpu",
            ),
            PhaseEvidenceBinding(
                evidence_id="capture-B", relation_id=relation_b.relation_id,
                profile=relation_b.profile,
                profile_revision=relation_b.profile_revision,
                scopes=scopes, source="synthetic fixture", source_domain="cpu",
            ),
        )
        profile_state = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=(ClockDomain(
                "cpu", Fraction(1), progress_local=Fraction(2),
                horizon_local=Fraction(100),
            ),),
            expected_participants=("cpu",),
            profile_revision="candidate-r1-0.3.19",
            phase_relations=(relation_a, relation_b),
            phase_evidence_bindings=bindings,
        )
        published = publish_deadline(
            DeadlineBook(), profile_state, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), effect_id="effect:evt:1",
            phase_order=2, phase_evidence="capture-A",
            phase_relation_id=relation_a.relation_id,
        )
        self.assertEqual(published.code, DeadlineCode.ACCEPTED)
        cancellation = cancel_deadline(
            published.book, profile_state, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), phase_order=1,
            phase_evidence="capture-B",
            phase_relation_id=relation_b.relation_id,
        )
        self.assertEqual(cancellation.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(cancellation.book, published.book)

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
