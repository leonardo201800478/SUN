"""R2-B executable cases for deadline ownership, admission, races and ties."""
from dataclasses import replace
from fractions import Fraction
import unittest

from chronos_reference import (
    ClockDomain, Obligation, PhaseEvidenceBinding, PhaseRelation, make_state,
)
from deadline_reference import (
    Cancellation,
    Deadline,
    DeadlineBook,
    DeadlineCode,
    DeadlineStatus,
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


def machine(
    *, progress=0, watermark=None, participants=("cpu",),
    progress_by_domain=None, publication_participants=None,
    cancellation_participants=None, replacement_participants=None,
    phase_relations=(), phase_evidence_bindings=(),
):
    progress_by_domain = progress_by_domain or {}
    domains = [
        ClockDomain(
            name, Fraction(1),
            progress_local=Fraction(progress_by_domain.get(name, progress)),
            horizon_local=Fraction(100),
        )
        for name in participants
    ]
    publication_set = (
        participants if publication_participants is None
        else publication_participants
    )
    cancellation_set = (
        participants if cancellation_participants is None
        else cancellation_participants
    )
    replacement_set = (
        participants if replacement_participants is None
        else replacement_participants
    )
    return make_state(
        profile="SMS-NTSC-ABSTRACT",
        domains=domains,
        expected_participants=participants,
        watermark_common=None if watermark is None else Fraction(watermark),
        input_participants=(
            ("deadline_cancel", cancellation_set),
            ("deadline_publish", publication_set),
            ("deadline_replace", replacement_set),
        ),
        profile_revision="SMS-NTSC-ABSTRACT-R2-1",
        phase_relations=phase_relations,
        phase_evidence_bindings=phase_evidence_bindings,
    )


def phase_fixture(*, progress=0, watermark=None, participants=("cpu",)):
    relation = PhaseRelation(
        relation_id="sms-deadline-order",
        profile="SMS-NTSC-ABSTRACT",
        profile_revision="SMS-NTSC-ABSTRACT-R2-1",
        scopes=frozenset({"deadline_watermark_group", "deadline_cancel_claim"}),
        source_domains=frozenset({"cpu"}),
        phases=frozenset({1, 2, 3}),
        precedes=frozenset({(1, 2), (1, 3), (2, 3)}),
    )
    bindings = tuple(
        PhaseEvidenceBinding(
            evidence_id=evidence_id,
            relation_id=relation.relation_id,
            profile=relation.profile,
            profile_revision=relation.profile_revision,
            scopes=relation.scopes,
            source="synthetic discriminating fixture",
            source_domain="cpu",
        )
        for evidence_id in ("deadline-a", "deadline-b", "cancel-c")
    )
    return machine(
        progress=progress, watermark=watermark, participants=participants,
        phase_relations=(relation,), phase_evidence_bindings=bindings,
    )


def publish(book, state, *, identity="evt", generation=1, at=10,
            owner="cpu", **kwargs):
    return publish_deadline(
        book, state, owner=owner, identity=identity, generation=generation,
        at_common=Fraction(at), effect_id=f"effect:{identity}:{generation}",
        **kwargs,
    )


class R2BPublicationTests(unittest.TestCase):
    def test_future_deadline_is_owned_and_published(self):
        result = publish(DeadlineBook(), machine(), at=10)
        self.assertEqual(result.code, DeadlineCode.ACCEPTED)
        item = result.book.deadlines[0]
        self.assertEqual((item.owner, item.identity, item.generation),
                         ("cpu", "evt", 1))
        self.assertEqual(item.status, DeadlineStatus.SCHEDULED)

    def test_deadline_before_owner_progress_is_late(self):
        result = publish(DeadlineBook(), machine(progress=5), at=4)
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)

    def test_closed_watermark_precedes_publication_participants_phase_and_microstep(self):
        state = machine(
            progress=0, watermark=5, publication_participants=(),
        )
        book = DeadlineBook(watermark_common=Fraction(5))
        rejected = publish(
            book, state, at=5, microstep=True, microstep_level=999,
            phase_relation_id="not-registered",
            phase_order=1, phase_evidence="not-registered-evidence",
        )
        self.assertEqual(rejected.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(rejected.book, book)

    def test_deadline_at_or_before_closed_watermark_is_late(self):
        for instant in (4, 5):
            with self.subTest(instant=instant):
                result = publish(
                    DeadlineBook(watermark_common=Fraction(5)),
                    machine(progress=0, watermark=5), at=instant,
                )
                self.assertEqual(result.code, DeadlineCode.LATE_INPUT)

    def test_publication_rejects_disagreeing_watermarks_without_mutation(self):
        cases = (
            (DeadlineBook(), machine(watermark=5)),
            (DeadlineBook(watermark_common=Fraction(5)), machine()),
        )
        for book, state in cases:
            with self.subTest(book_watermark=book.watermark_common,
                              state_watermark=state.watermark_common):
                result = publish(book, state, at=10)
                self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
                self.assertEqual(result.book, book)

    def test_same_instant_as_progress_requires_explicit_microstep(self):
        state = machine(progress=5)
        rejected = publish(DeadlineBook(), state, at=5)
        accepted = publish(DeadlineBook(), state, at=5, microstep=True)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(accepted.code, DeadlineCode.ACCEPTED)
        self.assertEqual(accepted.book.deadlines[0].microstep, 1)

    def test_publication_at_owner_progress_with_open_watermark_requires_microstep(self):
        cases = (
            (DeadlineBook(), machine(progress=5)),
            (
                DeadlineBook(watermark_common=Fraction(4)),
                machine(progress=5, watermark=4),
            ),
        )
        for book, state in cases:
            with self.subTest(watermark=book.watermark_common):
                rejected = publish(book, state, at=5)
                accepted = publish(book, state, at=5, microstep=True)
                self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
                self.assertEqual(rejected.book, book)
                self.assertEqual(accepted.code, DeadlineCode.ACCEPTED)
                self.assertEqual(accepted.book.deadlines[0].microstep, 1)

        closed_book = DeadlineBook(watermark_common=Fraction(5))
        closed_state = machine(progress=5, watermark=5)
        at_closed_cut = publish(
            closed_book, closed_state, at=5, microstep=True
        )
        self.assertEqual(at_closed_cut.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(at_closed_cut.book, closed_book)

    def test_publication_equality_exception_is_owner_only(self):
        cases = (
            # Owner equality is accepted only with a microstep and all other
            # publication participants strictly behind D.
            ({"cpu": 5, "vdp": 4}, 5, True, DeadlineCode.ACCEPTED),
            ({"cpu": 5, "vdp": 4}, 5, False, DeadlineCode.INDETERMINATE),
            # A non-owner at D or beyond D makes publication late.
            ({"cpu": 2, "vdp": 5}, 5, True, DeadlineCode.LATE_INPUT),
            ({"cpu": 2, "vdp": 6}, 5, True, DeadlineCode.LATE_INPUT),
            # A deadline behind owner progress is late even if VDP is behind.
            ({"cpu": 6, "vdp": 4}, 5, True, DeadlineCode.LATE_INPUT),
        )
        for progresses, instant, microstep, expected in cases:
            with self.subTest(progresses=progresses, instant=instant,
                              microstep=microstep):
                state = machine(
                    participants=("cpu", "vdp"),
                    progress_by_domain=progresses,
                )
                result = publish(
                    DeadlineBook(), state, at=instant, microstep=microstep
                )
                self.assertEqual(result.code, expected)

    def test_publication_uses_its_declared_input_class_participants(self):
        # VDP is present in the machine state but is not affected by this
        # publication class, so its later P_d does not constrain publication.
        state = machine(
            participants=("cpu", "vdp"),
            progress_by_domain={"cpu": 2, "vdp": 9},
            publication_participants=("cpu",),
            cancellation_participants=("cpu", "vdp"),
        )
        result = publish(DeadlineBook(), state, at=5)
        self.assertEqual(result.code, DeadlineCode.ACCEPTED)

    def test_publication_blocks_when_its_class_participant_is_missing(self):
        complete = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu", "vdp"),
        )
        incomplete = replace(
            complete,
            domains=(complete.domains[0],),
        )
        result = publish(DeadlineBook(), incomplete, at=10)
        self.assertEqual(result.code, DeadlineCode.BLOCKED)
        self.assertEqual(result.book, DeadlineBook())

    def test_incomplete_participants_block_before_temporal_admission(self):
        state = machine(progress=10, participants=("cpu", "vdp"))
        state = make_state(
            profile=state.profile,
            domains=[state.domains[0]],
            expected_participants=("cpu", "vdp"),
        )
        result = publish(DeadlineBook(), state, at=1)
        self.assertEqual(result.code, DeadlineCode.BLOCKED)

    def test_owner_must_be_a_nonblank_participant(self):
        result = publish(DeadlineBook(), machine(), owner=" ", at=10)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)

    def test_publication_rejects_duplicate_participant_identity(self):
        state = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=(
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(100)),
                ClockDomain("cpu", Fraction(2), horizon_local=Fraction(100)),
            ),
            expected_participants=("cpu",),
        )
        book = DeadlineBook()
        result = publish(book, state, at=10)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_publication_rejects_empty_profile_without_mutation(self):
        state = machine()
        invalid = make_state(
            profile="",
            domains=state.domains,
            expected_participants=state.expected_participants,
        )
        book = DeadlineBook()
        result = publish(book, invalid, at=10)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_identity_generation_must_increase_after_terminal_generation(self):
        first = publish(DeadlineBook(), machine(), at=10)
        cancelled = cancel_deadline(
            first.book, machine(progress=2), owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(cancelled.code, DeadlineCode.ACCEPTED)
        terminal = arbitrate_cancellations(cancelled.book).book
        second = publish(terminal, machine(), at=12, generation=2)
        stale = publish(terminal, machine(), at=12, generation=1)
        self.assertEqual(second.code, DeadlineCode.ACCEPTED)
        self.assertEqual(stale.code, DeadlineCode.INVALID_INPUT)

    def test_generation_error_precedes_participant_and_temporal_errors(self):
        first = publish(DeadlineBook(), machine(), at=10)

        incomplete = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu", "vdp"),
        )
        incomplete = replace(incomplete, domains=(incomplete.domains[0],))
        blocked_competitor = publish(
            first.book, incomplete, identity="evt", generation=1, at=10,
        )
        self.assertEqual(blocked_competitor.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(blocked_competitor.book, first.book)

        late_competitor = publish(
            first.book, machine(progress_by_domain={"cpu": 5}), identity="evt",
            generation=1, at=4,
        )
        self.assertEqual(late_competitor.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(late_competitor.book, first.book)

    def test_generation_error_precedes_invalid_participant_conversion(self):
        first = publish(DeadlineBook(), machine(), at=10)
        invalid_conversion = machine()
        invalid_conversion = replace(
            invalid_conversion,
            domains=(replace(
                invalid_conversion.domains[0],
                local_to_common=Fraction(0),
            ),),
        )
        result = publish(
            first.book, invalid_conversion, identity="evt", generation=1,
            at=10,
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, first.book)

    def test_direct_publication_enforces_finite_microstep_limit(self):
        book = DeadlineBook(max_microsteps=2)

        boundary = publish(
            book, machine(), at=5, microstep=True, microstep_level=2
        )
        self.assertEqual(boundary.code, DeadlineCode.ACCEPTED)

        for level in (3, 999):
            with self.subTest(level=level):
                rejected = publish(
                    book, machine(), at=5,
                    microstep=True, microstep_level=level,
                )
                self.assertEqual(rejected.code, DeadlineCode.RESOURCE_EXHAUSTED)
                self.assertEqual(rejected.book, book)

    def test_publication_order_permutation_preserves_causal_claim_and_dispatch(self):
        def execute(publication_order):
            book = DeadlineBook()
            instants = {"early": Fraction(5), "late": Fraction(7)}
            for identity in publication_order:
                result = publish(
                    book, machine(), identity=identity, at=instants[identity]
                )
                self.assertEqual(result.code, DeadlineCode.ACCEPTED)
                book = result.book

            closed = close_watermark(book, Fraction(7))
            self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
            self.assertEqual(
                closed.claimed, (("early", 1), ("late", 1))
            )
            book = closed.book
            for identity in ("early", "late"):
                dispatched = dispatch_deadline(
                    book, identity=identity, generation=1
                )
                self.assertEqual(dispatched.code, DeadlineCode.ACCEPTED)
                completed = complete_deadline(
                    dispatched.book, identity=identity, generation=1
                )
                self.assertEqual(completed.code, DeadlineCode.ACCEPTED)
                book = completed.book
            return tuple(sorted(
                (item.identity, item.status) for item in book.deadlines
            ))

        self.assertEqual(
            execute(("early", "late")),
            execute(("late", "early")),
        )

    def test_preconstructed_book_enforces_microstep_limit_before_claiming(self):
        for level in (0, 1, 2, 999):
            with self.subTest(level=level):
                deadline = Deadline(
                    owner="cpu",
                    identity="prebuilt",
                    generation=1,
                    at_common=Fraction(5),
                    effect_id="prebuilt-effect",
                    microstep=level,
                )
                book = DeadlineBook(
                    deadlines=(deadline,),
                    max_microsteps=2,
                )

                result = close_watermark(book, Fraction(5))

                if level <= 2:
                    self.assertEqual(result.code, DeadlineCode.ACCEPTED)
                    self.assertEqual(result.claimed, (("prebuilt", 1),))
                    self.assertEqual(
                        result.book.deadlines[0].status, DeadlineStatus.CLAIMED
                    )
                else:
                    self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
                    self.assertEqual(result.book, book)
                    self.assertEqual(result.claimed, ())
                    self.assertEqual(
                        result.book.deadlines[0].status, DeadlineStatus.SCHEDULED
                    )

    def test_publication_rejects_non_exact_or_regressed_safe_horizon(self):
        book = DeadlineBook()
        valid_state = machine(progress=2)
        for horizon in (0.5, Fraction(-1), Fraction(1)):
            with self.subTest(horizon=horizon):
                domain = replace(valid_state.domains[0], horizon_local=horizon)
                state = replace(valid_state, domains=(domain,))
                rejected = publish(book, state, at=10)
                expected = (
                    DeadlineCode.INVALID_INPUT
                    if isinstance(horizon, float)
                    else DeadlineCode.INVARIANT_VIOLATION
                )
                self.assertEqual(rejected.code, expected)
                self.assertEqual(rejected.book, book)


class R2BCancellationRaceTests(unittest.TestCase):
    def setUp(self):
        self.initial = publish(DeadlineBook(), machine(), at=10).book

    def test_cancel_frontier_includes_closed_watermark(self):
        state = machine(watermark=3)
        initial = publish(
            DeadlineBook(watermark_common=Fraction(3)), state, at=10
        ).book
        result = cancel_deadline(
            initial, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(2),
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, initial)

    def test_cancel_frontier_includes_every_participant_progress(self):
        initial_state = machine(participants=("cpu", "vdp"))
        initial = publish(DeadlineBook(), initial_state, at=10).book
        current_state = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain(
                    "cpu", Fraction(1), progress_local=Fraction(0),
                    horizon_local=Fraction(100),
                ),
                ClockDomain(
                    "vdp", Fraction(1), progress_local=Fraction(5),
                    horizon_local=Fraction(100),
                ),
            ],
            expected_participants=("cpu", "vdp"),
        )
        result = cancel_deadline(
            initial, current_state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, initial)

    def test_cancellation_uses_its_own_input_class_participants(self):
        initial_state = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu",),
            cancellation_participants=("cpu", "vdp"),
        )
        initial = publish(DeadlineBook(), initial_state, at=10)
        self.assertEqual(initial.code, DeadlineCode.ACCEPTED)
        current = machine(
            participants=("cpu", "vdp"),
            progress_by_domain={"cpu": 0, "vdp": 5},
            publication_participants=("cpu",),
            cancellation_participants=("cpu", "vdp"),
        )
        result = cancel_deadline(
            initial.book, current, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, initial.book)

    def test_cancellation_ignores_domains_outside_its_declared_class(self):
        initial_state = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu",),
            cancellation_participants=("cpu",),
        )
        initial = publish(DeadlineBook(), initial_state, at=10)
        self.assertEqual(initial.code, DeadlineCode.ACCEPTED)
        current = machine(
            participants=("cpu", "vdp"),
            progress_by_domain={"cpu": 0, "vdp": 5},
            publication_participants=("cpu",),
            cancellation_participants=("cpu",),
        )
        result = cancel_deadline(
            initial.book, current, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.ACCEPTED)

    def test_cancel_frontier_blocks_on_incomplete_participants(self):
        initial_state = machine(participants=("cpu", "vdp"))
        initial = publish(DeadlineBook(), initial_state, at=10).book
        incomplete = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[ClockDomain("cpu", Fraction(1), horizon_local=Fraction(100))],
            expected_participants=("cpu", "vdp"),
        )
        result = cancel_deadline(
            initial, incomplete, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.BLOCKED)
        self.assertEqual(result.book, initial)

    def test_cancel_frontier_blocks_when_required_participant_set_is_empty(self):
        empty = make_state(domains=[], expected_participants=[])
        result = cancel_deadline(
            self.initial, empty, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.BLOCKED)
        self.assertEqual(result.book, self.initial)

    def test_cancel_frontier_requires_owner_in_declared_and_present_participants(self):
        states = (
            machine(participants=("vdp",)),
            make_state(
                profile="SMS-NTSC-ABSTRACT",
                domains=[ClockDomain("vdp", Fraction(1), horizon_local=Fraction(100))],
                expected_participants=("cpu", "vdp"),
            ),
        )
        for state in states:
            with self.subTest(expected=state.expected_participants,
                              actual=tuple(d.domain_id for d in state.domains)):
                result = cancel_deadline(
                    self.initial, state, owner="cpu", identity="evt",
                    generation=1, at_common=Fraction(4),
                )
                self.assertEqual(result.code, DeadlineCode.BLOCKED)
                self.assertEqual(result.book, self.initial)

    def test_cancel_frontier_rejects_invalid_clock_conversion_without_mutation(self):
        initial_state = machine(participants=("cpu", "vdp"))
        initial = publish(DeadlineBook(), initial_state, at=10).book
        invalid = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(100)),
                ClockDomain("vdp", Fraction(0), horizon_local=Fraction(100)),
            ],
            expected_participants=("cpu", "vdp"),
        )
        result = cancel_deadline(
            initial, invalid, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, initial)

    def test_non_exact_clock_coordinates_are_invalid_input_before_comparison(self):
        valid = machine(participants=("cpu", "vdp"))
        initial = publish(DeadlineBook(), valid, at=10).book
        for field in ("local_to_common", "common_offset", "progress_local"):
            with self.subTest(field=field):
                domains = list(valid.domains)
                domains[1] = replace(domains[1], **{field: 1.5})
                malformed = replace(valid, domains=tuple(domains))

                published = publish_deadline(
                    DeadlineBook(), malformed, owner="cpu", identity="evt",
                    generation=1, at_common=Fraction(10), effect_id="fx",
                )
                cancelled = cancel_deadline(
                    initial, malformed, owner="cpu", identity="evt",
                    generation=1, at_common=Fraction(4),
                )

                self.assertEqual(published.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(published.book, DeadlineBook())
                self.assertEqual(cancelled.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(cancelled.book, initial)

    def test_cancel_frontier_rejects_disagreeing_watermarks_without_mutation(self):
        initial = publish(DeadlineBook(), machine(), at=10).book
        inconsistent = machine(watermark=1)
        result = cancel_deadline(
            initial, inconsistent, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, initial)

    def test_cancel_resolves_frontier_before_claimed_lifecycle_status(self):
        claimed = close_watermark(self.initial, Fraction(10)).book
        incomplete = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[ClockDomain("cpu", Fraction(1), horizon_local=Fraction(100))],
            expected_participants=("cpu", "vdp"),
            watermark_common=Fraction(10),
        )
        result = cancel_deadline(
            claimed, incomplete, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(11),
        )
        self.assertEqual(result.code, DeadlineCode.BLOCKED)
        self.assertEqual(result.book, claimed)

    def test_cancel_frontier_accepts_exact_rational_participant_conversions(self):
        state = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain("cpu", Fraction(2), progress_local=Fraction(1, 2),
                            horizon_local=Fraction(100)),
                ClockDomain("vdp", Fraction(3), progress_local=Fraction(1, 3),
                            horizon_local=Fraction(100)),
            ],
            expected_participants=("cpu", "vdp"),
        )
        initial = publish(DeadlineBook(), state, at=10).book
        result = cancel_deadline(
            initial, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(2),
        )
        self.assertEqual(result.code, DeadlineCode.ACCEPTED)
        self.assertEqual(result.book.pending_cancellations[0].at_common,
                         Fraction(2))

    def test_cancel_at_or_before_admission_frontier_is_late(self):
        result = cancel_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt", generation=1,
            at_common=Fraction(2),
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)

    def test_cancel_at_deadline_without_causal_relation_is_indeterminate(self):
        state = machine(progress=2)
        result = cancel_deadline(
            self.initial, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(10),
        )
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE, "R2B-MUTATION: C_equals_D_unknown_is_not_late_input")
        self.assertEqual(result.book, self.initial)

    def test_cancel_at_deadline_requires_registered_profile_relation(self):
        microstep_only_book = publish(
            DeadlineBook(), machine(), at=10,
            microstep=True, microstep_level=2,
        ).book
        microstep_only = cancel_deadline(
            microstep_only_book, machine(progress=2), owner="cpu",
            identity="evt", generation=1, at_common=Fraction(10),
            microstep_level=1,
        )
        self.assertEqual(microstep_only.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(microstep_only.book, microstep_only_book)

        publish_state = phase_fixture(progress=0)
        cancel_state = phase_fixture(progress=2)
        phase_deadline = publish(
            DeadlineBook(), publish_state, at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=2, phase_evidence="deadline-a",
        ).book
        phase_before = cancel_deadline(
            phase_deadline, cancel_state, owner="cpu",
            identity="evt", generation=1, at_common=Fraction(10),
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="cancel-c",
        )
        self.assertEqual(phase_before.code, DeadlineCode.ACCEPTED)
        blocked = close_watermark(phase_before.book, Fraction(10), cancel_state)
        self.assertEqual(blocked.code, DeadlineCode.BLOCKED)
        self.assertEqual(blocked.book, phase_before.book)
        arbitrated = arbitrate_cancellations(phase_before.book, cancel_state)
        self.assertEqual(arbitrated.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            arbitrated.book.deadlines[0].status, DeadlineStatus.CANCELLED
        )
        closed = close_watermark(arbitrated.book, Fraction(10), cancel_state)
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        self.assertEqual(closed.claimed, ())

        phase_after = cancel_deadline(
            phase_deadline, cancel_state, owner="cpu",
            identity="evt", generation=1, at_common=Fraction(10),
            phase_relation_id="sms-deadline-order",
            phase_order=3, phase_evidence="cancel-c",
        )
        self.assertEqual(phase_after.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(phase_after.book, phase_deadline)

    def test_phase_evidence_ids_differ_but_same_profile_relation_is_comparable(self):
        state = phase_fixture()
        left = publish(
            DeadlineBook(), state, identity="left", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="deadline-a",
        ).book
        right = publish(
            left, state, identity="right", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=2, phase_evidence="deadline-b",
        ).book
        closed = close_watermark(right, Fraction(10), state)
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            closed.claimed, (("left", 1), ("right", 1))
        )


    def test_cancel_admission_frontier_precedes_same_instant_microstep_order(self):
        deadline = publish(
            DeadlineBook(), machine(progress=10), at=10,
            microstep=True, microstep_level=2,
        ).book
        rejected = cancel_deadline(
            deadline, machine(progress=10), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(10), microstep_level=1,
            phase_relation_id="not-registered",
            phase_order=1, phase_evidence="not-registered-evidence",
        )
        self.assertEqual(rejected.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(rejected.book, deadline)

    def test_cancellation_microstep_obeys_finite_book_limit(self):
        book = DeadlineBook(max_microsteps=2)
        deadline = publish(
            book, machine(), at=10, microstep=True, microstep_level=2
        ).book

        rejected = cancel_deadline(
            deadline, machine(progress=2), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(8), microstep_level=3,
        )
        self.assertEqual(rejected.code, DeadlineCode.RESOURCE_EXHAUSTED)
        self.assertEqual(rejected.book, deadline)

        preconstructed = DeadlineBook(
            deadlines=(
                replace(deadline.deadlines[0],
                        status=DeadlineStatus.CANCEL_PENDING),
            ),
            pending_cancellations=(
                Cancellation(
                    "cpu", "evt", 1, Fraction(8), microstep_level=3
                ),
            ),
            max_microsteps=2,
        )
        invalid = arbitrate_cancellations(preconstructed)
        self.assertEqual(invalid.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(invalid.book, preconstructed)

    def test_cancel_at_deadline_before_watermark_without_causal_relation_is_indeterminate(self):
        state = machine(progress=2, watermark=9)
        book = DeadlineBook(
            deadlines=self.initial.deadlines,
            watermark_common=Fraction(9),
        )
        result = cancel_deadline(
            book, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(10),
        )
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, book)

    def test_cancel_at_deadline_when_watermark_is_closed_is_late(self):
        for watermark in (Fraction(10), Fraction(11)):
            with self.subTest(watermark=watermark):
                state = machine(progress=2, watermark=watermark)
                book = DeadlineBook(
                    deadlines=(
                        replace(
                            self.initial.deadlines[0],
                            status=DeadlineStatus.CLAIMED,
                        ),
                    ),
                    watermark_common=watermark,
                )
                result = cancel_deadline(
                    book, state, owner="cpu", identity="evt", generation=1,
                    at_common=Fraction(10),
                )
                self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
                self.assertEqual(result.book, book)

    def test_cancel_before_deadline_but_after_watermark_closed_is_late(self):
        state = machine(progress=2, watermark=10)
        book = DeadlineBook(
            deadlines=(
                replace(
                    self.initial.deadlines[0],
                    status=DeadlineStatus.CLAIMED,
                ),
            ),
            watermark_common=Fraction(10),
        )
        result = cancel_deadline(
            book, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(9),
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, book)

    def test_cancel_after_deadline_is_late_even_if_dispatch_is_delayed(self):
        result = cancel_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt", generation=1,
            at_common=Fraction(11),
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, self.initial)

    def test_preconstructed_pending_cancellation_must_precede_deadline(self):
        deadline = replace(
            self.initial.deadlines[0], status=DeadlineStatus.CANCEL_PENDING
        )
        for cancel_at, watermark, expected in (
            (Fraction(10), None, DeadlineCode.INDETERMINATE),
            (Fraction(10), Fraction(10), DeadlineCode.LATE_INPUT),
            (Fraction(11), None, DeadlineCode.LATE_INPUT),
            (Fraction(9), Fraction(10), DeadlineCode.INVARIANT_VIOLATION),
            (Fraction(9), Fraction(11), DeadlineCode.INVARIANT_VIOLATION),
        ):
            with self.subTest(cancel_at=cancel_at, watermark=watermark):
                book = DeadlineBook(
                    deadlines=(deadline,),
                    watermark_common=watermark,
                    pending_cancellations=(
                        Cancellation("cpu", "evt", 1, cancel_at),
                    ),
                )
                for result in (
                    arbitrate_cancellations(book),
                    close_watermark(book, Fraction(10)),
                ):
                    self.assertEqual(result.code, expected, "R2B-MUTATION: C_equals_D_is_not_strictly_before_deadline")
                    self.assertEqual(result.book, book)
                    self.assertEqual(result.claimed, ())

    def test_admitted_cancel_blocks_watermark_until_arbitrated(self):
        admitted = cancel_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(admitted.code, DeadlineCode.ACCEPTED)
        blocked = close_watermark(admitted.book, Fraction(10))
        self.assertEqual(blocked.code, DeadlineCode.BLOCKED)
        arbitrated = arbitrate_cancellations(admitted.book)
        closed = close_watermark(arbitrated.book, Fraction(10))
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            closed.book.deadlines[0].status, DeadlineStatus.CANCELLED
        )
        self.assertEqual(closed.claimed, ())

    def test_cancel_after_watermark_closed_does_not_suppress_claim(self):
        claimed = close_watermark(self.initial, Fraction(10))
        self.assertEqual(claimed.book.deadlines[0].status, DeadlineStatus.CLAIMED)
        late = cancel_deadline(
            claimed.book, machine(progress=2, watermark=10), owner="cpu", identity="evt", generation=1,
            at_common=Fraction(11),
        )
        self.assertEqual(late.code, DeadlineCode.LATE_INPUT)
        dispatched = dispatch_deadline(
            claimed.book, identity="evt", generation=1
        )
        self.assertEqual(dispatched.book.deadlines[0].status,
                         DeadlineStatus.DISPATCHED)
        repeated = dispatch_deadline(
            dispatched.book, identity="evt", generation=1
        )
        self.assertEqual(repeated.code, DeadlineCode.ACCEPTED)
        self.assertEqual(repeated.book, dispatched.book)

    def test_old_generation_cannot_dispatch_after_replacement(self):
        admitted = cancel_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        terminal = arbitrate_cancellations(admitted.book).book
        replacement = publish(terminal, machine(), at=12, generation=2)
        claimed = close_watermark(replacement.book, Fraction(12))
        stale = dispatch_deadline(
            claimed.book, identity="evt", generation=1
        )
        current = dispatch_deadline(
            stale.book, identity="evt", generation=2
        )
        self.assertEqual(stale.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(current.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            next(d for d in current.book.deadlines if d.generation == 1).status,
            DeadlineStatus.CANCELLED,
        )

    def test_cancellation_rejects_non_exact_or_regressed_safe_horizon(self):
        valid_state = machine(progress=2)
        for horizon in (0.5, Fraction(-1), Fraction(1)):
            with self.subTest(horizon=horizon):
                domain = replace(valid_state.domains[0], horizon_local=horizon)
                state = replace(valid_state, domains=(domain,))
                rejected = cancel_deadline(
                    self.initial, state, owner="cpu", identity="evt",
                    generation=1, at_common=Fraction(4),
                )
                expected = (
                    DeadlineCode.INVALID_INPUT
                    if isinstance(horizon, float)
                    else DeadlineCode.INVARIANT_VIOLATION
                )
                self.assertEqual(rejected.code, expected)
                self.assertEqual(rejected.book, self.initial)

    def test_publication_rejects_global_horizon_behind_watermark(self):
        state = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(10)),
                ClockDomain("vdp", Fraction(1), horizon_local=Fraction(30)),
            ],
            expected_participants=("cpu", "vdp"),
            watermark_common=Fraction(20),
        )
        book = DeadlineBook(watermark_common=Fraction(20))
        rejected = publish(book, state, at=30)
        self.assertEqual(rejected.code, DeadlineCode.INVARIANT_VIOLATION)
        self.assertEqual(rejected.book, book)

    def test_cancellation_rejects_global_horizon_behind_watermark(self):
        initial_state = machine(participants=("cpu", "vdp"))
        initial = publish(DeadlineBook(), initial_state, at=30).book
        inconsistent = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(10)),
                ClockDomain("vdp", Fraction(1), horizon_local=Fraction(30)),
            ],
            expected_participants=("cpu", "vdp"),
            watermark_common=Fraction(20),
        )
        book = replace(initial, watermark_common=Fraction(20))
        rejected = cancel_deadline(
            book, inconsistent, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(25),
        )
        self.assertEqual(rejected.code, DeadlineCode.INVARIANT_VIOLATION)
        self.assertEqual(rejected.book, book)

    def test_cancellation_detects_known_horizon_violation_before_incomplete_block(self):
        initial_state = machine(participants=("cpu", "vdp"))
        initial = publish(DeadlineBook(), initial_state, at=30).book
        incomplete = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=[
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(10)),
            ],
            expected_participants=("cpu", "vdp"),
            watermark_common=Fraction(20),
        )
        book = replace(initial, watermark_common=Fraction(20))
        rejected = cancel_deadline(
            book, incomplete, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(25),
        )
        self.assertEqual(rejected.code, DeadlineCode.INVARIANT_VIOLATION)
        self.assertEqual(rejected.book, book)

    def test_deadline_admission_rejects_obligation_inconsistent_reference_state(self):
        cases = (
            (Fraction(0), Fraction(5), Fraction(5)),
            (Fraction(6), None, Fraction(5)),
        )
        for progress, watermark, obligation_time in cases:
            with self.subTest(progress=progress, watermark=watermark):
                initial_book = DeadlineBook(watermark_common=watermark)
                initial_state = machine(progress=0, watermark=watermark)
                scheduled = publish(initial_book, initial_state, at=10).book
                inconsistent = make_state(
                    profile="SMS-NTSC-ABSTRACT",
                    domains=(
                        ClockDomain(
                            "cpu", Fraction(1), progress_local=progress,
                            horizon_local=Fraction(100),
                        ),
                    ),
                    expected_participants=("cpu",),
                    watermark_common=watermark,
                    obligations=(
                        Obligation(
                            "pending", "cpu", obligation_time, resolved=False
                        ),
                    ),
                )

                publication = publish(initial_book, inconsistent, at=12)
                cancellation = cancel_deadline(
                    scheduled, inconsistent, owner="cpu", identity="evt",
                    generation=1, at_common=Fraction(8),
                )

                self.assertEqual(
                    publication.code, DeadlineCode.INVARIANT_VIOLATION
                )
                self.assertEqual(publication.book, initial_book)
                self.assertEqual(
                    cancellation.code, DeadlineCode.INVARIANT_VIOLATION
                )
                self.assertEqual(cancellation.book, scheduled)


