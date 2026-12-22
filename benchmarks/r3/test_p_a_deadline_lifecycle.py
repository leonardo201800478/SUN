"""P-A deadline lifecycle differential tests against the R2 oracle."""
from __future__ import annotations

import sys
import unittest
from dataclasses import replace
from fractions import Fraction
from pathlib import Path

R2_REFERENCE_PATH = Path(__file__).resolve().parents[2] / "verification" / "r2_reference"
sys.path.insert(0, str(R2_REFERENCE_PATH))

from p_a_instruction_catchup import AObligation, AParticipant
from p_a_deadline_lifecycle import (
    ACancellation,
    ADeadline,
    ADeadlineBook,
    APhaseBasis,
    ADeadlineCode,
    ADeadlineContext,
    ADeadlineStatus,
    active_deadlines,
    arbitrate_cancellations,
    cancel_deadline,
    close_watermark,
    complete_deadline,
    dispatch_deadline,
    publish_deadline,
    replace_deadline,
    schedule_microstep,
)
from chronos_reference import (
    ClockDomain, Obligation, PhaseEvidenceBinding, PhaseRelation, make_state,
)
from trace_fixture_support import record_differential, record_property
from deadline_reference import (
    Cancellation as R2Cancellation,
    Deadline as R2Deadline,
    DeadlineBook as R2DeadlineBook,
    DeadlineCode as R2DeadlineCode,
    DeadlineStatus as R2DeadlineStatus,
    active_deadlines as r2_active_deadlines,
    arbitrate_cancellations as r2_arbitrate_cancellations,
    cancel_deadline as r2_cancel_deadline,
    close_watermark as r2_close_watermark,
    complete_deadline as r2_complete_deadline,
    dispatch_deadline as r2_dispatch_deadline,
    publish_deadline as r2_publish_deadline,
    replace_deadline as r2_replace_deadline,
    schedule_microstep as r2_schedule_microstep,
)


def to_r2_context(
    context: ADeadlineContext,
    book: ADeadlineBook | None = None,
    extra_phase_basis: APhaseBasis | None = None,
    extra_phase_order: int | None = None,
    extra_phase_evidence: str | None = None,
    extra_phase_owner: str | None = None,
):
    """Build a synthetic, profile-owned R2 phase registry for comparable fixtures."""
    state = make_state(
        profile="R3-P-A-DEADLINE-ABSTRACT",
        domains=tuple(
            ClockDomain(
                domain_id=item.name,
                local_to_common=item.units_per_common,
                common_offset=item.common_offset,
                progress_local=(item.progress - item.common_offset) / item.units_per_common,
                horizon_local=(item.safe_horizon - item.common_offset) / item.units_per_common,
            )
            for item in context.participants
        ),
        expected_participants=context.expected_participants,
        obligations=tuple(
            Obligation(
                obligation_id=item.identity,
                owner=item.owner,
                at_common=item.at_common,
                resolved=item.resolved,
                commutative=item.commutative,
            )
            for item in context.obligations
        ),
        watermark_common=context.watermark_common,
        input_participants=context.input_participants or None,
    )
    phase_orders = set()
    evidence_ids = set()
    if book is not None:
        for item in book.deadlines:
            if item.phase_basis is not None and item.phase_order is not None:
                phase_orders.add(item.phase_order)
                if item.phase_evidence is not None:
                    evidence_ids.add((f"{item.phase_evidence}:{item.owner}", item.owner))
        for item in book.pending_cancellations:
            if item.phase_basis is not None and item.phase_order is not None:
                phase_orders.add(item.phase_order)
                if item.phase_evidence is not None:
                    evidence_ids.add((f"{item.phase_evidence}:{item.owner}", item.owner))
    if extra_phase_basis is not None and extra_phase_order is not None:
        phase_orders.add(extra_phase_order)
        if extra_phase_evidence is not None and extra_phase_owner is not None:
            evidence_ids.add((f"{extra_phase_evidence}:{extra_phase_owner}", extra_phase_owner))
    if not phase_orders:
        return state
    relation_id = "r3-p-a-synthetic-profile-phase-relation"
    scopes = frozenset({"deadline_watermark_group", "deadline_cancel_claim"})
    relation = PhaseRelation(
        relation_id=relation_id,
        profile=state.profile,
        profile_revision=state.profile_revision,
        scopes=scopes,
        source_domains=frozenset(context.expected_participants),
        phases=frozenset(phase_orders),
        precedes=frozenset(
            (left, right)
            for left in phase_orders for right in phase_orders
            if left < right
        ),
    )
    bindings = tuple(
        PhaseEvidenceBinding(
            evidence_id=evidence_id,
            relation_id=relation_id,
            profile=state.profile,
            profile_revision=state.profile_revision,
            scopes=scopes,
            source="synthetic-r3-fixture",
            source_domain=source_domain,
        )
        for evidence_id, source_domain in sorted(evidence_ids)
    )
    return replace(
        state,
        phase_relations=(relation,),
        phase_evidence_bindings=bindings,
    )


def to_r2_book(book: ADeadlineBook) -> R2DeadlineBook:
    return R2DeadlineBook(
        deadlines=tuple(
            R2Deadline(
                owner=item.owner,
                identity=item.identity,
                generation=item.generation,
                at_common=item.at_common,
                effect_id=item.effect_id,
                commutative=item.commutative,
                phase_order=item.phase_order,
                phase_evidence=(
                    f"{item.phase_evidence}:{item.owner}"
                    if item.phase_basis is not None and item.phase_evidence is not None
                    else item.phase_evidence
                ),
                microstep=item.microstep,
                status=R2DeadlineStatus(item.status.value),
                phase_relation_id=(
                    "r3-p-a-synthetic-profile-phase-relation"
                    if item.phase_basis is not None else None
                ),
                phase_profile=(
                    "R3-P-A-DEADLINE-ABSTRACT"
                    if item.phase_basis is not None else None
                ),
                phase_profile_revision=(
                    "SMS-NTSC-ABSTRACT-R2-1"
                    if item.phase_basis is not None else None
                ),
            )
            for item in book.deadlines
        ),
        pending_cancellations=tuple(
            R2Cancellation(
                owner=item.owner,
                identity=item.identity,
                generation=item.generation,
                at_common=item.at_common,
                microstep_level=item.microstep_level,
                phase_order=item.phase_order,
                phase_evidence=(
                    f"{item.phase_evidence}:{item.owner}"
                    if item.phase_basis is not None and item.phase_evidence is not None
                    else item.phase_evidence
                ),
                phase_relation_id=(
                    "r3-p-a-synthetic-profile-phase-relation"
                    if item.phase_basis is not None else None
                ),
                phase_profile=(
                    "R3-P-A-DEADLINE-ABSTRACT"
                    if item.phase_basis is not None else None
                ),
                phase_profile_revision=(
                    "SMS-NTSC-ABSTRACT-R2-1"
                    if item.phase_basis is not None else None
                ),
            )
            for item in book.pending_cancellations
        ),
        watermark_common=book.watermark_common,
        max_microsteps=book.max_microsteps,
    )


def canonical_phase_evidence(item):
    """Project R2 owner-qualified registry IDs back to the source event label."""
    evidence = item.phase_evidence
    if getattr(item, "phase_relation_id", None) is not None and evidence is not None:
        suffix = f":{item.owner}"
        if evidence.endswith(suffix):
            evidence = evidence[:-len(suffix)]
    return evidence


def canonical_book(book):
    deadlines = tuple(sorted(
        (
            item.owner, item.identity, item.generation, item.at_common,
            item.effect_id, item.commutative, item.phase_order,
            canonical_phase_evidence(item), item.microstep, item.status.value,
        )
        for item in book.deadlines
    ))
    cancellations = tuple(sorted(
        (
            item.owner, item.identity, item.generation, item.at_common,
            item.microstep_level, item.phase_order, canonical_phase_evidence(item),
        )
        for item in book.pending_cancellations
    ))
    return deadlines, cancellations, book.watermark_common, book.max_microsteps


