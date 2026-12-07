"""R2-T12 deterministic input admission and replay regressions."""
import unittest
from dataclasses import replace
from fractions import Fraction

from resource_reference import ResourceLedger, reserve

from replay_reference import (
    AcceptedInput, ExternalInput, InputContract, Participant, ReplayCode, ReplayState,
    _batch_reservation_identity, accept_batch, accept_input, advance_to,
    recalculate_horizon, replay,
)


def initial(*, progress=1, horizon=10, watermark=2, pending=()):
    return ReplayState(
        "SMS-NTSC",
        (
            Participant("cpu", Fraction(progress), Fraction(horizon)),
            Participant("vdp", Fraction(progress + 1), Fraction(horizon)),
        ),
        (InputContract("port-write", ("cpu", "vdp")),),
        Fraction(watermark),
        pending_obligations=tuple(pending),
    )


def event(identity="e1", time=5, *, payload="x", order=None, commutative=False, participants=("cpu", "vdp")):
    return ExternalInput(identity, "port-write", "cpu", Fraction(time), payload, participants, order, commutative)


class R2T12ReplayTests(unittest.TestCase):
    def test_admission_frontier_uses_watermark_and_all_participants(self):
        result = accept_input(initial(progress=3, watermark=4), event(time=5))
        self.assertEqual(result.code, ReplayCode.OK)
        self.assertEqual(result.state.accepted[0].sequence, 1)

    def test_incomplete_declared_participant_contract_blocks_without_partial_frontier(self):
        state = initial()
        result = accept_input(state, event(participants=("cpu",)))
        self.assertEqual(result.code, ReplayCode.BLOCKED)
        self.assertEqual(result.state, state)

    def test_missing_participant_progress_blocks_without_using_partial_maximum(self):
        state = initial()
        state = replace(state, participants=(state.participants[0], replace(state.participants[1], progress_common=None)))
        result = accept_input(state, event(time=5))
        self.assertEqual(result.code, ReplayCode.BLOCKED)
        self.assertEqual(result.state, state)

    def test_invalid_conversion_is_indeterminate_not_partial_late_input(self):
        state = initial(progress=9, watermark=0)
        state = replace(state, participants=(state.participants[0], replace(state.participants[1], conversion_valid=False)))
        result = accept_input(state, event(time=1))
        self.assertEqual(result.code, ReplayCode.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_input_at_or_behind_admission_frontier_is_late(self):
        state = initial(progress=3, watermark=4)
        result = accept_input(state, event(time=4))
        self.assertEqual(result.code, ReplayCode.LATE_INPUT)
        self.assertEqual(result.state, state)

    def test_identical_event_retry_is_idempotent_and_divergent_id_is_invalid(self):
        state = initial()
        descriptor = event(time=5)
        accepted = accept_input(state, descriptor)
        retry = accept_input(accepted.state, descriptor)
        divergent = accept_input(accepted.state, event(time=6))
        self.assertEqual(retry.state, accepted.state)
        self.assertEqual(divergent.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(divergent.state, accepted.state)

    def test_admitted_input_invalidates_every_declared_participant_horizon(self):
        accepted = accept_input(initial(), event(time=5))
        self.assertEqual(accepted.state.recalculate_required, ("cpu", "vdp"))

    def test_advance_blocks_until_all_invalidated_horizons_are_republished(self):
        accepted = accept_input(initial(), event(time=5))
        blocked = advance_to(accepted.state, Fraction(6))
        self.assertEqual(blocked.code, ReplayCode.BLOCKED)
        self.assertEqual(blocked.state, accepted.state)

    def test_advance_resumes_after_all_participants_recalculate_horizon(self):
        state = accept_input(initial(), event(time=5)).state
        state = recalculate_horizon(state, "cpu", Fraction(9)).state
        state = recalculate_horizon(state, "vdp", Fraction(9)).state
        result = advance_to(state, Fraction(6))
        self.assertEqual(result.code, ReplayCode.OK)
        self.assertEqual(result.state.applied_ids, ("e1",))

    def test_same_frontier_advance_is_idempotent_only_without_pending_obligation(self):
        state = initial(progress=3, watermark=4)
        same = advance_to(state, Fraction(4))
        self.assertEqual(same.code, ReplayCode.OK)
        self.assertEqual(same.state, state)
        pending = initial(progress=3, watermark=4, pending=(4,))
        blocked = advance_to(pending, Fraction(4))
        self.assertEqual(blocked.code, ReplayCode.BLOCKED)

    def test_new_input_at_same_frontier_is_not_an_idempotent_advance(self):
        state = initial(progress=3, watermark=4)
        result = accept_input(state, event(time=4))
        self.assertEqual(result.code, ReplayCode.LATE_INPUT)

    def test_concurrent_noncommutative_tie_without_logical_order_is_indeterminate(self):
        state = initial()
        result = accept_batch(state, (event("a", 5, payload="A"), event("b", 5, payload="B")))
        self.assertEqual(result.code, ReplayCode.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_concurrent_inputs_use_logical_order_not_batch_arrival_order(self):
        first = event("a", 5, payload="A", order=1)
        second = event("b", 5, payload="B", order=2)
        left = accept_batch(initial(), (first, second))
        right = accept_batch(initial(), (second, first))
        self.assertEqual(left.state.accepted, right.state.accepted)
        self.assertEqual(tuple(item.event.identity for item in left.state.accepted), ("a", "b"))

    def test_commutative_tie_without_logical_order_uses_canonical_identity_order(self):
        first = event("z", 5, commutative=True)
        second = event("a", 5, commutative=True)
        result = accept_batch(initial(), (first, second))
        self.assertEqual(result.code, ReplayCode.OK)
        self.assertEqual(tuple(item.event.identity for item in result.state.accepted), ("a", "z"))

    def test_replay_from_same_initial_and_ordered_inputs_is_deterministic(self):
        state = initial()
        inputs = (event("a", 5, order=1), event("b", 6, order=2))
        left = replay(state, inputs, target=Fraction(7))
        right = replay(state, inputs, target=Fraction(7))
        self.assertEqual(left.state, right.state)
        self.assertEqual(left.state.virtual_effects, (("a", "x"), ("b", "x")))

    def test_replay_preserves_accepted_order_after_snapshot_restore(self):
        state = initial()
        accepted = accept_batch(state, (event("a", 5, order=1), event("b", 6, order=2))).state
        replayed = replay(accepted, (), target=Fraction(7))
        self.assertEqual(replayed.state.applied_ids, ("a", "b"))
        self.assertEqual(replayed.state.accepted, accepted.accepted)

    def test_same_time_noncommutative_duplicate_logical_order_is_indeterminate(self):
        state = initial()
        result = accept_batch(state, (event("a", 5, order=1), event("b", 5, order=1)))
        self.assertEqual(result.code, ReplayCode.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_advance_does_not_cross_any_unresolved_obligation(self):
        state = replace(initial(), pending_obligations=(Fraction(6),))
        blocked = advance_to(state, Fraction(7))
        self.assertEqual(blocked.code, ReplayCode.BLOCKED)
        self.assertEqual(blocked.state, state)


    def test_republished_horizon_cannot_regress_behind_participant_progress(self):
        state = accept_input(initial(), event(time=5)).state
        result = recalculate_horizon(state, "cpu", Fraction(0))
        self.assertEqual(result.code, ReplayCode.INVARIANT_VIOLATION)
        self.assertEqual(result.state, state)

    def test_accepted_log_must_match_profile_participant_contract(self):
        valid_event = event("accepted", 5, payload="A", order=1)
        invalid_events = (
            replace(valid_event, input_class="unregistered-class"),
            replace(valid_event, owner="sound-device"),
            replace(valid_event, participants=("cpu",)),
        )
        for invalid_event in invalid_events:
            with self.subTest(event=invalid_event):
                forged = replace(
                    initial(),
                    accepted=(AcceptedInput(1, invalid_event),),
                    accepted_batches=(("accepted",),),
                )
                result = advance_to(forged, Fraction(7))
                self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_accepts_log_outside_profile_participant_contract")
                self.assertEqual(result.state, forged)
                self.assertEqual(result.state.applied_ids, ())
                self.assertEqual(result.state.virtual_effects, ())

    def test_forged_accepted_log_rejects_ambiguous_same_time_order(self):
        invalid_groups = (
            (event("a", 5, payload="A"), event("b", 5, payload="B")),
            (event("a", 5, payload="A", order=1), event("b", 5, payload="B", order=1)),
            (event("a", 5, payload="A", order=2), event("b", 5, payload="B", order=1)),
            (event("z", 5, commutative=True), event("a", 5, commutative=True)),
        )
        for group in invalid_groups:
            with self.subTest(group=group):
                forged = replace(
                    initial(),
                    accepted=tuple(
                        AcceptedInput(index, item)
                        for index, item in enumerate(group, start=1)
                    ),
                    accepted_batches=(tuple(item.identity for item in group),),
                )
                result = advance_to(forged, Fraction(7))
                self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_accepts_forged_ambiguous_same_time_log")
                self.assertEqual(result.state, forged)
                self.assertEqual(result.state.applied_ids, ())
                self.assertEqual(result.state.virtual_effects, ())

    def test_incremental_noncommutative_same_time_inputs_require_logical_order(self):
        first = accept_input(initial(), event("a", 5, payload="A"))
        self.assertEqual(first.code, ReplayCode.OK)
        second = accept_input(first.state, event("b", 5, payload="B"))
        self.assertEqual(second.code, ReplayCode.INDETERMINATE, "R2-MUTATION: B_replay_accepts_incremental_same_time_without_stable_order")
        self.assertEqual(second.state, first.state)

    def test_incremental_same_time_explicit_order_must_append_monotonically(self):
        first = accept_input(initial(), event("a", 5, payload="A", order=2))
        self.assertEqual(first.code, ReplayCode.OK)
        second = accept_input(first.state, event("b", 5, payload="B", order=1))
        self.assertEqual(second.code, ReplayCode.INDETERMINATE, "R2-MUTATION: B_replay_accepts_incremental_same_time_without_stable_order")
        self.assertEqual(second.state, first.state)

    def test_incremental_commutative_ties_use_canonical_identity_order(self):
        first = accept_input(initial(), event("z", 5, commutative=True))
        self.assertEqual(first.code, ReplayCode.OK)
        out_of_order = accept_input(first.state, event("a", 5, commutative=True))
        self.assertEqual(out_of_order.code, ReplayCode.INDETERMINATE, "R2-MUTATION: B_replay_accepts_incremental_same_time_without_stable_order")
        self.assertEqual(out_of_order.state, first.state)

        canonical_first = accept_input(initial(), event("a", 5, commutative=True))
        canonical_second = accept_input(canonical_first.state, event("z", 5, commutative=True))
        self.assertEqual(canonical_second.code, ReplayCode.OK)
        self.assertEqual(
            tuple(item.event.identity for item in canonical_second.state.accepted),
            ("a", "z"),
        )

    def test_incremental_input_cannot_precede_a_later_time_already_accepted(self):
        first = accept_input(initial(), event("later", 6, payload="L"))
        self.assertEqual(first.code, ReplayCode.OK)
        second = accept_input(first.state, event("earlier", 5, payload="E"))
        self.assertEqual(second.code, ReplayCode.INDETERMINATE, "R2-MUTATION: B_replay_accepts_incremental_input_before_accepted_future_event")
        self.assertEqual(second.state, first.state)

    def test_forged_accepted_log_rejects_decreasing_timestamps(self):
        forged = replace(
            initial(),
            accepted=(
                AcceptedInput(1, event("later", 6, payload="L", order=1)),
                AcceptedInput(2, event("earlier", 5, payload="E", order=2)),
            ),
            accepted_batches=(("later",), ("earlier",)),
        )
        result = advance_to(forged, Fraction(7))
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_accepts_decreasing_accepted_timestamps")
        self.assertEqual(result.state, forged)

    def test_applied_input_order_must_match_accepted_sequence(self):
        valid = replay(
            initial(),
            (event("a", 5, payload="A", order=1), event("b", 6, payload="B", order=2)),
            target=Fraction(7),
        ).state
        forged = replace(
            valid,
            applied_ids=("b", "a"),
            virtual_effects=(("a", "A"), ("b", "B")),
        )
        result = advance_to(forged, Fraction(8))
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_accepts_nonprefix_applied_ids")
        self.assertEqual(result.state, forged)

    def test_applied_input_ledger_must_be_accepted_log_prefix(self):
        valid = replay(
            initial(),
            (event("a", 5, payload="A", order=1), event("b", 6, payload="B", order=2)),
            target=Fraction(7),
        ).state
        non_prefix = replace(
            valid,
            applied_ids=("b",),
            virtual_effects=(("b", "B"),),
        )
        result = accept_batch(non_prefix, ())
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_accepts_nonprefix_applied_ids")
        self.assertEqual(result.state, non_prefix)

    def test_virtual_effect_ledger_must_match_applied_input_payloads(self):
        valid = replay(
            initial(),
            (event("a", 5, payload="A", order=1), event("b", 6, payload="B", order=2)),
            target=Fraction(7),
        ).state
        forged = replace(
            valid,
            virtual_effects=(("a", "tampered"), ("b", "B")),
        )
        result = accept_batch(forged, ())
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_accepts_virtual_effect_payload_divergence")
        self.assertEqual(result.state, forged)

    def test_empty_batch_still_validates_replay_state(self):
        state = replace(initial(), applied_ids=["malformed"])
        result = accept_batch(state, ())
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(result.state, state)


    def test_batch_later_temporal_failure_does_not_publish_prefix(self):
        state = initial()
        state = replace(
            state,
            participants=(
                replace(state.participants[0], progress_common=Fraction(1)),
                replace(state.participants[1], progress_common=Fraction(5)),
            ),
            contracts=(
                InputContract("cpu-only", ("cpu",)),
                InputContract("vdp-only", ("vdp",)),
            ),
        )
        first = ExternalInput("first", "cpu-only", "cpu", Fraction(3), "A", ("cpu",))
        later_is_late = ExternalInput("later", "vdp-only", "vdp", Fraction(4), "B", ("vdp",))
        result = accept_batch(state, (first, later_is_late))
        self.assertEqual(result.code, ReplayCode.LATE_INPUT)
        self.assertEqual(
            result.state, state,
            "R2-MUTATION: rejected temporal batch must not publish a prefix; R2-MUTATION: B_replay_publishes_prefix_after_later_batch_failure",
        )
        self.assertEqual(result.state.accepted, ())

    def test_batch_resource_later_temporal_failure_preserves_reservation(self):
        state = initial()
        state = replace(
            state,
            participants=(
                replace(state.participants[0], progress_common=Fraction(1)),
                replace(state.participants[1], progress_common=Fraction(5)),
            ),
            contracts=(
                InputContract("cpu-only", ("cpu",)),
                InputContract("vdp-only", ("vdp",)),
            ),
        )
        first = ExternalInput("first", "cpu-only", "cpu", Fraction(3), "A", ("cpu",))
        later_is_late = ExternalInput("later", "vdp-only", "vdp", Fraction(4), "B", ("vdp",))
        ledger = ResourceLedger(4)
        result = accept_batch(
            state, (first, later_is_late), resource_ledger=ledger, resource_amount=2,
        )
        self.assertEqual(result.code, ReplayCode.LATE_INPUT)
        self.assertEqual(result.state, state)
        self.assertEqual(result.resource_ledger, ledger)

    def test_batch_rejects_duplicate_identity_before_mutation(self):
        state = initial()
        duplicate = event("same", 5, payload="A", order=1)
        result = accept_batch(state, (duplicate, duplicate))
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_allows_duplicate_identity_inside_batch")
        self.assertEqual(result.state, state)

    def test_batch_rejects_partial_retry_without_mutation(self):
        state = initial()
        first = event("first", 5, payload="A", order=1)
        accepted = accept_input(state, first)
        self.assertEqual(accepted.code, ReplayCode.OK)
        partial = accept_batch(accepted.state, (
            first, event("second", 6, payload="B", order=2),
        ))
        self.assertEqual(partial.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(partial.state, accepted.state)

    def test_complete_batch_retry_is_idempotent(self):
        state = initial()
        batch = (
            event("first", 5, payload="A", order=1),
            event("second", 6, payload="B", order=2),
        )
        accepted = accept_batch(state, batch)
        self.assertEqual(accepted.code, ReplayCode.OK)
        retried = accept_batch(accepted.state, batch)
        self.assertEqual(retried.code, ReplayCode.OK)
        self.assertEqual(retried.state, accepted.state)


    def test_batch_retry_must_match_original_batch_boundary(self):
        state = initial()
        batch = (
            event("first", 5, payload="A", order=1),
            event("second", 6, payload="B", order=2),
        )
        accepted = accept_batch(state, batch)
        self.assertEqual(accepted.code, ReplayCode.OK)
        partial_existing = accept_batch(accepted.state, (batch[0],))
        self.assertEqual(partial_existing.code, ReplayCode.INVALID_INPUT, "R2-MUTATION: B_replay_allows_retry_across_original_batch_boundary")
        self.assertEqual(partial_existing.state, accepted.state)

    def test_partial_retry_is_rejected_before_reservation_mismatch(self):
        first = event("partial-a", 5)
        second = event("partial-b", 6)
        accepted = accept_batch(initial(), (first, second)).state
        partial_reservation_id = _batch_reservation_identity(accepted.profile, (first,))
        reservation = reserve(
            ResourceLedger(capacity=1, used=0),
            partial_reservation_id, 1, ("partial-effect",),
        )
        self.assertEqual(reservation.code.name, "OK")
        result = accept_batch(
            accepted, (first,),
            resource_ledger=reservation.ledger, resource_amount=1,
        )
        self.assertEqual(
            result.code, ReplayCode.INVALID_INPUT,
            "R2-MUTATION: partial retry must be rejected before reservation mismatch",
        )
        self.assertEqual(result.state, accepted)
        self.assertEqual(result.resource_ledger, reservation.ledger)

    def test_batch_structure_precedes_resource_capacity_preflight(self):
        state = initial()
        valid = event("batch-valid", 5)
        invalid_descriptor = replace(event("batch-invalid-descriptor", 6), owner="")
        # Owner remains declared; only the required participant set is incomplete.
        invalid_contract = replace(event("batch-incomplete-contract", 6), participants=("cpu",))
        invalid_owner = replace(event("batch-undeclared-owner", 6), owner="ghost")
        ledger = ResourceLedger(
            capacity=1, used=1,
            reservations=(("prior", 1, ("existing-effect",)),),
            pending_effects=("existing-effect",),
        )
        cases = (
            ((valid, invalid_descriptor), ReplayCode.INVALID_INPUT),
            ((valid, invalid_contract), ReplayCode.BLOCKED),
            ((valid, invalid_owner), ReplayCode.BLOCKED),
        )
        for batch, expected in cases:
            with self.subTest(expected=expected):
                result = accept_batch(
                    state, batch, resource_ledger=ledger, resource_amount=1,
                )
                self.assertEqual(
                    result.code, expected,
                    "R2-MUTATION: full-batch structural validation must precede capacity preflight",
                )
                self.assertEqual(result.state, state)
                self.assertEqual(result.resource_ledger, ledger)

    def test_tardy_batch_validates_resource_amount_before_temporal_classification(self):
        state = initial(progress=3, watermark=4)
        tardy = (event(time=4),)
        ledger = ResourceLedger(capacity=4)
        for amount in (-1, True, 0):
            with self.subTest(amount=amount):
                result = accept_batch(
                    state, tardy, resource_ledger=ledger, resource_amount=amount,
                )
                self.assertEqual(
                    result.code, ReplayCode.INVALID_INPUT,
                    "R2-MUTATION: invalid resource amount must precede LateInput",
                )
                self.assertEqual(result.state, state)
                self.assertEqual(result.resource_ledger, ledger)

    def test_tardy_batch_validates_resource_ledger_before_temporal_classification(self):
        state = initial(progress=3, watermark=4)
        tardy = (event(time=4),)
        invalid_ledgers = (
            None,
            object(),
            ResourceLedger(capacity=1, used=2),
        )
        for ledger in invalid_ledgers:
            with self.subTest(ledger_type=type(ledger).__name__):
                result = accept_batch(
                    state, tardy, resource_ledger=ledger, resource_amount=1,
                )
                self.assertEqual(
                    result.code, ReplayCode.INVALID_INPUT,
                    "R2-MUTATION: invalid resource ledger must precede LateInput",
                )
                self.assertEqual(result.state, state)

    def test_tardy_batch_reports_capacity_exhaustion_before_late_input(self):
        state = initial(progress=3, watermark=4)
        tardy = (event(time=4),)
        ledger = ResourceLedger(
            capacity=1, used=1,
            reservations=(("prior", 1, ("existing-effect",)),),
            pending_effects=("existing-effect",),
        )
        result = accept_batch(
            state, tardy, resource_ledger=ledger, resource_amount=1,
        )
        self.assertEqual(
            result.code, ReplayCode.RESOURCE_EXHAUSTED,
            "R2-MUTATION: capacity exhaustion must precede LateInput",
        )
        self.assertEqual(result.state, state)
        self.assertEqual(result.resource_ledger, ledger)

    def test_empty_batch_reservation_is_invalid_but_empty_batch_without_reservation_validates_state(self):
        state = initial()
        ledger = ResourceLedger(capacity=2)
        reserved = accept_batch(
            state, (), resource_ledger=ledger, resource_amount=1,
        )
        self.assertEqual(reserved.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(reserved.state, state)
        self.assertEqual(reserved.resource_ledger, ledger)
        empty = accept_batch(state, ())
        self.assertEqual(empty.code, ReplayCode.OK)
        malformed = replace(state, applied_ids=("orphan",))
        rejected = accept_batch(malformed, ())
        self.assertEqual(rejected.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(rejected.state, malformed)

    def test_batch_resource_exhaustion_rejects_whole_batch_atomically(self):
        state = initial()
        batch = (event("first", 5, payload="A", order=1), event("second", 6, payload="B", order=2))
        ledger = ResourceLedger(1)  # Abstract fixture capacity; not a hardware limit.
        result = accept_batch(state, batch, resource_ledger=ledger, resource_amount=2)
        self.assertEqual(
            result.code, ReplayCode.RESOURCE_EXHAUSTED,
            "R2-MUTATION: capacity exhaustion must reject whole batch; R2-MUTATION: B_replay_batch_ignores_resource_exhaustion",
        )
        self.assertEqual(result.state, state)
        self.assertEqual(result.resource_ledger, ledger)
        self.assertEqual(ledger.pending_effects, ())

    def test_batch_resource_precommit_failure_preserves_state_and_ledger(self):
        state = initial()
        valid = event("first", 5, payload="A", order=1)
        invalid = replace(event("second", 6, payload="B", order=2), input_class="unknown")
        ledger = ResourceLedger(4)
        result = accept_batch(state, (valid, invalid), resource_ledger=ledger, resource_amount=2)
        self.assertEqual(result.code, ReplayCode.BLOCKED)
        self.assertEqual(result.state, state, "R2-MUTATION: rejected batch must not publish a prefix; R2-MUTATION: B_replay_publishes_prefix_after_later_batch_failure")
        self.assertEqual(result.resource_ledger, ledger)
        self.assertEqual(ledger.reservations, ())

    def test_batch_resource_invalid_reservation_is_precommit_atomic(self):
        state = initial()
        batch = (event("first", 5, order=1), event("second", 6, order=2))
        ledger = ResourceLedger(4)
        result = accept_batch(state, batch, resource_ledger=ledger, resource_amount=0)
        self.assertEqual(result.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(result.state, state)
        self.assertEqual(result.resource_ledger, ledger)

    def test_batch_rejects_malformed_resource_effect_ledger_atomically(self):
        state = initial()
        batch = (event("first", 5, payload="A", order=1),)
        malformed = ResourceLedger(
            4, used=1,
            reservations=(("orphaned", 1, ("reserved-effect",)),),
        )
        result = accept_batch(
            state, batch, resource_ledger=malformed, resource_amount=1,
        )
        self.assertEqual(
            result.code, ReplayCode.INVALID_INPUT,
            "R2-MUTATION: reservation effects must be represented exactly once",
        )
        self.assertEqual(result.state, state)
        self.assertEqual(result.resource_ledger, malformed)

    def test_batch_resource_reservation_is_atomic_and_retry_is_idempotent(self):
        state = initial()
        batch = (event("first", 5, order=1), event("second", 6, order=2))
        ledger = ResourceLedger(4)
        accepted = accept_batch(state, batch, resource_ledger=ledger, resource_amount=2)
        self.assertEqual(accepted.code, ReplayCode.OK)
        self.assertEqual(accepted.state.accepted_batches[-1], ("first", "second"))
        self.assertEqual(accepted.resource_ledger.used, 2)
        self.assertEqual(accepted.resource_ledger.pending_effects, ("replay-input:SMS-NTSC:first", "replay-input:SMS-NTSC:second"))
        self.assertEqual(accepted.resource_ledger.committed_effects, ())
        retry = accept_batch(accepted.state, batch, resource_ledger=accepted.resource_ledger, resource_amount=2)
        self.assertEqual(retry.code, ReplayCode.OK)
        self.assertEqual(retry.state, accepted.state)
        self.assertEqual(retry.resource_ledger, accepted.resource_ledger)

    def test_batch_resource_reservation_is_bound_to_profile_and_descriptor(self):
        batch = (event("first", 5, payload="A", order=1), event("second", 6, payload="B", order=2))
        accepted = accept_batch(initial(), batch, resource_ledger=ResourceLedger(8), resource_amount=2)
        changed_payload = (replace(batch[0], payload="different"), batch[1])
        changed_state = accept_batch(initial(), changed_payload).state
        descriptor_result = accept_batch(changed_state, changed_payload, resource_ledger=accepted.resource_ledger, resource_amount=2)
        self.assertEqual(descriptor_result.code, ReplayCode.INVARIANT_VIOLATION)
        self.assertEqual(descriptor_result.state, changed_state)
        self.assertEqual(descriptor_result.resource_ledger, accepted.resource_ledger)

        other_profile = replace(initial(), profile="SMS-PAL")
        other_profile_state = accept_batch(other_profile, batch).state
        profile_result = accept_batch(other_profile_state, batch, resource_ledger=accepted.resource_ledger, resource_amount=2)
        self.assertEqual(profile_result.code, ReplayCode.INVARIANT_VIOLATION)
        self.assertEqual(profile_result.state, other_profile_state)
        self.assertEqual(profile_result.resource_ledger, accepted.resource_ledger)

    def test_batch_resource_retry_rejects_divergent_reservation_without_mutation(self):
        state = initial()
        batch = (event("first", 5, order=1), event("second", 6, order=2))
        accepted = accept_batch(state, batch, resource_ledger=ResourceLedger(5), resource_amount=2)
        changed = accept_batch(accepted.state, batch, resource_ledger=accepted.resource_ledger, resource_amount=3)
        self.assertEqual(changed.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(changed.state, accepted.state)
        self.assertEqual(changed.resource_ledger, accepted.resource_ledger)

    def test_batch_accepted_without_reservation_cannot_be_bound_retroactively(self):
        state = initial()
        batch = (event("first", 5, order=1), event("second", 6, order=2))
        accepted = accept_batch(state, batch)
        ledger = ResourceLedger(4)
        result = accept_batch(accepted.state, batch, resource_ledger=ledger, resource_amount=2)
        self.assertEqual(result.code, ReplayCode.INVARIANT_VIOLATION)
        self.assertEqual(result.state, accepted.state)
        self.assertEqual(result.resource_ledger, ledger)

    def test_single_input_retry_cannot_split_an_accepted_batch(self):
        state = initial()
        batch = (
            event("first", 5, payload="A", order=1),
            event("second", 6, payload="B", order=2),
        )
        accepted = accept_batch(state, batch)
        self.assertEqual(accepted.code, ReplayCode.OK)
        retry = accept_input(accepted.state, batch[0])
        self.assertEqual(retry.code, ReplayCode.INVALID_INPUT)
        self.assertEqual(retry.state, accepted.state)


if __name__ == "__main__":
    unittest.main(verbosity=2)