class R2BReplacementTests(unittest.TestCase):
    def setUp(self):
        self.initial = publish(DeadlineBook(), machine(), at=10).book

    def test_replacement_validates_descriptor_before_temporal_admission(self):
        invalid_descriptors = (
            {"new_generation": -1, "new_effect_id": "valid-effect"},
            {"new_generation": 2, "new_effect_id": ""},
            {"new_generation": True, "new_effect_id": "valid-effect"},
            {"new_generation": 2, "new_effect_id": "valid-effect",
             "new_microstep_level": True},
        )
        for descriptor in invalid_descriptors:
            with self.subTest(descriptor=descriptor):
                result = replace_deadline(
                    self.initial, machine(progress=2), owner="cpu", identity="evt",
                    generation=1, cancel_at=Fraction(4),
                    new_generation=descriptor["new_generation"],
                    new_at_common=Fraction(15),
                    new_effect_id=descriptor["new_effect_id"],
                    new_microstep_level=descriptor.get("new_microstep_level", 0),
                )
                self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(result.book, self.initial)
                self.assertEqual(result.book.deadlines[0].status, DeadlineStatus.SCHEDULED)

    def test_replacement_rejects_new_generation_not_after_cancel_time(self):
        for new_at, expected in (
            (Fraction(3), DeadlineCode.LATE_INPUT),
            (Fraction(4), DeadlineCode.INDETERMINATE),
        ):
            with self.subTest(new_at=new_at):
                result = replace_deadline(
                    self.initial, machine(progress=2), owner="cpu", identity="evt",
                    generation=1, cancel_at=Fraction(4), new_generation=2,
                    new_at_common=new_at, new_effect_id="retroactive-replacement",
                )
                self.assertEqual(result.code, expected)
                self.assertEqual(result.book, self.initial)

    def test_replacement_commits_predecessor_and_successor_in_one_transition(self):
        result = replace_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt", generation=1,
            cancel_at=Fraction(4), new_generation=2, new_at_common=Fraction(12),
            new_effect_id="replacement-effect",
        )
        self.assertEqual(result.code, DeadlineCode.ACCEPTED)
        old = next(d for d in result.book.deadlines if d.generation == 1)
        new = next(d for d in result.book.deadlines if d.generation == 2)
        self.assertEqual(old.status, DeadlineStatus.CANCELLED)
        self.assertEqual(new.status, DeadlineStatus.SCHEDULED)
        self.assertEqual(result.book.pending_cancellations, ())
        self.assertIsNone(result.book.watermark_common)

    def test_replacement_blocks_on_incomplete_class_participants(self):
        initial_state = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu",),
            replacement_participants=("cpu", "vdp"),
        )
        initial = publish(DeadlineBook(), initial_state, at=10).book
        incomplete = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=(
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(100)),
            ),
            expected_participants=("cpu", "vdp"),
            input_participants=(
                ("deadline_cancel", ("cpu",)),
                ("deadline_publish", ("cpu",)),
                ("deadline_replace", ("cpu", "vdp")),
            ),
        )
        rejected = replace_deadline(
            initial, incomplete, owner="cpu", identity="evt", generation=1,
            cancel_at=Fraction(6), new_generation=2, new_at_common=Fraction(12),
            new_effect_id="replacement-effect",
        )
        self.assertEqual(rejected.code, DeadlineCode.BLOCKED)
        self.assertEqual(rejected.book, initial)

    def test_replacement_rejects_incomparable_participant_conversion(self):
        initial_state = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu",),
            replacement_participants=("cpu", "vdp"),
        )
        initial = publish(DeadlineBook(), initial_state, at=10).book
        incomparable = make_state(
            profile="SMS-NTSC-ABSTRACT",
            domains=(
                ClockDomain("cpu", Fraction(1), horizon_local=Fraction(100)),
                ClockDomain("vdp", Fraction(0), horizon_local=Fraction(100)),
            ),
            expected_participants=("cpu", "vdp"),
            input_participants=(
                ("deadline_cancel", ("cpu",)),
                ("deadline_publish", ("cpu",)),
                ("deadline_replace", ("cpu", "vdp")),
            ),
        )
        rejected = replace_deadline(
            initial, incomparable, owner="cpu", identity="evt", generation=1,
            cancel_at=Fraction(6), new_generation=2, new_at_common=Fraction(12),
            new_effect_id="replacement-effect",
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.book, initial)

    def test_replacement_admission_precedes_invalid_causal_metadata(self):
        rejected = replace_deadline(
            self.initial, machine(progress=4), owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(4), new_generation=2,
            new_at_common=Fraction(12), new_effect_id="replacement-effect",
            cancel_phase_relation_id="not-registered",
            cancel_phase_order=1, cancel_phase_evidence="not-registered-evidence",
        )
        self.assertEqual(rejected.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(rejected.book, self.initial)

    def test_replacement_has_strict_admission_and_own_participant_set(self):
        initial_state = machine(
            participants=("cpu", "vdp"),
            publication_participants=("cpu",),
            cancellation_participants=("cpu",),
            replacement_participants=("cpu", "vdp"),
        )
        initial = publish(DeadlineBook(), initial_state, at=10).book
        current_state = machine(
            participants=("cpu", "vdp"),
            progress_by_domain={"cpu": 0, "vdp": 5},
            publication_participants=("cpu",),
            cancellation_participants=("cpu",),
            replacement_participants=("cpu", "vdp"),
        )
        rejected = replace_deadline(
            initial, current_state, owner="cpu", identity="evt", generation=1,
            cancel_at=Fraction(4), new_generation=2, new_at_common=Fraction(12),
            new_effect_id="replacement-effect",
        )
        self.assertEqual(rejected.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(rejected.book, initial)

    def test_replacement_c_equal_d_requires_registered_profile_order(self):
        publish_state = phase_fixture(progress=0)
        replacement_state = phase_fixture(progress=2)
        initial = publish(
            DeadlineBook(), publish_state, at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=2, phase_evidence="deadline-a",
        ).book
        admitted = replace_deadline(
            initial, replacement_state, owner="cpu", identity="evt", generation=1,
            cancel_at=Fraction(10), new_generation=2, new_at_common=Fraction(12),
            new_effect_id="replacement-effect",
            cancel_phase_relation_id="sms-deadline-order",
            cancel_phase_order=1, cancel_phase_evidence="cancel-c",
        )
        self.assertEqual(admitted.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            next(d for d in admitted.book.deadlines if d.generation == 1).status,
            DeadlineStatus.CANCELLED,
        )
        self.assertEqual(
            next(d for d in admitted.book.deadlines if d.generation == 2).status,
            DeadlineStatus.SCHEDULED,
        )

    def test_replacement_c_equal_d_after_claim_is_late(self):
        publish_state = phase_fixture(progress=0)
        replacement_state = phase_fixture(progress=2)
        initial = publish(
            DeadlineBook(), publish_state, at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=2, phase_evidence="deadline-a",
        ).book
        rejected = replace_deadline(
            initial, replacement_state, owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(10), new_generation=2,
            new_at_common=Fraction(12), new_effect_id="replacement-effect",
            cancel_phase_relation_id="sms-deadline-order",
            cancel_phase_order=3, cancel_phase_evidence="cancel-c",
        )
        self.assertEqual(rejected.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(rejected.book, initial)

    def test_replacement_at_closed_watermark_is_late_before_phase_order(self):
        initial = publish(DeadlineBook(), machine(), at=10).book
        closed = close_watermark(initial, Fraction(10), machine())
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        replacement_state = machine(progress=2, watermark=10)
        rejected = replace_deadline(
            closed.book, replacement_state, owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(10), new_generation=2,
            new_at_common=Fraction(12), new_effect_id="replacement-effect",
            cancel_phase_relation_id="not-registered",
            cancel_phase_order=1, cancel_phase_evidence="not-registered-evidence",
        )
        self.assertEqual(rejected.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(rejected.book, closed.book)

    def test_replacement_c_equal_d_without_relation_is_indeterminate(self):
        rejected = replace_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(10), new_generation=2,
            new_at_common=Fraction(12), new_effect_id="replacement-effect",
            cancel_microstep_level=1,
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.book, self.initial)

    def test_replacement_rejects_invalid_successor_evidence_atomically(self):
        rejected = replace_deadline(
            self.initial, phase_fixture(progress=2), owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(4), new_generation=2,
            new_at_common=Fraction(12), new_effect_id="replacement-effect",
            new_phase_relation_id="unknown-relation",
            new_phase_order=2, new_phase_evidence="deadline-b",
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.book, self.initial)

    def test_rejected_replacement_does_not_cancel_original_generation(self):
        result = replace_deadline(
            self.initial, machine(progress=20), owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(4), new_generation=2,
            new_at_common=Fraction(15), new_effect_id="invalid-replacement",
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, self.initial)
        self.assertEqual(result.book.deadlines[0].status, DeadlineStatus.SCHEDULED)



class R2BCausalTieTests(unittest.TestCase):
    def setUp(self):
        self.initial = publish(DeadlineBook(), machine(), at=10).book

    def test_close_watermark_rejects_deadline_equal_to_existing_watermark(self):
        scheduled = publish(DeadlineBook(), machine(), at=5).book
        inconsistent = replace(scheduled, watermark_common=Fraction(5))
        result = close_watermark(inconsistent, Fraction(6))
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, inconsistent)
        self.assertEqual(result.claimed, ())

    def test_close_watermark_rejects_scheduled_deadline_behind_existing_watermark(self):
        scheduled = publish(DeadlineBook(), machine(), at=4).book
        inconsistent = replace(scheduled, watermark_common=Fraction(5))

        result = close_watermark(inconsistent, Fraction(6))

        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, inconsistent)
        self.assertEqual(result.claimed, ())

    def test_arbitration_rejects_orphan_and_owner_mismatched_cancellations(self):
        admitted = cancel_deadline(
            self.initial, machine(progress=2), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(4),
        ).book
        wrong_owner = replace(
            admitted,
            pending_cancellations=(
                replace(admitted.pending_cancellations[0], owner="vdp"),
            ),
        )
        orphan = DeadlineBook(
            pending_cancellations=(
                Cancellation("cpu", "missing", 1, Fraction(4)),
            )
        )
        missing_request = replace(admitted, pending_cancellations=())
        for inconsistent in (wrong_owner, orphan, missing_request):
            with self.subTest(book=inconsistent):
                result = arbitrate_cancellations(inconsistent)
                self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(result.book, inconsistent)
                self.assertEqual(
                    next((d.status for d in inconsistent.deadlines), None),
                    next((d.status for d in result.book.deadlines), None),
                )

    def test_noncommutative_unknown_tie_does_not_close_watermark(self):
        book = publish(DeadlineBook(), machine(), identity="a", at=10).book
        book = publish(book, machine(), identity="b", at=10).book
        result = close_watermark(book, Fraction(10))
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertIsNone(result.book.watermark_common)
        self.assertTrue(all(d.status is DeadlineStatus.SCHEDULED
                            for d in result.book.deadlines))

    def test_commutative_tie_is_invariant_to_publication_and_dispatch_order(self):
        def make(publication_order, dispatch_order):
            book = DeadlineBook()
            for identity in publication_order:
                book = publish(
                    book, machine(), identity=identity, at=10,
                    commutative=True,
                ).book
            closed = close_watermark(book, Fraction(10))
            self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
            book = closed.book
            for identity in dispatch_order:
                dispatched = dispatch_deadline(
                    book, identity=identity, generation=1
                )
                self.assertEqual(dispatched.code, DeadlineCode.ACCEPTED)
                completed = complete_deadline(
                    dispatched.book, identity=identity, generation=1
                )
                self.assertEqual(completed.code, DeadlineCode.ACCEPTED)
                book = completed.book
            final_states = tuple(sorted(
                (item.identity, item.status) for item in book.deadlines
            ))
            return closed.claimed, final_states

        left = make(("a", "b"), ("a", "b"))
        right = make(("b", "a"), ("b", "a"))
        self.assertEqual(left, right)
        self.assertEqual(left[0], (("a", 1), ("b", 1)))

    def test_explicit_distinct_profile_phases_ignore_insertion_order(self):
        state = phase_fixture()

        def make(order):
            book = DeadlineBook()
            values = {"later": (2, "deadline-b"), "earlier": (1, "deadline-a")}
            for identity in order:
                phase_order, evidence = values[identity]
                book = publish(
                    book, state, identity=identity, at=10,
                    phase_relation_id="sms-deadline-order",
                    phase_order=phase_order, phase_evidence=evidence,
                ).book
            return close_watermark(book, Fraction(10), state)

        left = make(("later", "earlier"))
        right = make(("earlier", "later"))
        self.assertEqual(left.code, DeadlineCode.ACCEPTED)
        self.assertEqual(left.claimed, right.claimed)
        self.assertEqual(left.claimed, (("earlier", 1), ("later", 1)))

    def test_same_profile_phase_noncommutative_tie_remains_indeterminate(self):
        state = phase_fixture()
        book = publish(
            DeadlineBook(), state, identity="a", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="deadline-a",
        ).book
        book = publish(
            book, state, identity="b", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="deadline-b",
        ).book
        result = close_watermark(book, Fraction(10), state)
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, book)

    def test_valid_but_incompatible_profile_relations_are_indeterminate(self):
        base = phase_fixture()
        relation_b = PhaseRelation(
            relation_id="sms-other-order",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="SMS-NTSC-ABSTRACT-R2-1",
            scopes=frozenset({"deadline_watermark_group", "deadline_cancel_claim"}),
            source_domains=frozenset({"vdp"}),
            phases=frozenset({1, 2, 3}),
            precedes=frozenset({(1, 2), (1, 3), (2, 3)}),
        )
        binding_b = PhaseEvidenceBinding(
            evidence_id="other-evidence",
            relation_id=relation_b.relation_id,
            profile=relation_b.profile,
            profile_revision=relation_b.profile_revision,
            scopes=relation_b.scopes,
            source="independent synthetic relation",
            source_domain="vdp",
        )
        state = machine(
            phase_relations=base.phase_relations + (relation_b,),
            phase_evidence_bindings=base.phase_evidence_bindings + (binding_b,),
        )
        book = publish(
            DeadlineBook(), state, identity="a", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="deadline-a",
        ).book
        book = publish(
            book, state, identity="b", at=10,
            phase_relation_id="sms-other-order",
            phase_order=2, phase_evidence="other-evidence",
        ).book
        result = close_watermark(book, Fraction(10), state)
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, book)

    def test_phase_relation_revision_change_rejects_stale_event_reference(self):
        old_state = phase_fixture()
        old_book = publish(
            DeadlineBook(), old_state, identity="old", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="deadline-a",
        ).book
        new_revision = "SMS-NTSC-ABSTRACT-PROFILE-2"
        new_relation = replace(
            old_state.phase_relations[0], profile_revision=new_revision
        )
        new_bindings = tuple(
            replace(item, profile_revision=new_revision)
            for item in old_state.phase_evidence_bindings
        )
        new_state = make_state(
            profile=old_state.profile,
            profile_revision=new_revision,
            domains=old_state.domains,
            expected_participants=old_state.expected_participants,
            input_participants=old_state.input_participants,
            phase_relations=(new_relation,),
            phase_evidence_bindings=new_bindings,
        )
        new_book = publish(
            old_book, new_state, identity="new", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=2, phase_evidence="deadline-b",
        ).book
        result = close_watermark(new_book, Fraction(10), new_state)
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, new_book)

    def test_partial_profile_relation_cannot_order_noncommutative_pair(self):
        base = phase_fixture()
        partial = PhaseRelation(
            relation_id="sms-partial-order",
            profile="SMS-NTSC-ABSTRACT",
            profile_revision="SMS-NTSC-ABSTRACT-R2-1",
            scopes=frozenset({"deadline_watermark_group", "deadline_cancel_claim"}),
            source_domains=frozenset({"cpu"}),
            phases=frozenset({1, 2, 3}),
            precedes=frozenset({(1, 2)}),
        )
        bindings = tuple(
            PhaseEvidenceBinding(
                evidence_id=f"partial-{suffix}",
                relation_id=partial.relation_id,
                profile=partial.profile,
                profile_revision=partial.profile_revision,
                scopes=partial.scopes,
                source="partial-order fixture",
                source_domain="cpu",
            )
            for suffix in ("one", "three")
        )
        state = machine(
            phase_relations=base.phase_relations + (partial,),
            phase_evidence_bindings=base.phase_evidence_bindings + bindings,
        )
        book = publish(
            DeadlineBook(), state, identity="one", at=10,
            phase_relation_id=partial.relation_id,
            phase_order=1, phase_evidence="partial-one",
        ).book
        book = publish(
            book, state, identity="three", at=10,
            phase_relation_id=partial.relation_id,
            phase_order=3, phase_evidence="partial-three",
        ).book
        result = close_watermark(book, Fraction(10), state)
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, book)

    def test_phase_evidence_source_domain_must_be_profile_declared(self):
        base = phase_fixture()
        invalid_binding = replace(
            base.phase_evidence_bindings[0], source_domain="vdp"
        )
        state = machine(
            phase_relations=base.phase_relations,
            phase_evidence_bindings=(invalid_binding,) + base.phase_evidence_bindings[1:],
        )
        initial = DeadlineBook()
        rejected = publish(
            initial, state, identity="invalid-domain", at=10,
            phase_relation_id="sms-deadline-order",
            phase_order=1, phase_evidence="deadline-a",
        )
        self.assertEqual(rejected.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(rejected.book, initial)

    def test_invalid_phase_relation_reference_is_rejected_without_mutation(self):
        state = phase_fixture()
        book = publish(DeadlineBook(), state, at=10).book
        rejected = publish(
            book, state, identity="invalid", at=10,
            phase_relation_id="not-registered",
            phase_order=2, phase_evidence="deadline-b",
        )
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.book, book)