class PADeadlineLifecycleTests(unittest.TestCase):
    def setUp(self):
        self.context = ADeadlineContext(
            participants=(
                AParticipant("cpu", Fraction(0), Fraction(100)),
                AParticipant("vdp", Fraction(0), Fraction(100), Fraction(3, 2)),
            ),
            expected_participants=frozenset({"cpu", "vdp"}),
        )
        self.empty = ADeadlineBook()

    def compare(self, actual, expected):
        self.assertEqual(actual.code.value, expected.code.value)
        self.assertEqual(actual.claimed, expected.claimed)
        self.assertEqual(canonical_book(actual.book), canonical_book(expected.book))
        record_differential(
            self.id(),
            (actual.code.value, actual.claimed, canonical_book(actual.book)),
            (expected.code.value, expected.claimed, canonical_book(expected.book)),
        )

    def publish(self, book=None, context=None, **kwargs):
        book = self.empty if book is None else book
        context = self.context if context is None else context
        actual = publish_deadline(book, context, **kwargs)
        oracle_kwargs = {
            key: value for key, value in kwargs.items() if key != "phase_basis"
        }
        expected = r2_publish_deadline(
            to_r2_book(book),
            to_r2_context(
                context, book, kwargs.get("phase_basis"),
                kwargs.get("phase_order"), kwargs.get("phase_evidence"),
                kwargs.get("owner"),
            ),
            **(
                oracle_kwargs
                | ({
                    "phase_relation_id": "r3-p-a-synthetic-profile-phase-relation",
                    "phase_evidence": (
                        f"{kwargs.get('phase_evidence')}:{kwargs.get('owner')}"
                        if kwargs.get("phase_evidence") is not None else None
                    ),
                } if kwargs.get("phase_basis") is not None else {})
            ),
        )
        self.compare(actual, expected)
        return actual

    def simultaneous_book(self, count, relation, order):
        names = tuple(f"device-{index:02d}" for index in range(count))
        context = ADeadlineContext(
            participants=tuple(
                AParticipant(name, Fraction(0), Fraction(100))
                for name in names
            ),
            expected_participants=frozenset(names),
        )
        book = ADeadlineBook()
        for index in order:
            phase_order = index + 1 if relation == "phase_ordered" else None
            phase_evidence = "W06-profile-capture-v1" if phase_order is not None else None
            phase_basis = APhaseBasis(
                "synthetic-profile", "rev-1", "phase-coordinate", "phase-unit",
                1, 1, "synthetic-basis", "rev-1", "fixture-validation-record",
                "a" * 64,
            ) if phase_order is not None else None
            result = self.publish(
                book=book,
                context=context,
                owner=names[index],
                identity=f"event-{index:02d}",
                generation=0,
                at_common=Fraction(10),
                effect_id=f"effect-{index:02d}",
                commutative=relation == "commutative",
                phase_order=phase_order,
                phase_evidence=phase_evidence,
                phase_basis=phase_basis,
            )
            self.assertEqual(result.code, ADeadlineCode.ACCEPTED)
            book = result.book
        return book


    def test_publication_retroactivity_precedes_unbound_phase_relation_matches_r2(self):
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(5), Fraction(100)),),
            frozenset({"cpu"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="phase-late", generation=0,
            at_common=Fraction(4), effect_id="phase-late-effect",
            phase_order=1, phase_evidence="unregistered-phase",
        )
        self.assertEqual(result.code, ADeadlineCode.LATE_INPUT)

    def test_cancel_retroactivity_precedes_unbound_phase_relation_matches_r2(self):
        deadline = self.publish(
            owner="cpu", identity="cancel-phase-late", generation=0,
            at_common=Fraction(10), effect_id="cancel-phase-late-effect",
        ).book
        result = cancel_deadline(
            deadline, self.context, owner="cpu", identity="cancel-phase-late",
            generation=0, at_common=Fraction(0), phase_order=1,
            phase_evidence="unregistered-phase",
        )
        expected = r2_cancel_deadline(
            to_r2_book(deadline), to_r2_context(self.context, deadline),
            owner="cpu", identity="cancel-phase-late", generation=0,
            at_common=Fraction(0), phase_order=1,
            phase_evidence="unregistered-phase",
        )
        self.compare(result, expected)
        self.assertEqual(result.code, ADeadlineCode.LATE_INPUT)

    def test_cancel_at_deadline_microstep_numbers_are_not_profile_owned_order_matches_r2(self):
        deadline = self.publish(
            owner="cpu", identity="cancel-tie", generation=0,
            at_common=Fraction(10), effect_id="cancel-tie-effect",
            microstep=True, microstep_level=2,
        ).book
        for level in (1, 2, 3):
            with self.subTest(microstep_level=level):
                result = cancel_deadline(
                    deadline, self.context, owner="cpu", identity="cancel-tie",
                    generation=0, at_common=Fraction(10),
                    microstep_level=level,
                )
                expected = r2_cancel_deadline(
                    to_r2_book(deadline), to_r2_context(self.context, deadline),
                    owner="cpu", identity="cancel-tie", generation=0,
                    at_common=Fraction(10), microstep_level=level,
                )
                self.compare(result, expected)
                self.assertEqual(result.code, ADeadlineCode.INDETERMINATE)

    def test_owner_microstep_is_rejected_when_non_owner_has_reached_deadline_matches_r2(self):
        context = ADeadlineContext(
            (
                AParticipant("cpu", Fraction(5), Fraction(100)),
                AParticipant("vdp", Fraction(5), Fraction(100)),
            ),
            frozenset({"cpu", "vdp"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="owner-microstep",
            generation=0, at_common=Fraction(5),
            effect_id="owner-microstep-effect", microstep=True,
        )
        self.assertEqual(result.code, ADeadlineCode.LATE_INPUT)

    def test_generation_error_precedes_incomplete_participant_and_temporal_errors_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="generation-order", generation=1,
            at_common=Fraction(10), effect_id="generation-order-1",
        )
        incomplete = ADeadlineContext(
            (AParticipant("cpu", Fraction(0), Fraction(100)),),
            frozenset({"cpu", "vdp"}),
        )
        result = self.publish(
            book=first.book, context=incomplete, owner="cpu",
            identity="generation-order", generation=1,
            at_common=Fraction(10), effect_id="generation-order-2",
        )
        self.assertEqual(result.code, ADeadlineCode.INVALID_INPUT)

    def test_generation_error_precedes_invalid_participant_conversion_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="generation-conversion", generation=1,
            at_common=Fraction(10), effect_id="generation-conversion-1",
        )
        invalid = ADeadlineContext(
            (object(),),
            frozenset({"cpu"}),
        )
        actual = publish_deadline(
            first.book, invalid, owner="cpu",
            identity="generation-conversion", generation=1,
            at_common=Fraction(10), effect_id="generation-conversion-2",
        )
        invalid_state = make_state(
            profile="R3-P-A-DEADLINE-ABSTRACT",
            domains=(ClockDomain(
                "cpu", Fraction(0), progress_local=Fraction(0),
                horizon_local=Fraction(100),
            ),),
            expected_participants=("cpu",),
        )
        expected = r2_publish_deadline(
            to_r2_book(first.book), invalid_state,
            owner="cpu", identity="generation-conversion", generation=1,
            at_common=Fraction(10), effect_id="generation-conversion-2",
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)

    def test_duplicate_effect_identity_is_rejected_at_publication_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="effect-first", generation=0,
            at_common=Fraction(10), effect_id="effect-unique",
        )
        result = self.publish(
            book=first.book, owner="cpu", identity="effect-second",
            generation=0, at_common=Fraction(20), effect_id="effect-unique",
        )
        self.assertEqual(result.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, first.book)

    def test_duplicate_successor_effect_identity_is_rejected_atomically_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="effect-replace", generation=0,
            at_common=Fraction(10), effect_id="effect-original",
        )
        second = self.publish(
            book=first.book, owner="cpu", identity="effect-other",
            generation=0, at_common=Fraction(11), effect_id="effect-other",
        )
        result = replace_deadline(
            second.book, self.context, owner="cpu", identity="effect-replace",
            generation=0, cancel_at=Fraction(2), new_generation=1,
            new_at_common=Fraction(12), new_effect_id="effect-other",
        )
        expected = r2_replace_deadline(
            to_r2_book(second.book), to_r2_context(self.context, second.book),
            owner="cpu", identity="effect-replace", generation=0,
            cancel_at=Fraction(2), new_generation=1,
            new_at_common=Fraction(12), new_effect_id="effect-other",
        )
        self.compare(result, expected)
        self.assertEqual(result.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, second.book)


    def test_publish_input_class_empty_missing_or_owner_omitted_is_blocked_matches_r2(self):
        cases = (
            (("deadline_publish", frozenset()),),
            (("deadline_cancel", frozenset({"cpu"})),),
            (("deadline_publish", frozenset({"vdp"})),),
        )
        for declarations in cases:
            with self.subTest(declarations=declarations):
                context = replace(self.context, input_participants=declarations)
                result = self.publish(
                    context=context, owner="cpu", identity="class-publish",
                    generation=0, at_common=Fraction(10),
                    effect_id="class-publish-effect",
                )
                self.assertEqual(result.code, ADeadlineCode.BLOCKED)

    def test_cancel_input_class_empty_or_owner_omitted_is_blocked_matches_r2(self):
        initial = self.publish(
            owner="cpu", identity="class-cancel", generation=0,
            at_common=Fraction(10), effect_id="class-cancel-effect",
        ).book
        for declarations in (
            (("deadline_cancel", frozenset()),),
            (("deadline_cancel", frozenset({"vdp"})),),
            (("deadline_publish", frozenset({"cpu", "vdp"})),),
        ):
            with self.subTest(declarations=declarations):
                context = replace(self.context, input_participants=declarations)
                actual = cancel_deadline(
                    initial, context, owner="cpu", identity="class-cancel",
                    generation=0, at_common=Fraction(4),
                )
                expected = r2_cancel_deadline(
                    to_r2_book(initial), to_r2_context(context, initial),
                    owner="cpu", identity="class-cancel", generation=0,
                    at_common=Fraction(4),
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.BLOCKED)

    def test_replacement_uses_its_own_input_participant_class_matches_r2(self):
        initial = self.publish(
            owner="cpu", identity="class-replace", generation=0,
            at_common=Fraction(10), effect_id="class-replace-old",
        ).book
        context = replace(
            self.context,
            input_participants=(
                ("deadline_publish", frozenset({"cpu"})),
                ("deadline_cancel", frozenset({"cpu", "vdp"})),
                ("deadline_replace", frozenset({"cpu"})),
            ),
        )
        actual = replace_deadline(
            initial, context, owner="cpu", identity="class-replace",
            generation=0, cancel_at=Fraction(4), new_generation=1,
            new_at_common=Fraction(12), new_effect_id="class-replace-new",
        )
        expected = r2_replace_deadline(
            to_r2_book(initial), to_r2_context(context, initial),
            owner="cpu", identity="class-replace", generation=0,
            cancel_at=Fraction(4), new_generation=1,
            new_at_common=Fraction(12), new_effect_id="class-replace-new",
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)

    def test_replacement_blocks_when_its_own_input_class_is_missing_empty_or_incomplete_matches_r2(self):
        initial = self.publish(
            owner="cpu", identity="class-replace-block", generation=0,
            at_common=Fraction(10), effect_id="class-replace-block-old",
        ).book
        cases = (
            ((("deadline_publish", frozenset({"cpu", "vdp"})),), ADeadlineCode.BLOCKED),
            ((("deadline_replace", frozenset()),), ADeadlineCode.BLOCKED),
            ((("deadline_replace", frozenset({"vdp"})),), ADeadlineCode.BLOCKED),
            ((("deadline_replace", frozenset({"cpu", "vdp", "missing"})),), ADeadlineCode.INVALID_INPUT),
        )
        for declarations, expected_code in cases:
            with self.subTest(declarations=declarations):
                context = replace(self.context, input_participants=declarations)
                actual = replace_deadline(
                    initial, context, owner="cpu", identity="class-replace-block",
                    generation=0, cancel_at=Fraction(4), new_generation=1,
                    new_at_common=Fraction(12), new_effect_id="class-replace-block-new",
                )
                expected = r2_replace_deadline(
                    to_r2_book(initial), to_r2_context(context, initial),
                    owner="cpu", identity="class-replace-block", generation=0,
                    cancel_at=Fraction(4), new_generation=1,
                    new_at_common=Fraction(12), new_effect_id="class-replace-block-new",
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, expected_code)

    def test_malformed_replacement_input_participant_declaration_is_invalid(self):
        initial = self.publish(
            owner="cpu", identity="class-replace-malformed", generation=0,
            at_common=Fraction(10), effect_id="class-replace-malformed-old",
        ).book
        malformed = replace(
            self.context,
            input_participants=(("deadline_replace", ("cpu", "vdp")),),
        )
        actual = replace_deadline(
            initial, malformed, owner="cpu", identity="class-replace-malformed",
            generation=0, cancel_at=Fraction(4), new_generation=1,
            new_at_common=Fraction(12), new_effect_id="class-replace-malformed-new",
        )
        invalid_state = replace(
            to_r2_context(self.context, initial),
            input_participants=(("deadline_replace", ("cpu", "vdp")),),
        )
        expected = r2_replace_deadline(
            to_r2_book(initial), invalid_state,
            owner="cpu", identity="class-replace-malformed", generation=0,
            cancel_at=Fraction(4), new_generation=1,
            new_at_common=Fraction(12), new_effect_id="class-replace-malformed-new",
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)


    def test_owner_microstep_is_allowed_only_when_non_owner_is_strictly_behind_matches_r2(self):
        context = ADeadlineContext(
            (
                AParticipant("cpu", Fraction(5), Fraction(100)),
                AParticipant("vdp", Fraction(4), Fraction(100)),
            ),
            frozenset({"cpu", "vdp"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="owner-microstep-behind",
            generation=0, at_common=Fraction(5),
            effect_id="owner-microstep-behind-effect", microstep=True,
        )
        self.assertEqual(result.code, ADeadlineCode.ACCEPTED)

    def test_publication_and_cancellation_block_without_complete_machine_participants_matches_r2(self):
        incomplete = ADeadlineContext(
            (AParticipant("vdp", Fraction(0), Fraction(100)),),
            frozenset({"cpu", "vdp"}),
        )
        publication = self.publish(
            context=incomplete, owner="cpu", identity="incomplete-publish",
            generation=0, at_common=Fraction(10),
            effect_id="incomplete-publish-effect",
        )
        self.assertEqual(publication.code, ADeadlineCode.BLOCKED)
        initial = self.publish(
            owner="cpu", identity="incomplete-cancel", generation=0,
            at_common=Fraction(10), effect_id="incomplete-cancel-effect",
        ).book
        actual = cancel_deadline(
            initial, incomplete, owner="cpu", identity="incomplete-cancel",
            generation=0, at_common=Fraction(4),
        )
        expected = r2_cancel_deadline(
            to_r2_book(initial), to_r2_context(incomplete, initial),
            owner="cpu", identity="incomplete-cancel", generation=0,
            at_common=Fraction(4),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.BLOCKED)
        self.assertEqual(actual.book, initial)

    def test_preconstructed_duplicate_effect_identity_is_rejected_without_mutation_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="effect-book-a", generation=0,
            at_common=Fraction(10), effect_id="effect-book-duplicate",
        )
        duplicate = replace(
            first.book.deadlines[0],
            identity="effect-book-b",
        )
        malformed = replace(
            first.book,
            deadlines=first.book.deadlines + (duplicate,),
        )
        actual = publish_deadline(
            malformed, self.context, owner="cpu",
            identity="effect-book-next", generation=0,
            at_common=Fraction(20), effect_id="effect-book-next-id",
        )
        expected = r2_publish_deadline(
            to_r2_book(malformed), to_r2_context(self.context, malformed),
            owner="cpu", identity="effect-book-next", generation=0,
            at_common=Fraction(20), effect_id="effect-book-next-id",
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(actual.book, malformed)


    def test_schedule_microstep_increments_child_and_matches_r2(self):
        actual = schedule_microstep(
            self.empty, owner="cpu", identity="microstep-child",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-child-effect", current_microstep=0,
        )
        expected = r2_schedule_microstep(
            to_r2_book(self.empty), owner="cpu", identity="microstep-child",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-child-effect", current_microstep=0,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(actual.book.deadlines[0].microstep, 1)

    def test_schedule_microstep_preserves_earlier_closed_watermark_and_matches_r2(self):
        book = replace(self.empty, watermark_common=Fraction(4))
        actual = schedule_microstep(
            book, owner="cpu", identity="microstep-after-watermark",
            generation=0, at_common=Fraction(5),
            effect_id="microstep-after-watermark-effect", current_microstep=0,
        )
        expected = r2_schedule_microstep(
            to_r2_book(book), owner="cpu", identity="microstep-after-watermark",
            generation=0, at_common=Fraction(5),
            effect_id="microstep-after-watermark-effect", current_microstep=0,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(actual.book.watermark_common, Fraction(4))

    def test_schedule_microstep_at_closed_watermark_is_late_and_atomic_matches_r2(self):
        book = replace(self.empty, watermark_common=Fraction(5))
        actual = schedule_microstep(
            book, owner="cpu", identity="microstep-at-watermark",
            generation=0, at_common=Fraction(5),
            effect_id="microstep-at-watermark-effect", current_microstep=0,
        )
        expected = r2_schedule_microstep(
            to_r2_book(book), owner="cpu", identity="microstep-at-watermark",
            generation=0, at_common=Fraction(5),
            effect_id="microstep-at-watermark-effect", current_microstep=0,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)
        self.assertEqual(actual.book, book)

    def test_schedule_microstep_limit_is_explicit_and_non_mutating_matches_r2(self):
        book = replace(self.empty, max_microsteps=1)
        actual = schedule_microstep(
            book, owner="cpu", identity="microstep-limit",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-limit-effect", current_microstep=1,
        )
        expected = r2_schedule_microstep(
            to_r2_book(book), owner="cpu", identity="microstep-limit",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-limit-effect", current_microstep=1,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.RESOURCE_EXHAUSTED)
        self.assertEqual(actual.book, book)

    def test_schedule_microstep_rejects_out_of_order_child_without_mutation_matches_r2(self):
        parent = self.publish(
            owner="cpu", identity="microstep-existing", generation=0,
            at_common=Fraction(10), effect_id="microstep-existing-effect",
            microstep=True, microstep_level=2,
        ).book
        actual = schedule_microstep(
            parent, owner="cpu", identity="microstep-out-of-order",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-out-of-order-effect", current_microstep=0,
        )
        expected = r2_schedule_microstep(
            to_r2_book(parent), owner="cpu", identity="microstep-out-of-order",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-out-of-order-effect", current_microstep=0,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(actual.book, parent)


    def test_schedule_microstep_invalid_descriptors_are_rejected_without_mutation_matches_r2(self):
        for overrides in (
            {"current_microstep": True},
            {"current_microstep": -1},
            {"at_common": 1.5},
            {"effect_id": ""},
        ):
            with self.subTest(overrides=overrides):
                arguments = {
                    "owner": "cpu", "identity": "microstep-invalid",
                    "generation": 0, "at_common": Fraction(10),
                    "effect_id": "microstep-invalid-effect",
                    "current_microstep": 0,
                }
                arguments.update(overrides)
                actual = schedule_microstep(self.empty, **arguments)
                expected = r2_schedule_microstep(
                    to_r2_book(self.empty), **arguments
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
                self.assertEqual(actual.book, self.empty)

    def test_schedule_microstep_chain_zero_one_two_then_rejects_over_limit_matches_r2(self):
        pa_book = ADeadlineBook(max_microsteps=2)
        r2_book = to_r2_book(pa_book)

        for current_microstep, expected_child in ((0, 1), (1, 2)):
            with self.subTest(current_microstep=current_microstep):
                actual = schedule_microstep(
                    pa_book, owner="cpu",
                    identity=f"microstep-chain-r2-{expected_child}",
                    generation=0, at_common=Fraction(10),
                    effect_id=f"microstep-chain-r2-effect-{expected_child}",
                    current_microstep=current_microstep,
                )
                expected = r2_schedule_microstep(
                    r2_book, owner="cpu",
                    identity=f"microstep-chain-r2-{expected_child}",
                    generation=0, at_common=Fraction(10),
                    effect_id=f"microstep-chain-r2-effect-{expected_child}",
                    current_microstep=current_microstep,
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
                self.assertEqual(actual.book.deadlines[-1].microstep, expected_child)
                pa_book = actual.book
                r2_book = expected.book

        pa_before = pa_book
        r2_before = r2_book
        actual = schedule_microstep(
            pa_book, owner="cpu", identity="microstep-chain-r2-3",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-chain-r2-effect-3", current_microstep=2,
        )
        expected = r2_schedule_microstep(
            r2_book, owner="cpu", identity="microstep-chain-r2-3",
            generation=0, at_common=Fraction(10),
            effect_id="microstep-chain-r2-effect-3", current_microstep=2,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.RESOURCE_EXHAUSTED)
        self.assertIs(actual.book, pa_before)
        self.assertIs(expected.book, r2_before)
        self.assertEqual(actual.book, pa_before)
        self.assertEqual(expected.book, r2_before)


    def test_future_publication_is_owned_and_exact(self):
        result = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        self.assertEqual(result.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(result.book.deadlines[0].status, ADeadlineStatus.SCHEDULED)

    def test_publication_before_owner_progress_is_late(self):
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(5), Fraction(20)),),
            frozenset({"cpu"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="irq", generation=0,
            at_common=Fraction(4), effect_id="irq-line",
        )
        self.assertEqual(result.code, ADeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, self.empty)

    def test_invalid_owner_precedes_retrograde_time_classification_matches_r2(self):
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(10), Fraction(100)),),
            frozenset({"cpu"}),
        )
        result = self.publish(
            context=context, owner="", identity="invalid-owner-retrograde",
            generation=0, at_common=Fraction(0), effect_id="effect",
        )
        self.assertEqual(result.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, self.empty)

    def test_publication_at_owner_progress_requires_microstep(self):
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(5), Fraction(20)),),
            frozenset({"cpu"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="irq", generation=0,
            at_common=Fraction(5), effect_id="irq-line",
        )
        self.assertEqual(result.code, ADeadlineCode.INDETERMINATE)

    def test_publication_at_owner_progress_accepts_explicit_microstep(self):
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(5), Fraction(20)),),
            frozenset({"cpu"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="irq", generation=0,
            at_common=Fraction(5), effect_id="irq-line",
            microstep=True, microstep_level=2,
        )
        self.assertEqual(result.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(result.book.deadlines[0].microstep, 2)

    def test_publication_at_closed_watermark_is_late(self):
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(0), Fraction(20)),),
            frozenset({"cpu"}), watermark_common=Fraction(10),
        )
        book = ADeadlineBook(watermark_common=Fraction(10))
        result = self.publish(
            book=book, context=context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10), effect_id="irq-line",
            microstep=True,
        )
        self.assertEqual(result.code, ADeadlineCode.LATE_INPUT)

    def test_close_watermark_rejects_scheduled_deadline_at_or_behind_existing_watermark_matches_r2(self):
        for label, deadline in (
            ("equal", Fraction(5)),
            ("retrograde", Fraction(4)),
        ):
            with self.subTest(boundary=label):
                identity = f"w05-closed-existing-{label}"
                book = ADeadlineBook(
                    deadlines=(
                        ADeadline(
                            "cpu", identity, 1, deadline, f"effect:{identity}",
                            status=ADeadlineStatus.SCHEDULED,
                        ),
                    ),
                    watermark_common=Fraction(5),
                )
                actual = close_watermark(book, Fraction(6))
                expected = r2_close_watermark(
                    to_r2_book(book), Fraction(6)
                )
                self.compare(actual, expected)
                record_property(
                    f"{self.id()}:{label}", "close_watermark",
                    (actual.code.value, actual.claimed, canonical_book(actual.book)),
                    (expected.code.value, expected.claimed, canonical_book(expected.book)),
                )
                self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
                self.assertEqual(actual.book, book)
                self.assertEqual(actual.claimed, ())

    def test_scheduled_watermark_invariant_matches_r2_for_all_comparable_operations(self):
        names = frozenset({"cpu", "vdp"})
        for boundary, deadline_time in (
            ("equal", Fraction(5)),
            ("retrograde", Fraction(4)),
        ):
            with self.subTest(boundary=boundary):
                context = ADeadlineContext(
                    participants=(
                        AParticipant("cpu", Fraction(0), Fraction(100)),
                        AParticipant("vdp", Fraction(0), Fraction(100)),
                    ),
                    expected_participants=names,
                    watermark_common=Fraction(5),
                )
                identity = f"w05-all-operations-{boundary}"
                book = ADeadlineBook(
                    deadlines=(
                        ADeadline(
                            "cpu", identity, 1, deadline_time, "effect:old",
                            status=ADeadlineStatus.SCHEDULED,
                        ),
                    ),
                    watermark_common=Fraction(5),
                )
                r2_book = to_r2_book(book)
                r2_context = to_r2_context(context, book)
                operations = (
                    ("publish", lambda: publish_deadline(
                        book, context, owner="cpu", identity="new", generation=1,
                        at_common=Fraction(10), effect_id="effect:new",
                    ), lambda: r2_publish_deadline(
                        r2_book, r2_context, owner="cpu", identity="new", generation=1,
                        at_common=Fraction(10), effect_id="effect:new",
                    )),
                    ("cancel", lambda: cancel_deadline(
                        book, context, owner="cpu", identity=identity, generation=1,
                        at_common=Fraction(6),
                    ), lambda: r2_cancel_deadline(
                        r2_book, r2_context, owner="cpu", identity=identity,
                        generation=1, at_common=Fraction(6),
                    )),
                    ("arbitrate", lambda: arbitrate_cancellations(book),
                     lambda: r2_arbitrate_cancellations(r2_book)),
                    ("close_watermark", lambda: close_watermark(book, Fraction(6)),
                     lambda: r2_close_watermark(r2_book, Fraction(6))),
                    ("dispatch", lambda: dispatch_deadline(
                        book, identity=identity, generation=1,
                    ), lambda: r2_dispatch_deadline(
                        r2_book, identity=identity, generation=1,
                    )),
                    ("complete", lambda: complete_deadline(
                        book, identity=identity, generation=1,
                    ), lambda: r2_complete_deadline(
                        r2_book, identity=identity, generation=1,
                    )),
                    ("replace", lambda: replace_deadline(
                        book, context, owner="cpu", identity=identity, generation=1,
                        cancel_at=Fraction(6), new_generation=2,
                        new_at_common=Fraction(7), new_effect_id="effect:new",
                    ), lambda: r2_replace_deadline(
                        r2_book, r2_context, owner="cpu", identity=identity,
                        generation=1, cancel_at=Fraction(6), new_generation=2,
                        new_at_common=Fraction(7), new_effect_id="effect:new",
                    )),
                )
                for operation, actual_call, expected_call in operations:
                    with self.subTest(operation=operation):
                        actual, expected = actual_call(), expected_call()
                        self.compare(actual, expected)
                        record_property(
                            f"{self.id()}:{boundary}", operation,
                            (actual.code.value, actual.claimed, canonical_book(actual.book)),
                            (expected.code.value, expected.claimed, canonical_book(expected.book)),
                        )
                        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
                        self.assertEqual(actual.book, book)
                        self.assertEqual(actual.claimed, ())
                        self.assertEqual(expected.book, r2_book)
                        self.assertEqual(expected.claimed, ())

    def test_processed_watermark_invariant_matches_r2_for_dispatch_and_completion(self):
        names = frozenset({"cpu", "vdp"})
        for status in (
            ADeadlineStatus.CLAIMED,
            ADeadlineStatus.DISPATCHED,
            ADeadlineStatus.COMPLETED,
            ADeadlineStatus.FAILED,
        ):
            for watermark in (None, Fraction(9)):
                with self.subTest(status=status, watermark=watermark):
                    identity = "w05-processed-watermark"
                    book = ADeadlineBook(
                        deadlines=(
                            ADeadline(
                                "cpu", identity, 1, Fraction(10), "effect",
                                status=status,
                            ),
                        ),
                        watermark_common=watermark,
                    )
                    context = ADeadlineContext(
                        participants=(
                            AParticipant("cpu", Fraction(0), Fraction(100)),
                            AParticipant("vdp", Fraction(0), Fraction(100)),
                        ),
                        expected_participants=names,
                        watermark_common=watermark,
                    )
                    r2_book = to_r2_book(book)
                    for operation, actual, expected in (
                        (
                            "dispatch",
                            dispatch_deadline(book, identity=identity, generation=1),
                            r2_dispatch_deadline(r2_book, identity=identity, generation=1),
                        ),
                        (
                            "complete",
                            complete_deadline(book, identity=identity, generation=1),
                            r2_complete_deadline(r2_book, identity=identity, generation=1),
                        ),
                    ):
                        with self.subTest(operation=operation):
                            self.compare(actual, expected)
                            record_property(
                                f"{self.id()}:{status.value}:{watermark}", operation,
                                (actual.code.value, actual.claimed, canonical_book(actual.book)),
                                (expected.code.value, expected.claimed, canonical_book(expected.book)),
                            )
                            self.assertEqual(
                                actual.code, ADeadlineCode.INVARIANT_VIOLATION
                            )
                            self.assertEqual(actual.book, book)
                            self.assertEqual(actual.claimed, ())

    def test_replacement_rolls_back_when_successor_is_at_closed_watermark_matches_r2(self):
        names = frozenset({"cpu", "vdp"})
        context = ADeadlineContext(
            participants=(
                AParticipant("cpu", Fraction(0), Fraction(100)),
                AParticipant("vdp", Fraction(0), Fraction(100)),
            ),
            expected_participants=names,
            watermark_common=Fraction(5),
        )
        identity = "w05-replacement-publish-at-watermark"
        book = ADeadlineBook(
            deadlines=(
                ADeadline(
                    "cpu", identity, 1, Fraction(10), "effect:old",
                    status=ADeadlineStatus.SCHEDULED,
                ),
            ),
            watermark_common=Fraction(5),
        )
        actual = replace_deadline(
            book, context, owner="cpu", identity=identity, generation=1,
            cancel_at=Fraction(6), new_generation=2, new_at_common=Fraction(5),
            new_effect_id="effect:new",
        )
        expected = r2_replace_deadline(
            to_r2_book(book), to_r2_context(context, book), owner="cpu",
            identity=identity, generation=1, cancel_at=Fraction(6),
            new_generation=2, new_at_common=Fraction(5),
            new_effect_id="effect:new",
        )
        self.compare(actual, expected)
        record_property(
            self.id(), "replacement-publish-at-watermark",
            (actual.code.value, actual.claimed, canonical_book(actual.book)),
            (expected.code.value, expected.claimed, canonical_book(expected.book)),
        )
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)
        self.assertEqual(actual.book, book)
        self.assertEqual(actual.claimed, ())

    def test_duplicate_generation_is_invalid_without_mutation(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        result = self.publish(
            book=first.book, owner="cpu", identity="irq", generation=0,
            at_common=Fraction(20), effect_id="irq-line-new",
        )
        self.assertEqual(result.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, first.book)

    def test_preconstructed_older_active_generation_rejected_on_close_and_dispatch_matches_r2(self):
        cases = (
            ("scheduled", ADeadlineStatus.SCHEDULED, None, False),
            ("cancel-pending", ADeadlineStatus.CANCEL_PENDING, None, True),
            ("claimed", ADeadlineStatus.CLAIMED, Fraction(5), False),
            ("dispatched", ADeadlineStatus.DISPATCHED, Fraction(5), False),
        )
        for label, status, watermark, has_pending_cancel in cases:
            with self.subTest(status=label):
                pending = (
                    (ACancellation("cpu", "evt", 1, Fraction(4)),)
                    if has_pending_cancel else ()
                )
                book = ADeadlineBook(
                    deadlines=(
                        ADeadline(
                            "cpu", "evt", 1, Fraction(5), "effect:evt:1",
                            status=status,
                        ),
                        ADeadline("cpu", "evt", 2, Fraction(6), "effect:evt:2"),
                    ),
                    pending_cancellations=pending,
                    watermark_common=watermark,
                )
                operations = (
                    (
                        "close",
                        close_watermark(book, Fraction(6)),
                        r2_close_watermark(to_r2_book(book), Fraction(6)),
                    ),
                    (
                        "dispatch",
                        dispatch_deadline(book, identity="evt", generation=1),
                        r2_dispatch_deadline(
                            to_r2_book(book), identity="evt", generation=1
                        ),
                    ),
                )
                for operation, actual, expected in operations:
                    with self.subTest(operation=operation):
                        self.compare(actual, expected)
                        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
                        self.assertEqual(actual.book, book)
                        self.assertEqual(actual.claimed, ())

    def test_successor_publication_is_rejected_while_prior_generation_is_scheduled(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="old-effect",
        )
        before = first.book
        self.assertEqual(before.deadlines[0].status, ADeadlineStatus.SCHEDULED)

        rejected = self.publish(
            book=before, owner="cpu", identity="irq", generation=1,
            at_common=Fraction(12), effect_id="new-effect",
        )

        self.assertEqual(rejected.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.book, before)
        self.assertEqual(rejected.book.deadlines[0].status, ADeadlineStatus.SCHEDULED)

    def test_successor_publication_rejects_prior_cancel_pending_generation(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="old-effect",
        )
        pending = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(4),
        )
        expected_pending = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="irq", generation=0, at_common=Fraction(4),
        )
        self.compare(pending, expected_pending)
        self.assertEqual(pending.code, ADeadlineCode.ACCEPTED)
        before = pending.book
        self.assertEqual(before.deadlines[0].status, ADeadlineStatus.CANCEL_PENDING)
        self.assertEqual(len(before.pending_cancellations), 1)

        rejected = self.publish(
            book=before, owner="cpu", identity="irq", generation=1,
            at_common=Fraction(12), effect_id="new-effect",
        )

        self.assertEqual(rejected.code, ADeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.book, before)
        self.assertEqual(rejected.book.deadlines[0].status, ADeadlineStatus.CANCEL_PENDING)
        self.assertEqual(rejected.book.pending_cancellations, before.pending_cancellations)

    def test_cancellation_c_before_d_is_pending_until_arbitrated(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        actual = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="irq", generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(actual.book.deadlines[0].status, ADeadlineStatus.CANCEL_PENDING)

        blocked = close_watermark(actual.book, Fraction(10))
        blocked_ref = r2_close_watermark(to_r2_book(actual.book), Fraction(10))
        self.compare(blocked, blocked_ref)
        self.assertEqual(blocked.code, ADeadlineCode.BLOCKED)

        arbitrated = arbitrate_cancellations(actual.book)
        arbitrated_ref = r2_arbitrate_cancellations(to_r2_book(actual.book))
        self.compare(arbitrated, arbitrated_ref)
        self.assertEqual(arbitrated.book.deadlines[0].status, ADeadlineStatus.CANCELLED)

        closed = close_watermark(arbitrated.book, Fraction(10))
        closed_ref = r2_close_watermark(to_r2_book(arbitrated.book), Fraction(10))
        self.compare(closed, closed_ref)
        self.assertEqual(closed.claimed, ())

    def test_cancel_at_d_without_causal_relation_is_indeterminate(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        actual = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="irq", generation=0, at_common=Fraction(10),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertEqual(actual.book, first.book)

    def test_cancel_at_d_phase_order_without_comparable_basis_is_indeterminate(self):
        first = publish_deadline(
            self.empty, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10), effect_id="irq-line",
            phase_order=2, phase_evidence="same-label",
        )
        result = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10),
            phase_order=1, phase_evidence="same-label",
        )
        self.assertEqual(result.code, ADeadlineCode.INDETERMINATE)
        self.assertIs(result.book, first.book)

    def test_cancel_at_d_phase_order_accepts_same_validated_basis(self):
        basis = APhaseBasis(
            "synthetic-profile", "rev-1", "phase-coordinate", "phase-unit",
            1, 1, "synthetic-basis", "rev-1", "fixture-validation-record",
            "a" * 64,
        )
        first = publish_deadline(
            self.empty, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10), effect_id="irq-line",
            phase_order=2, phase_evidence="deadline-capture", phase_basis=basis,
        )
        result = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10),
            phase_order=1, phase_evidence="cancel-capture", phase_basis=basis,
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book),
            to_r2_context(
                self.context, first.book, basis, 1, "cancel-capture", "cpu"
            ),
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), phase_order=1,
            phase_evidence="cancel-capture:cpu",
            phase_relation_id="r3-p-a-synthetic-profile-phase-relation",
        )
        self.compare(result, expected)
        self.assertEqual(result.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(result.book.pending_cancellations[0].phase_basis, basis)

    def test_cancel_at_d_uses_explicit_microstep_order(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
            microstep=True, microstep_level=2,
        )
        actual = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(10), microstep_level=1,
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), microstep_level=1,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertEqual(actual.book, first.book)
        self.assertEqual(actual.book.pending_cancellations, ())

    def test_cancel_at_or_before_global_admission_frontier_is_late(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        context = ADeadlineContext(
            (
                AParticipant("cpu", Fraction(2), Fraction(20)),
                AParticipant("vdp", Fraction(5), Fraction(20)),
            ),
            frozenset({"cpu", "vdp"}),
        )
        actual = cancel_deadline(
            first.book, context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(context, first.book),
            owner="cpu", identity="irq", generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)

    def test_cancel_after_deadline_is_late_even_before_dispatch(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        actual = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(11),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="irq", generation=0, at_common=Fraction(11),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)

    def test_cancel_blocks_when_declared_participant_is_missing(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        incomplete = ADeadlineContext(
            (AParticipant("cpu", Fraction(0), Fraction(20)),),
            frozenset({"cpu", "vdp"}),
        )
        actual = cancel_deadline(
            first.book, incomplete, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(incomplete, first.book),
            owner="cpu", identity="irq", generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.BLOCKED)

    def test_watermark_blocks_until_admitted_cancel_is_arbitrated(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        pending = cancel_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, at_common=Fraction(5),
        )
        before_d = close_watermark(pending.book, Fraction(9))
        before_d_ref = r2_close_watermark(to_r2_book(pending.book), Fraction(9))
        self.compare(before_d, before_d_ref)
        self.assertEqual(before_d.code, ADeadlineCode.ACCEPTED)
        at_d = close_watermark(before_d.book, Fraction(10))
        at_d_ref = r2_close_watermark(to_r2_book(before_d.book), Fraction(10))
        self.compare(at_d, at_d_ref)
        self.assertEqual(at_d.code, ADeadlineCode.BLOCKED)

    def test_unknown_simultaneous_groups_2_4_8_16_are_atomic_under_insertion_permutations(self):
        for count in (2, 4, 8, 16):
            orders = (
                tuple(range(count)),
                tuple(reversed(range(count))),
                tuple(range(count // 2, count)) + tuple(range(count // 2)),
            )
            for order in orders:
                with self.subTest(count=count, order=order):
                    book = self.simultaneous_book(count, "unknown", order)
                    actual = close_watermark(book, Fraction(10))
                    expected = r2_close_watermark(to_r2_book(book), Fraction(10), state=to_r2_context(self.context, book))
                    self.compare(actual, expected)
                    self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
                    self.assertEqual(actual.book, book)
                    self.assertEqual(actual.claimed, ())
                    self.assertIsNone(actual.book.watermark_common)

    def test_commutative_simultaneous_groups_2_4_8_16_have_identity_stable_claims(self):
        for count in (2, 4, 8, 16):
            expected_claims = tuple((f"event-{index:02d}", 0) for index in range(count))
            digests = []
            orders = (
                tuple(range(count)),
                tuple(reversed(range(count))),
                tuple(range(count // 2, count)) + tuple(range(count // 2)),
            )
            for order in orders:
                with self.subTest(count=count, order=order):
                    book = self.simultaneous_book(count, "commutative", order)
                    actual = close_watermark(book, Fraction(10))
                    expected = r2_close_watermark(to_r2_book(book), Fraction(10))
                    self.compare(actual, expected)
                    self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
                    self.assertEqual(actual.claimed, expected_claims)
                    digests.append(canonical_book(actual.book))
            self.assertTrue(all(item == digests[0] for item in digests[1:]))

    def test_phase_ordered_simultaneous_groups_2_4_8_16_follow_declared_order(self):
        for count in (2, 4, 8, 16):
            with self.subTest(count=count):
                book = self.simultaneous_book(
                    count, "phase_ordered", tuple(reversed(range(count)))
                )
                actual = close_watermark(book, Fraction(10))
                names = tuple(sorted({item.owner for item in book.deadlines}))
                phase_context = ADeadlineContext(
                    participants=tuple(
                        AParticipant(name, Fraction(0), Fraction(100))
                        for name in names
                    ),
                    expected_participants=frozenset(names),
                )
                expected = r2_close_watermark(
                    to_r2_book(book), Fraction(10),
                    state=to_r2_context(phase_context, book),
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
                self.assertEqual(
                    actual.claimed,
                    tuple((f"event-{index:02d}", 0) for index in range(count)),
                )

    def test_duplicate_phase_order_keeps_simultaneous_group_indeterminate(self):
        basis = APhaseBasis(
            "synthetic-profile", "rev-1", "phase-coordinate", "phase-unit",
            1, 1, "synthetic-basis", "rev-1", "fixture-validation-record",
            "a" * 64,
        )
        first = self.publish(
            owner="cpu", identity="phase-a", generation=0,
            at_common=Fraction(10), effect_id="a",
            phase_order=1, phase_evidence="W06-profile-capture-v1",
            phase_basis=basis,
        )
        second = self.publish(
            book=first.book, owner="vdp", identity="phase-b", generation=0,
            at_common=Fraction(10), effect_id="b",
            phase_order=1, phase_evidence="W06-profile-capture-v1",
            phase_basis=basis,
        )
        actual = close_watermark(second.book, Fraction(10))
        expected = r2_close_watermark(to_r2_book(second.book), Fraction(10), state=to_r2_context(self.context, second.book))
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertEqual(actual.book, second.book)
        self.assertEqual(actual.claimed, ())

    def test_distinct_phase_evidence_in_same_validated_basis_is_comparable(self):
        first = self.publish(
            owner="cpu", identity="phase-a", generation=0,
            at_common=Fraction(10), effect_id="a", phase_order=2,
            phase_evidence="capture-a", phase_basis=APhaseBasis(
                "synthetic-profile", "rev-1", "phase-coordinate", "phase-unit",
                1, 1, "synthetic-basis", "rev-1", "fixture-validation-record",
                "a" * 64,
            ),
        )
        second = self.publish(
            book=first.book, owner="vdp", identity="phase-b", generation=0,
            at_common=Fraction(10), effect_id="b", phase_order=1,
            phase_evidence="capture-b", phase_basis=first.book.deadlines[0].phase_basis,
        )
        actual = close_watermark(second.book, Fraction(10))
        expected = r2_close_watermark(
            to_r2_book(second.book), Fraction(10),
            state=to_r2_context(self.context, second.book),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(actual.claimed, (("phase-b", 0), ("phase-a", 0)))

    def test_different_phase_bases_remain_indeterminate_without_mutation(self):
        basis_a = APhaseBasis(
            "profile-A", "rev-1", "phase-coordinate", "phase-unit", 1, 1,
            "basis-A", "rev-1", "validation-A", "a" * 64,
        )
        basis_b = APhaseBasis(
            "profile-B", "rev-1", "phase-coordinate", "phase-unit", 1, 1,
            "basis-B", "rev-1", "validation-B", "b" * 64,
        )
        first = publish_deadline(
            self.empty, self.context, owner="cpu", identity="phase-a",
            generation=0, at_common=Fraction(10), effect_id="a",
            phase_order=1, phase_evidence="capture-A", phase_basis=basis_a,
        )
        second = publish_deadline(
            first.book, self.context, owner="vdp", identity="phase-b",
            generation=0, at_common=Fraction(10), effect_id="b",
            phase_order=2, phase_evidence="capture-B", phase_basis=basis_b,
        )
        before = second.book
        actual = close_watermark(before, Fraction(10))
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertIs(actual.book, before)
        self.assertIsNone(actual.book.watermark_common)
        self.assertEqual(actual.claimed, ())
        oracle = r2_close_watermark(
            to_r2_book(before), Fraction(10),
            state=to_r2_context(self.context, before),
        )
        self.assertEqual(oracle.code.value, "Accepted")

    def test_missing_phase_comparison_basis_is_indeterminate_without_mutation(self):
        first = publish_deadline(
            self.empty, self.context, owner="cpu", identity="phase-a",
            generation=0, at_common=Fraction(10), effect_id="a",
            phase_order=1, phase_evidence="capture-A",
        )
        second = publish_deadline(
            first.book, self.context, owner="vdp", identity="phase-b",
            generation=0, at_common=Fraction(10), effect_id="b",
            phase_order=2, phase_evidence="capture-B",
        )
        actual = close_watermark(second.book, Fraction(10))
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertIs(actual.book, second.book)
        self.assertIsNone(actual.book.watermark_common)
        self.assertEqual(actual.claimed, ())

    def test_invalid_phase_comparison_basis_is_rejected_at_publication(self):
        invalid_basis = APhaseBasis(
            "profile-A", "rev-1", "phase-coordinate", "phase-unit", 1, 0,
            "basis-A", "rev-1", "validation-A", "not-a-sha256-digest",
        )
        actual = publish_deadline(
            self.empty, self.context, owner="cpu", identity="invalid-phase",
            generation=0, at_common=Fraction(10), effect_id="a",
            phase_order=1, phase_evidence="capture-A", phase_basis=invalid_basis,
        )
        self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
        self.assertIs(actual.book, self.empty)

    def test_equal_phase_values_remain_indeterminate_even_with_same_basis(self):
        book = self.simultaneous_book(2, "phase_ordered", (0, 1))
        equalized = replace(
            book,
            deadlines=tuple(replace(item, phase_order=1) for item in book.deadlines),
        )
        actual = close_watermark(equalized, Fraction(10))
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertEqual(actual.book, equalized)
        self.assertIsNone(actual.book.watermark_common)

    def test_cross_microstep_noncommutative_events_do_not_gain_order_from_level(self):
        first = self.publish(
            owner="cpu", identity="level-zero", generation=0,
            at_common=Fraction(10), effect_id="a",
        )
        second = self.publish(
            book=first.book, owner="vdp", identity="level-one", generation=0,
            at_common=Fraction(10), effect_id="b",
            microstep=True, microstep_level=1,
        )
        before = second.book
        result = close_watermark(before, Fraction(10))
        expected = r2_close_watermark(to_r2_book(before), Fraction(10))
        self.compare(result, expected)
        self.assertEqual(result.code, ADeadlineCode.INDETERMINATE)
        self.assertIs(result.book, before)
        self.assertIsNone(result.book.watermark_common)
        self.assertEqual(result.claimed, ())

    def test_noncommutative_unknown_tie_does_not_close_watermark(self):
        first = self.publish(
            owner="cpu", identity="irq-a", generation=0,
            at_common=Fraction(10), effect_id="a",
        )
        second = self.publish(
            book=first.book, owner="vdp", identity="irq-b", generation=0,
            at_common=Fraction(10), effect_id="b",
        )
        actual = close_watermark(second.book, Fraction(10))
        expected = r2_close_watermark(to_r2_book(second.book), Fraction(10))
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertIsNone(actual.book.watermark_common)

    def test_commutative_tie_claim_order_is_identity_stable(self):
        first = self.publish(
            owner="cpu", identity="irq-z", generation=0,
            at_common=Fraction(10), effect_id="z", commutative=True,
        )
        second = self.publish(
            book=first.book, owner="vdp", identity="irq-a", generation=0,
            at_common=Fraction(10), effect_id="a", commutative=True,
        )
        actual = close_watermark(second.book, Fraction(10))
        expected = r2_close_watermark(to_r2_book(second.book), Fraction(10))
        self.compare(actual, expected)
        self.assertEqual(actual.claimed, (("irq-a", 0), ("irq-z", 0)))

    def test_dispatch_is_exactly_once_and_completion_requires_dispatch(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="irq-line",
        )
        claimed = close_watermark(first.book, Fraction(10))
        claimed_ref = r2_close_watermark(to_r2_book(first.book), Fraction(10))
        self.compare(claimed, claimed_ref)

        dispatched = dispatch_deadline(claimed.book, identity="irq", generation=0)
        dispatched_ref = r2_dispatch_deadline(to_r2_book(claimed.book), identity="irq", generation=0)
        self.compare(dispatched, dispatched_ref)
        repeated = dispatch_deadline(dispatched.book, identity="irq", generation=0)
        repeated_ref = r2_dispatch_deadline(to_r2_book(dispatched.book), identity="irq", generation=0)
        self.compare(repeated, repeated_ref)
        self.assertEqual(repeated.book, dispatched.book)

        completed = complete_deadline(repeated.book, identity="irq", generation=0)
        completed_ref = r2_complete_deadline(to_r2_book(repeated.book), identity="irq", generation=0)
        self.compare(completed, completed_ref)
        self.assertEqual(completed.book.deadlines[0].status, ADeadlineStatus.COMPLETED)

    def test_generation_replacement_is_atomic_and_fences_old_generation(self):
        first = self.publish(
            owner="cpu", identity="irq", generation=0,
            at_common=Fraction(10), effect_id="old",
        )
        actual = replace_deadline(
            first.book, self.context, owner="cpu", identity="irq",
            generation=0, cancel_at=Fraction(5), new_generation=1,
            new_at_common=Fraction(20), new_effect_id="new",
        )
        expected = r2_replace_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="irq", generation=0, cancel_at=Fraction(5),
            new_generation=1, new_at_common=Fraction(20), new_effect_id="new",
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(
            tuple(item.status for item in actual.book.deadlines),
            (ADeadlineStatus.CANCELLED, ADeadlineStatus.SCHEDULED),
        )
        stale = dispatch_deadline(actual.book, identity="irq", generation=0)
        stale_ref = r2_dispatch_deadline(to_r2_book(actual.book), identity="irq", generation=0)
        self.compare(stale, stale_ref)
        self.assertEqual(stale.code, ADeadlineCode.STALE_IGNORED)

    def test_microstep_limit_is_finite_and_non_mutating(self):
        book = ADeadlineBook(max_microsteps=1)
        result = publish_deadline(
            book, self.context, owner="cpu", identity="irq", generation=0,
            at_common=Fraction(0), effect_id="irq-line",
            microstep=True, microstep_level=2,
        )
        self.assertEqual(result.code, ADeadlineCode.RESOURCE_EXHAUSTED)
        self.assertEqual(result.book, book)

    def test_active_deadline_view_is_stable_and_excludes_terminal(self):
        first = self.publish(
            owner="cpu", identity="irq-z", generation=0,
            at_common=Fraction(10), effect_id="z",
        )
        second = self.publish(
            book=first.book, owner="vdp", identity="irq-a", generation=0,
            at_common=Fraction(12), effect_id="a",
        )
        closed = close_watermark(second.book, Fraction(12))
        dispatched = dispatch_deadline(closed.book, identity="irq-a", generation=0)
        completed = complete_deadline(dispatched.book, identity="irq-a", generation=0)
        actual = active_deadlines(completed.book)
        expected = r2_active_deadlines(to_r2_book(completed.book))
        self.assertEqual(
            tuple((item.identity, item.generation, item.status.value) for item in actual),
            tuple((item.identity, item.generation, item.status.value) for item in expected),
        )

    def test_publication_with_rational_clock_offsets_matches_r2(self):
        context = ADeadlineContext(
            participants=(
                AParticipant(
                    "cpu", Fraction(5), Fraction(20),
                    Fraction(3, 2), Fraction(2),
                ),
                AParticipant(
                    "vdp", Fraction(6), Fraction(30),
                    Fraction(2), Fraction(3),
                ),
            ),
            expected_participants=frozenset({"cpu", "vdp"}),
        )
        result = self.publish(
            context=context, owner="cpu", identity="offset-irq",
            generation=0, at_common=Fraction(10), effect_id="irq-line",
        )
        self.assertEqual(result.code, ADeadlineCode.ACCEPTED)

    def test_sparse_many_instant_watermark_claims_preserve_r2_order(self):
        book = self.empty
        for i in range(32):
            published = self.publish(
                book=book,
                owner="cpu" if i % 2 == 0 else "vdp",
                identity=f"sparse-{i:02d}",
                generation=0,
                at_common=Fraction(i + 1),
                effect_id=f"effect-{i:02d}",
                commutative=True,
            )
            book = published.book
        actual = close_watermark(book, Fraction(40))
        expected = r2_close_watermark(to_r2_book(book), Fraction(40))
        self.compare(actual, expected)
        self.assertEqual(len(actual.claimed), 32)
        self.assertEqual(
            actual.claimed,
            tuple((f"sparse-{i:02d}", 0) for i in range(32)),
        )

    def test_publish_cancel_arbitrate_republish_dispatch_complete_trace_matches_r2(self):
        book = self.empty
        context = self.context

        actual = publish_deadline(
            book, context, owner="cpu", identity="trace-irq",
            generation=0, at_common=Fraction(10), effect_id="irq-line",
        )
        expected = r2_publish_deadline(
            to_r2_book(book), to_r2_context(context, book),
            owner="cpu", identity="trace-irq",
            generation=0, at_common=Fraction(10), effect_id="irq-line",
        )
        self.compare(actual, expected)
        book = actual.book

        actual = cancel_deadline(
            book, context, owner="cpu", identity="trace-irq",
            generation=0, at_common=Fraction(9),
        )
        expected = r2_cancel_deadline(
            to_r2_book(book), to_r2_context(context, book),
            owner="cpu", identity="trace-irq",
            generation=0, at_common=Fraction(9),
        )
        self.compare(actual, expected)
        book = actual.book

        actual = close_watermark(book, Fraction(10))
        expected = r2_close_watermark(to_r2_book(book), Fraction(10))
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.BLOCKED)

        actual = arbitrate_cancellations(book)
        expected = r2_arbitrate_cancellations(to_r2_book(book))
        self.compare(actual, expected)
        book = actual.book

        actual = publish_deadline(
            book, context, owner="cpu", identity="trace-irq",
            generation=1, at_common=Fraction(20), effect_id="irq-line-v2",
        )
        expected = r2_publish_deadline(
            to_r2_book(book), to_r2_context(context, book),
            owner="cpu", identity="trace-irq",
            generation=1, at_common=Fraction(20), effect_id="irq-line-v2",
        )
        self.compare(actual, expected)
        book = actual.book

        actual = close_watermark(book, Fraction(21))
        expected = r2_close_watermark(to_r2_book(book), Fraction(21))
        self.compare(actual, expected)
        book = actual.book

        actual = dispatch_deadline(book, identity="trace-irq", generation=1)
        expected = r2_dispatch_deadline(to_r2_book(book), identity="trace-irq", generation=1)
        self.compare(actual, expected)
        book = actual.book

        actual = complete_deadline(book, identity="trace-irq", generation=1)
        expected = r2_complete_deadline(to_r2_book(book), identity="trace-irq", generation=1)
        self.compare(actual, expected)


    def test_cancel_frontier_empty_participant_contract_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="empty-participants", generation=0,
            at_common=Fraction(10), effect_id="effect",
        )
        empty_context = ADeadlineContext((), frozenset())
        actual = cancel_deadline(
            first.book, empty_context, owner="cpu",
            identity="empty-participants", generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book),
            make_state(
                profile="R3-P-A-DEADLINE-ABSTRACT",
                domains=(), expected_participants=(),
            ),
            owner="cpu", identity="empty-participants",
            generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.BLOCKED)
        self.assertEqual(actual.book, first.book)

    def test_cancel_frontier_invalid_clock_conversion_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="invalid-clock", generation=0,
            at_common=Fraction(10), effect_id="effect",
        )
        invalid_participant = object.__new__(AParticipant)
        object.__setattr__(invalid_participant, "name", "cpu")
        object.__setattr__(invalid_participant, "progress", Fraction(0))
        object.__setattr__(invalid_participant, "safe_horizon", Fraction(100))
        object.__setattr__(invalid_participant, "units_per_common", Fraction(0))
        object.__setattr__(invalid_participant, "common_offset", Fraction(0))
        invalid_context = ADeadlineContext(
            (invalid_participant,), frozenset({"cpu"}),
        )
        actual = cancel_deadline(
            first.book, invalid_context, owner="cpu",
            identity="invalid-clock", generation=0, at_common=Fraction(5),
        )
        invalid_r2_state = make_state(
            profile="R3-P-A-DEADLINE-ABSTRACT",
            domains=(ClockDomain(
                domain_id="cpu", local_to_common=Fraction(0),
                common_offset=Fraction(0), progress_local=Fraction(0),
                horizon_local=Fraction(100),
            ),),
            expected_participants=("cpu",),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), invalid_r2_state,
            owner="cpu", identity="invalid-clock",
            generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertEqual(actual.book, first.book)

    def test_cancel_frontier_watermark_mismatch_matches_r2(self):
        context_with_watermark = ADeadlineContext(
            self.context.participants, self.context.expected_participants,
            watermark_common=Fraction(2),
        )
        first = self.publish(
            book=ADeadlineBook(watermark_common=Fraction(2)),
            context=context_with_watermark,
            owner="cpu", identity="watermark-mismatch", generation=0,
            at_common=Fraction(10), effect_id="effect",
        )
        mismatched_context = ADeadlineContext(
            self.context.participants, self.context.expected_participants,
            watermark_common=None,
        )
        actual = cancel_deadline(
            first.book, mismatched_context, owner="cpu",
            identity="watermark-mismatch", generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(mismatched_context),
            owner="cpu", identity="watermark-mismatch",
            generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INDETERMINATE)
        self.assertEqual(actual.book, first.book)

    def test_cancellation_microstep_limit_is_finite_and_non_mutating(self):
        limited_book = ADeadlineBook(max_microsteps=2)
        first = self.publish(
            book=limited_book, owner="cpu", identity="cancel-budget",
            generation=0, at_common=Fraction(10), effect_id="effect",
        )
        actual = cancel_deadline(
            first.book, self.context, owner="cpu",
            identity="cancel-budget", generation=0,
            at_common=Fraction(5), microstep_level=3,
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="cancel-budget", generation=0,
            at_common=Fraction(5), microstep_level=3,
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.RESOURCE_EXHAUSTED)
        self.assertEqual(actual.book, first.book)

    def test_preconstructed_pending_cancellation_after_deadline_is_rejected_like_r2(self):
        first = self.publish(
            owner="cpu", identity="pending-after-d", generation=0,
            at_common=Fraction(10), effect_id="effect",
        )
        deadline = first.book.deadlines[0]
        pending_book = replace(
            first.book,
            deadlines=(replace(deadline, status=ADeadlineStatus.CANCEL_PENDING),),
            pending_cancellations=(ACancellation(
                owner="cpu", identity="pending-after-d", generation=0,
                at_common=Fraction(11),
            ),),
        )
        actual = cancel_deadline(
            pending_book, self.context, owner="cpu",
            identity="pending-after-d", generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(pending_book), to_r2_context(self.context, pending_book),
            owner="cpu", identity="pending-after-d",
            generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)
        self.assertEqual(actual.book, pending_book)

    def test_arbitration_rejects_orphan_owner_mismatch_and_missing_request_like_r2(self):
        first = self.publish(
            owner="cpu", identity="evt", generation=1,
            at_common=Fraction(10), effect_id="effect",
        )
        admitted = cancel_deadline(
            first.book, self.context, owner="cpu", identity="evt",
            generation=1, at_common=Fraction(4),
        )
        expected_admitted = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(self.context, first.book),
            owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.compare(admitted, expected_admitted)
        self.assertEqual(admitted.code, ADeadlineCode.ACCEPTED)

        wrong_owner = replace(
            admitted.book,
            pending_cancellations=(
                replace(admitted.book.pending_cancellations[0], owner="vdp"),
            ),
        )
        orphan = ADeadlineBook(pending_cancellations=(ACancellation(
            owner="cpu", identity="missing", generation=1,
            at_common=Fraction(4),
        ),))
        missing_request = replace(admitted.book, pending_cancellations=())
        cases = (
            ("owner mismatch", wrong_owner),
            ("orphan cancellation", orphan),
            ("missing cancellation request", missing_request),
        )
        for label, inconsistent in cases:
            with self.subTest(case=label):
                actual = arbitrate_cancellations(inconsistent)
                expected = r2_arbitrate_cancellations(to_r2_book(inconsistent))
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
                self.assertEqual(actual.book, inconsistent)
                self.assertEqual(actual.claimed, ())

    def test_cancel_after_closed_watermark_does_not_suppress_claim_like_r2(self):
        first = self.publish(
            owner="cpu", identity="closed-before-cancel", generation=0,
            at_common=Fraction(10), effect_id="effect",
        )
        closed = close_watermark(first.book, Fraction(10))
        closed_ref = r2_close_watermark(to_r2_book(first.book), Fraction(10))
        self.compare(closed, closed_ref)
        self.assertEqual(closed.code, ADeadlineCode.ACCEPTED)
        closed_context = ADeadlineContext(
            self.context.participants, self.context.expected_participants,
            watermark_common=Fraction(10),
        )
        actual = cancel_deadline(
            closed.book, closed_context, owner="cpu",
            identity="closed-before-cancel", generation=0, at_common=Fraction(5),
        )
        expected = r2_cancel_deadline(
            to_r2_book(closed.book), to_r2_context(closed_context, closed.book),
            owner="cpu", identity="closed-before-cancel",
            generation=0, at_common=Fraction(5),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)
        self.assertEqual(actual.book, closed.book)


    def test_cancel_frontier_closed_watermark_matches_r2(self):
        context = ADeadlineContext(
            self.context.participants, self.context.expected_participants,
            watermark_common=Fraction(3),
        )
        first = self.publish(
            book=ADeadlineBook(watermark_common=Fraction(3)),
            context=context,
            owner="cpu", identity="closed-watermark-frontier",
            generation=0, at_common=Fraction(10), effect_id="effect",
        )
        actual = cancel_deadline(
            first.book, context, owner="cpu",
            identity="closed-watermark-frontier", generation=0,
            at_common=Fraction(2),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(context, first.book),
            owner="cpu", identity="closed-watermark-frontier",
            generation=0, at_common=Fraction(2),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.LATE_INPUT)
        self.assertEqual(actual.book, first.book)

    def test_cancel_frontier_requires_owner_declared_and_present_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="owner-frontier", generation=0,
            at_common=Fraction(10), effect_id="effect",
        )
        contexts = (
            ADeadlineContext(
                (AParticipant("vdp", Fraction(0), Fraction(100)),),
                frozenset({"vdp"}),
            ),
            ADeadlineContext(
                (AParticipant("vdp", Fraction(0), Fraction(100)),),
                frozenset({"cpu", "vdp"}),
            ),
        )
        for context in contexts:
            with self.subTest(expected=context.expected_participants):
                actual = cancel_deadline(
                    first.book, context, owner="cpu",
                    identity="owner-frontier", generation=0,
                    at_common=Fraction(5),
                )
                expected = r2_cancel_deadline(
                    to_r2_book(first.book), to_r2_context(context, first.book),
                    owner="cpu", identity="owner-frontier",
                    generation=0, at_common=Fraction(5),
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.BLOCKED)
                self.assertEqual(actual.book, first.book)

    def test_cancel_frontier_precedes_claimed_lifecycle_status_matches_r2(self):
        first = self.publish(
            owner="cpu", identity="claimed-incomplete-frontier",
            generation=0, at_common=Fraction(10), effect_id="effect",
        )
        actual_closed = close_watermark(first.book, Fraction(10))
        expected_closed = r2_close_watermark(
            to_r2_book(first.book), Fraction(10)
        )
        self.compare(actual_closed, expected_closed)
        incomplete = ADeadlineContext(
            (AParticipant("cpu", Fraction(0), Fraction(100)),),
            frozenset({"cpu", "vdp"}),
            watermark_common=Fraction(10),
        )
        actual = cancel_deadline(
            actual_closed.book, incomplete, owner="cpu",
            identity="claimed-incomplete-frontier", generation=0,
            at_common=Fraction(11),
        )
        expected = r2_cancel_deadline(
            to_r2_book(actual_closed.book), to_r2_context(incomplete, actual_closed.book),
            owner="cpu", identity="claimed-incomplete-frontier",
            generation=0, at_common=Fraction(11),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.BLOCKED)
        self.assertEqual(actual.book, actual_closed.book)

    def test_cancel_frontier_rejects_non_exact_coordinates_like_r2(self):
        valid = self.context
        first = self.publish(
            owner="cpu", identity="non-exact-frontier",
            generation=0, at_common=Fraction(10), effect_id="effect",
        )
        for field in ("units_per_common", "common_offset", "progress"):
            with self.subTest(field=field):
                invalid_vdp = object.__new__(AParticipant)
                values = {
                    "name": "vdp",
                    "progress": Fraction(0),
                    "safe_horizon": Fraction(100),
                    "units_per_common": Fraction(1),
                    "common_offset": Fraction(0),
                }
                values[field] = 1.5
                for key, value in values.items():
                    object.__setattr__(invalid_vdp, key, value)
                invalid_context = ADeadlineContext(
                    (valid.participants[0], invalid_vdp),
                    valid.expected_participants,
                )
                actual = cancel_deadline(
                    first.book, invalid_context, owner="cpu",
                    identity="non-exact-frontier", generation=0,
                    at_common=Fraction(5),
                )
                expected = r2_cancel_deadline(
                    to_r2_book(first.book), to_r2_context(invalid_context),
                    owner="cpu", identity="non-exact-frontier",
                    generation=0, at_common=Fraction(5),
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, ADeadlineCode.INVALID_INPUT)
                self.assertEqual(actual.book, first.book)


    def test_cancel_frontier_accepts_exact_rational_participant_conversions_matches_r2(self):
        context = ADeadlineContext(
            (
                AParticipant(
                    "cpu", Fraction(1, 2), Fraction(100),
                    Fraction(2), Fraction(1),
                ),
                AParticipant(
                    "vdp", Fraction(1, 3), Fraction(100),
                    Fraction(3), Fraction(2),
                ),
            ),
            frozenset({"cpu", "vdp"}),
        )
        first = self.publish(
            book=ADeadlineBook(), context=context,
            owner="cpu", identity="rational-cancel-frontier",
            generation=0, at_common=Fraction(10), effect_id="effect",
        )
        actual = cancel_deadline(
            first.book, context, owner="cpu",
            identity="rational-cancel-frontier", generation=0,
            at_common=Fraction(1),
        )
        expected = r2_cancel_deadline(
            to_r2_book(first.book), to_r2_context(context, first.book),
            owner="cpu", identity="rational-cancel-frontier",
            generation=0, at_common=Fraction(1),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.ACCEPTED)
        self.assertEqual(
            actual.book.pending_cancellations[0].at_common, Fraction(1)
        )


    def test_cancel_frontier_rejects_non_exact_or_regressed_horizon_matches_r2(self):
        initial = self.publish(
            owner="cpu", identity="horizon-frontier", generation=0,
            at_common=Fraction(10), effect_id="effect",
        ).book
        for horizon, expected_code in (
            (0.5, ADeadlineCode.INVALID_INPUT),
            (Fraction(-1), ADeadlineCode.INVARIANT_VIOLATION),
            (Fraction(1), ADeadlineCode.INVARIANT_VIOLATION),
        ):
            with self.subTest(horizon=horizon):
                invalid_cpu = object.__new__(AParticipant)
                for key, value in {
                    "name": "cpu",
                    "progress": Fraction(2),
                    "safe_horizon": horizon,
                    "units_per_common": Fraction(1),
                    "common_offset": Fraction(0),
                }.items():
                    object.__setattr__(invalid_cpu, key, value)
                context = ADeadlineContext(
                    (
                        invalid_cpu,
                        AParticipant("vdp", Fraction(2), Fraction(100)),
                    ),
                    frozenset({"cpu", "vdp"}),
                )
                actual = cancel_deadline(
                    initial, context, owner="cpu",
                    identity="horizon-frontier", generation=0,
                    at_common=Fraction(4),
                )
                expected = r2_cancel_deadline(
                    to_r2_book(initial), to_r2_context(context, initial),
                    owner="cpu", identity="horizon-frontier", generation=0,
                    at_common=Fraction(4),
                )
                self.compare(actual, expected)
                self.assertEqual(actual.code, expected_code)
                self.assertEqual(actual.book, initial)

    def test_publication_rejects_global_horizon_behind_watermark_matches_r2(self):
        context = ADeadlineContext(
            (
                AParticipant("cpu", Fraction(0), Fraction(10)),
                AParticipant("vdp", Fraction(0), Fraction(30)),
            ),
            frozenset({"cpu", "vdp"}),
            watermark_common=Fraction(20),
        )
        book = ADeadlineBook(watermark_common=Fraction(20))
        actual = publish_deadline(
            book, context, owner="cpu", identity="global-horizon",
            generation=0, at_common=Fraction(30), effect_id="effect",
        )
        expected = r2_publish_deadline(
            to_r2_book(book), to_r2_context(context, book),
            owner="cpu", identity="global-horizon",
            generation=0, at_common=Fraction(30), effect_id="effect",
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVARIANT_VIOLATION)
        self.assertEqual(actual.book, book)

    def test_cancellation_rejects_global_horizon_behind_watermark_matches_r2(self):
        initial = self.publish(
            owner="cpu", identity="global-horizon-cancel", generation=0,
            at_common=Fraction(30), effect_id="effect",
        ).book
        context = ADeadlineContext(
            (
                AParticipant("cpu", Fraction(0), Fraction(10)),
                AParticipant("vdp", Fraction(0), Fraction(30)),
            ),
            frozenset({"cpu", "vdp"}),
            watermark_common=Fraction(20),
        )
        book = replace(initial, watermark_common=Fraction(20))
        actual = cancel_deadline(
            book, context, owner="cpu", identity="global-horizon-cancel",
            generation=0, at_common=Fraction(25),
        )
        expected = r2_cancel_deadline(
            to_r2_book(book), to_r2_context(context, book),
            owner="cpu", identity="global-horizon-cancel",
            generation=0, at_common=Fraction(25),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVARIANT_VIOLATION)
        self.assertEqual(actual.book, book)

    def test_known_horizon_violation_precedes_incomplete_participant_block_matches_r2(self):
        initial = self.publish(
            owner="cpu", identity="horizon-before-incomplete", generation=0,
            at_common=Fraction(30), effect_id="effect",
        ).book
        context = ADeadlineContext(
            (AParticipant("cpu", Fraction(0), Fraction(10)),),
            frozenset({"cpu", "vdp"}),
            watermark_common=Fraction(20),
        )
        book = replace(initial, watermark_common=Fraction(20))
        actual = cancel_deadline(
            book, context, owner="cpu", identity="horizon-before-incomplete",
            generation=0, at_common=Fraction(25),
        )
        expected = r2_cancel_deadline(
            to_r2_book(book), to_r2_context(context, book),
            owner="cpu", identity="horizon-before-incomplete",
            generation=0, at_common=Fraction(25),
        )
        self.compare(actual, expected)
        self.assertEqual(actual.code, ADeadlineCode.INVARIANT_VIOLATION)
        self.assertEqual(actual.book, book)

    def test_deadline_admission_rejects_inconsistent_obligations_matches_r2(self):
        for progress, watermark, obligation_at in (
            (Fraction(0), Fraction(5), Fraction(5)),
            (Fraction(6), None, Fraction(5)),
        ):
            with self.subTest(progress=progress, watermark=watermark):
                initial_book = ADeadlineBook(watermark_common=watermark)
                initial_context = ADeadlineContext(
                    (AParticipant("cpu", Fraction(0), Fraction(100)),),
                    frozenset({"cpu"}),
                    watermark_common=watermark,
                )
                scheduled = self.publish(
                    book=initial_book, context=initial_context,
                    owner="cpu", identity="obligation-deadline",
                    generation=0, at_common=Fraction(10), effect_id="effect",
                ).book
                inconsistent = ADeadlineContext(
                    (AParticipant("cpu", progress, Fraction(100)),),
                    frozenset({"cpu"}),
                    obligations=(
                        AObligation("pending", "cpu", obligation_at, resolved=False),
                    ),
                    watermark_common=watermark,
                )
                publication = publish_deadline(
                    initial_book, inconsistent, owner="cpu",
                    identity="new-deadline", generation=0,
                    at_common=Fraction(12), effect_id="new-effect",
                )
                expected_publication = r2_publish_deadline(
                    to_r2_book(initial_book), to_r2_context(inconsistent, initial_book),
                    owner="cpu", identity="new-deadline", generation=0,
                    at_common=Fraction(12), effect_id="new-effect",
                )
                self.compare(publication, expected_publication)
                self.assertEqual(
                    publication.code, ADeadlineCode.INVARIANT_VIOLATION
                )
                self.assertEqual(publication.book, initial_book)

                cancellation = cancel_deadline(
                    scheduled, inconsistent, owner="cpu",
                    identity="obligation-deadline", generation=0,
                    at_common=Fraction(8),
                )
                expected_cancellation = r2_cancel_deadline(
                    to_r2_book(scheduled), to_r2_context(inconsistent, scheduled),
                    owner="cpu", identity="obligation-deadline",
                    generation=0, at_common=Fraction(8),
                )
                self.compare(cancellation, expected_cancellation)
                self.assertEqual(
                    cancellation.code, ADeadlineCode.INVARIANT_VIOLATION
                )
                self.assertEqual(cancellation.book, scheduled)


if __name__ == "__main__":
    unittest.main()