class R2BMicrostepTests(unittest.TestCase):
    def test_commutative_same_instant_microsteps_need_no_causal_precedence(self):
        first = schedule_microstep(
            DeadlineBook(), owner="cpu", identity="root", generation=1,
            at_common=Fraction(5), effect_id="root-effect",
            current_microstep=0, commutative=True,
        )
        child = schedule_microstep(
            first.book, owner="cpu", identity="child", generation=1,
            at_common=Fraction(5), effect_id="child-effect",
            current_microstep=first.book.deadlines[0].microstep,
            commutative=True,
        )
        self.assertEqual(first.code, DeadlineCode.ACCEPTED)
        self.assertEqual(child.code, DeadlineCode.ACCEPTED)
        self.assertEqual(
            tuple(item.microstep for item in child.book.deadlines), (1, 2)
        )

    def test_same_instant_child_preserves_an_earlier_closed_watermark(self):
        book = DeadlineBook(watermark_common=Fraction(5))
        result = schedule_microstep(
            book, owner="cpu", identity="child", generation=1,
            at_common=Fraction(10), effect_id="child-effect",
            current_microstep=0, commutative=True,
        )
        self.assertEqual(result.code, DeadlineCode.ACCEPTED)
        self.assertEqual(result.book.watermark_common, Fraction(5))
        self.assertEqual(result.book.deadlines[0].microstep, 1)

    def test_same_instant_child_at_closed_watermark_is_late_without_mutation(self):
        book = DeadlineBook(watermark_common=Fraction(5))
        result = schedule_microstep(
            book, owner="cpu", identity="child", generation=1,
            at_common=Fraction(5), effect_id="child-effect",
            current_microstep=0,
        )
        self.assertEqual(result.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(result.book, book)

    def test_distinct_numeric_microsteps_without_parent_are_indeterminate(self):
        book = DeadlineBook()
        result = schedule_microstep(
            book, owner="cpu", identity="root", generation=1,
            at_common=Fraction(5), effect_id="root-effect",
            current_microstep=0, commutative=False,
        )
        self.assertEqual(result.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(result.book, book)

    def test_commutative_microstep_insertion_permutation_is_invariant(self):
        def close_in_order(order):
            book = DeadlineBook()
            for identity, level in order:
                result = schedule_microstep(
                    book, owner="cpu", identity=identity, generation=1,
                    at_common=Fraction(10), effect_id=f"effect:{identity}",
                    current_microstep=level - 1, commutative=True,
                )
                self.assertEqual(result.code, DeadlineCode.ACCEPTED)
                book = result.book
            closed = close_watermark(book, Fraction(10))
            self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
            return closed.claimed

        forward = close_in_order((("a", 1), ("b", 2)))
        reverse = close_in_order((("b", 2), ("a", 1)))
        self.assertEqual(forward, (("a", 1), ("b", 1)))
        self.assertEqual(reverse, forward)

    def test_close_watermark_rejects_unrelated_noncommutative_microstep_levels(self):
        state = machine()
        first = publish_deadline(
            DeadlineBook(), state, owner="cpu", identity="root", generation=1,
            at_common=Fraction(10), effect_id="root-effect",
            microstep=True, microstep_level=1,
        )
        second = publish_deadline(
            first.book, state, owner="cpu", identity="independent", generation=1,
            at_common=Fraction(10), effect_id="independent-effect",
            microstep=True, microstep_level=2,
        )
        self.assertEqual(first.code, DeadlineCode.ACCEPTED)
        self.assertEqual(second.code, DeadlineCode.ACCEPTED)
        rejected = close_watermark(second.book, Fraction(10), state)
        self.assertEqual(rejected.code, DeadlineCode.INDETERMINATE)
        self.assertEqual(rejected.book, second.book)

    def test_microstep_limit_is_explicit_and_does_not_mutate(self):
        book = DeadlineBook(max_microsteps=2)
        first = schedule_microstep(
            book, owner="cpu", identity="one", generation=1,
            at_common=Fraction(5), effect_id="one",
            current_microstep=0, commutative=True,
        )
        second = schedule_microstep(
            first.book, owner="cpu", identity="two", generation=1,
            at_common=Fraction(5), effect_id="two",
            current_microstep=1, commutative=True,
        )
        before = second.book
        exhausted = schedule_microstep(
            second.book, owner="cpu", identity="three", generation=1,
            at_common=Fraction(5), effect_id="three",
            current_microstep=2,
        )
        self.assertEqual(exhausted.code, DeadlineCode.RESOURCE_EXHAUSTED)
        self.assertEqual(exhausted.book, before)

    def test_invalid_microstep_descriptors_are_invalid_input_without_exception(self):
        book = DeadlineBook()
        cases = (
            {"owner": []},
            {"identity": []},
            {"generation": True},
            {"effect_id": []},
            {"at_common": 5.0},
            {"current_microstep": -1},
            {"current_microstep": 0.5},
            {"commutative": 1},
        )
        for overrides in cases:
            with self.subTest(overrides=overrides):
                arguments = {
                    "owner": "cpu",
                    "identity": "child",
                    "generation": 1,
                    "at_common": Fraction(5),
                    "effect_id": "child-effect",
                    "current_microstep": 0,
                    "commutative": False,
                }
                arguments.update(overrides)
                result = schedule_microstep(book, **arguments)
                self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(result.book, book)

    def test_active_deadline_view_is_stable_and_excludes_cancelled(self):
        book = publish(DeadlineBook(), machine(), identity="z", at=12).book
        book = publish(book, machine(), identity="a", at=10).book
        cancelled = cancel_deadline(
            book, machine(progress=2), owner="cpu", identity="z", generation=1,
            at_common=Fraction(4),
        )
        terminal = arbitrate_cancellations(cancelled.book).book
        self.assertEqual(
            tuple(item.identity for item in active_deadlines(terminal)),
            ("a",),
        )


class R2BStructuralValidationTests(unittest.TestCase):
    def test_publication_rejects_non_clock_domain_before_reading_identity(self):
        state = replace(machine(), domains=(object(),))
        book = DeadlineBook()
        result = publish(book, state)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_publication_rejects_malformed_expected_participant_container(self):
        state = replace(machine(), expected_participants=[[]])
        book = DeadlineBook()
        result = publish(book, state)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_cancellation_rejects_non_clock_domain_before_reading_identity(self):
        initial = publish(DeadlineBook(), machine(), at=10).book
        state = replace(machine(progress=2), domains=(object(),))
        result = cancel_deadline(
            initial, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, initial)

    def test_cancellation_rejects_malformed_expected_participant_container(self):
        initial = publish(DeadlineBook(), machine(), at=10).book
        state = replace(machine(progress=2), expected_participants=[[]])
        result = cancel_deadline(
            initial, state, owner="cpu", identity="evt", generation=1,
            at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, initial)

    def test_publication_rejects_non_deadline_book_without_dereference(self):
        result = publish(None, machine())
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertIsNone(result.book)

    def test_cancellation_rejects_non_deadline_book_before_lookup(self):
        result = cancel_deadline(
            None, machine(progress=2), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertIsNone(result.book)

    def test_publication_rejects_malformed_deadline_entries(self):
        book = DeadlineBook(deadlines=(object(),))
        result = publish(book, machine())
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_cancellation_rejects_malformed_pending_cancellation_entries(self):
        book = DeadlineBook(pending_cancellations=(object(),))
        result = cancel_deadline(
            book, machine(progress=2), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(4),
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_dispatch_and_completion_reject_invalid_identity_or_generation(self):
        scheduled = publish(DeadlineBook(), machine(), at=10).book
        claimed = close_watermark(scheduled, Fraction(10)).book
        dispatched = dispatch_deadline(
            claimed, identity="evt", generation=1
        ).book
        invalid_descriptors = (
            {"identity": []},
            {"identity": ""},
            {"identity": "   "},
            {"generation": True},
            {"generation": -1},
            {"generation": 1.0},
            {"generation": 1.5},
        )
        for overrides in invalid_descriptors:
            with self.subTest(overrides=overrides):
                dispatch_args = {"identity": "evt", "generation": 1}
                dispatch_args.update(overrides)
                dispatch_result = dispatch_deadline(claimed, **dispatch_args)
                self.assertEqual(dispatch_result.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(dispatch_result.book, claimed)

                complete_args = {"identity": "evt", "generation": 1}
                complete_args.update(overrides)
                complete_result = complete_deadline(dispatched, **complete_args)
                self.assertEqual(complete_result.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(complete_result.book, dispatched)

    def test_watermark_close_rejects_malformed_deadline_book(self):
        book = DeadlineBook(deadlines=(object(),))
        result = close_watermark(book, Fraction(10))
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_scheduled_deadline_behind_closed_watermark_is_rejected_by_all_operations(self):
        inconsistent = DeadlineBook(
            deadlines=(
                Deadline("cpu", "evt", 1, Fraction(4), "effect:evt:1"),
            ),
            watermark_common=Fraction(5),
        )
        results = (
            publish_deadline(
                inconsistent, machine(), owner="cpu", identity="new",
                generation=1, at_common=Fraction(10), effect_id="effect:new:1",
            ),
            cancel_deadline(
                inconsistent, machine(), owner="cpu", identity="evt",
                generation=1, at_common=Fraction(6),
            ),
            arbitrate_cancellations(inconsistent),
            close_watermark(inconsistent, Fraction(6)),
            dispatch_deadline(inconsistent, identity="evt", generation=1),
            complete_deadline(inconsistent, identity="evt", generation=1),
            replace_deadline(
                inconsistent, machine(), owner="cpu", identity="evt",
                generation=1, cancel_at=Fraction(6), new_generation=2,
                new_at_common=Fraction(7), new_effect_id="effect:evt:2",
            ),
            schedule_microstep(
                inconsistent, owner="cpu", identity="child", generation=1,
                at_common=Fraction(6), effect_id="effect:child",
                current_microstep=0,
            ),
        )
        for result in results:
            with self.subTest(code=result.code):
                self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
                self.assertEqual(result.book, inconsistent)
                self.assertEqual(result.claimed, ())

    def test_claimed_and_processed_deadlines_require_closed_watermark(self):
        statuses = (
            DeadlineStatus.CLAIMED,
            DeadlineStatus.DISPATCHED,
            DeadlineStatus.COMPLETED,
            DeadlineStatus.FAILED,
        )
        watermarks = (None, Fraction(9))
        for status in statuses:
            for watermark in watermarks:
                with self.subTest(status=status, watermark=watermark):
                    inconsistent = DeadlineBook(
                        deadlines=(
                            Deadline(
                                "cpu", "evt", 1, Fraction(10), "effect:evt:1",
                                status=status,
                            ),
                        ),
                        watermark_common=watermark,
                    )
                    dispatched = dispatch_deadline(
                        inconsistent, identity="evt", generation=1
                    )
                    completed = complete_deadline(
                        inconsistent, identity="evt", generation=1
                    )
                    self.assertEqual(
                        dispatched.code, DeadlineCode.INVARIANT_VIOLATION
                    )
                    self.assertEqual(dispatched.book, inconsistent)
                    self.assertEqual(completed.code, DeadlineCode.INVARIANT_VIOLATION)
                    self.assertEqual(completed.book, inconsistent)

    def test_microstep_rejects_non_deadline_book_before_reading_limit(self):
        result = schedule_microstep(
            None, owner="cpu", identity="child", generation=1,
            at_common=Fraction(5), effect_id="child-effect",
            current_microstep=0,
        )
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertIsNone(result.book)

    def test_publication_rejects_unhashable_domain_identity(self):
        state = replace(
            machine(),
            domains=(ClockDomain([], Fraction(1), horizon_local=Fraction(100)),),
        )
        book = DeadlineBook()
        result = publish(book, state)
        self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
        self.assertEqual(result.book, book)

    def test_book_rejects_older_active_generation_after_newer_generation_exists(self):
        cases = (
            (DeadlineStatus.SCHEDULED, None, ()),
            (
                DeadlineStatus.CANCEL_PENDING,
                None,
                (Cancellation("cpu", "evt", 1, Fraction(4)),),
            ),
            (DeadlineStatus.CLAIMED, Fraction(5), ()),
            (DeadlineStatus.DISPATCHED, Fraction(5), ()),
        )
        for old_status, watermark, cancellations in cases:
            with self.subTest(old_status=old_status):
                inconsistent = DeadlineBook(
                    deadlines=(
                        Deadline(
                            "cpu", "evt", 1, Fraction(5), "effect:evt:1",
                            status=old_status,
                        ),
                        Deadline(
                            "cpu", "evt", 2, Fraction(6), "effect:evt:2",
                        ),
                    ),
                    pending_cancellations=cancellations,
                    watermark_common=watermark,
                )
                results = (
                    close_watermark(inconsistent, Fraction(6)),
                    dispatch_deadline(
                        inconsistent, identity="evt", generation=1
                    ),
                )
                for result in results:
                    self.assertEqual(result.code, DeadlineCode.INVALID_INPUT)
                    self.assertEqual(result.book, inconsistent)
                    self.assertEqual(result.claimed, ())


class R2T06DispatcherRaceClosureTests(unittest.TestCase):
    def test_admitted_predeadline_cancel_stays_suppressed_when_dispatcher_runs_later(self):
        published = publish(DeadlineBook(), machine(), at=10)
        admitted = cancel_deadline(
            published.book, machine(progress=2), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(4),
        )
        self.assertEqual(admitted.code, DeadlineCode.ACCEPTED)
        self.assertEqual(close_watermark(admitted.book, Fraction(10)).code, DeadlineCode.BLOCKED)
        arbitrated = arbitrate_cancellations(admitted.book)
        closed = close_watermark(arbitrated.book, Fraction(10))
        self.assertEqual(closed.code, DeadlineCode.ACCEPTED)
        delayed_dispatch = dispatch_deadline(closed.book, identity="evt", generation=1)
        self.assertEqual(delayed_dispatch.code, DeadlineCode.STALE_IGNORED)
        self.assertEqual(delayed_dispatch.book.deadlines[0].status, DeadlineStatus.CANCELLED)
        self.assertEqual(delayed_dispatch.claimed, ())

    def test_postdeadline_cancel_cannot_suppress_claim_before_delayed_dispatch(self):
        published = publish(DeadlineBook(), machine(), at=10)
        claimed = close_watermark(published.book, Fraction(10))
        self.assertEqual(claimed.claimed, (("evt", 1),))
        late_cancel = cancel_deadline(
            claimed.book, machine(progress=2, watermark=10), owner="cpu", identity="evt",
            generation=1, at_common=Fraction(11),
        )
        self.assertEqual(late_cancel.code, DeadlineCode.LATE_INPUT)
        self.assertEqual(late_cancel.book, claimed.book)
        dispatched = dispatch_deadline(claimed.book, identity="evt", generation=1)
        self.assertEqual(dispatched.code, DeadlineCode.ACCEPTED)
        completed = complete_deadline(dispatched.book, identity="evt", generation=1)
        self.assertEqual(completed.code, DeadlineCode.ACCEPTED)
        self.assertEqual(completed.book.deadlines[0].status, DeadlineStatus.COMPLETED)


class R2DeadlineEffectIdentityTests(unittest.TestCase):
    def test_publication_rejects_duplicate_effect_identity_without_mutation(self):
        initial = publish(DeadlineBook(), machine(), identity="evt", at=10).book
        result = publish_deadline(
            initial, machine(progress=2), owner="cpu", identity="other",
            generation=1, at_common=Fraction(20), effect_id="effect:evt:1",
        )
        self.assertEqual(
            result.code, DeadlineCode.INVALID_INPUT,
            "R2-MUTATION: duplicate effect identity must be rejected at publication",
        )
        self.assertEqual(result.book, initial)

    def test_replacement_rejects_duplicate_successor_effect_identity_without_mutation(self):
        initial = publish(DeadlineBook(), machine(), identity="evt", at=10).book
        initial = publish(initial, machine(), identity="other", at=11).book
        result = replace_deadline(
            initial, machine(progress=2), owner="cpu", identity="evt",
            generation=1, cancel_at=Fraction(4), new_generation=2,
            new_at_common=Fraction(12), new_effect_id="effect:other:1",
        )
        self.assertEqual(
            result.code, DeadlineCode.INVALID_INPUT,
            "R2-MUTATION: duplicate successor effect identity must be rejected at replacement",
        )
        self.assertEqual(result.book, initial)

    def test_preconstructed_duplicate_effect_id_book_is_rejected_without_mutation(self):
        initial = publish(DeadlineBook(), machine(), identity="evt", at=10).book
        duplicate = replace(
            initial.deadlines[0], identity="other", effect_id="effect:evt:1",
        )
        malformed = replace(initial, deadlines=initial.deadlines + (duplicate,))
        result = publish_deadline(
            malformed, machine(), owner="cpu", identity="next", generation=1,
            at_common=Fraction(20), effect_id="effect:next:1",
        )
        self.assertEqual(
            result.code, DeadlineCode.INVALID_INPUT,
            "R2-MUTATION: preconstructed duplicate effect identities must be rejected",
        )
        self.assertEqual(result.book, malformed)

