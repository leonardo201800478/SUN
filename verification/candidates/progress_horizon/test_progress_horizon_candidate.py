"""Non-normative candidate tests for logical progress/horizon/grant behavior."""
import unittest
from dataclasses import replace
from fractions import Fraction as F

from progress_horizon_candidate import (
    ClockConversion, Code, Contract, ConversionStatus, GrantStatus, HorizonReport, Input, Participant, ParticipantSetStatus, State, begin_grant,
    commit_grant, complete_grant, issue_grant, admit_input, publish_horizon,
    report_progress, restore, snapshot,
)


def base():
    state = State(
        "SMS-NTSC",
        (
            Participant("cpu", F(2), horizon=F(10), horizon_revision=0, horizon_generation=0),
            Participant("vdp", F(3), horizon=F(10), horizon_revision=0, horizon_generation=0),
            Participant("psg", F(1), horizon=F(8), horizon_revision=0, horizon_generation=0),
        ),
        (Contract("port_write", ("cpu", "vdp"), "SMS-NTSC", 1,
                  "sms-ntsc-port-write-v1", "fixture://sms-ntsc/port_write",
                  ParticipantSetStatus.COMPLETE),),
        profile_revision=1,
        conversions=(
            ClockConversion("cpu", "cpu-map-v1", "SMS-NTSC", 1, ConversionStatus.VALID, F(1), F(0)),
            ClockConversion("vdp", "vdp-map-v1", "SMS-NTSC", 1, ConversionStatus.VALID, F(1), F(0)),
        ),
        watermark=F(1),
    )
    return state


def event(at=F(5), identity="input-1"):
    return Input(identity, "port_write", "cpu", at)


def grant(state, participant="cpu", target=F(4), identity="g1"):
    result = issue_grant(state, participant, identity, target)
    assert result.code is Code.OK
    return result.state


class ParticipantProgressHorizonCandidateTests(unittest.TestCase):
    def test_ph01_progress_report_advances_revision_and_coordinate(self):
        result = report_progress(base(), "cpu", "r1", 1, F(3))
        self.assertEqual(result.code, Code.OK)
        p = next(x for x in result.state.participants if x.identity == "cpu")
        self.assertEqual((p.progress, p.progress_revision), (F(3), 1))

    def test_ph02_identical_progress_report_retry_is_idempotent(self):
        once = report_progress(base(), "cpu", "r1", 1, F(3)).state
        twice = report_progress(once, "cpu", "r1", 1, F(3))
        self.assertEqual(twice.code, Code.OK)
        self.assertEqual(twice.state, once)

    def test_ph03_reused_report_identity_with_different_payload_is_invalid(self):
        once = report_progress(base(), "cpu", "r1", 1, F(3)).state
        result = report_progress(once, "cpu", "r1", 1, F(4))
        self.assertEqual(result.code, Code.INVALID_INPUT)
        self.assertEqual(result.state, once)

    def test_ph04_progress_revision_must_be_contiguous(self):
        result = report_progress(base(), "cpu", "r2", 2, F(3))
        self.assertEqual(result.code, Code.INVARIANT_VIOLATION)
        self.assertEqual(result.state, base())

    def test_ph05_progress_coordinate_cannot_regress(self):
        state = report_progress(base(), "cpu", "r1", 1, F(4)).state
        result = report_progress(state, "cpu", "r2", 2, F(3))
        self.assertEqual(result.code, Code.INVARIANT_VIOLATION)
        self.assertEqual(result.state, state)

    def test_ph06_horizon_report_from_old_generation_is_fenced(self):
        state = admit_input(base(), event()).state
        result = publish_horizon(state, "cpu", "h-stale-generation", 0, 0, F(9))
        self.assertEqual(result.code, Code.FENCED)
        self.assertEqual(result.state, state)

    def test_ph07_horizon_report_from_old_progress_revision_is_fenced(self):
        state = report_progress(base(), "cpu", "r1", 1, F(3)).state
        result = publish_horizon(state, "cpu", "h-stale-revision", 0, 0, F(9))
        self.assertEqual(result.code, Code.FENCED)
        self.assertEqual(result.state, state)

    def test_ph08_horizon_cannot_be_behind_committed_progress(self):
        result = publish_horizon(base(), "cpu", "h-below-progress", 0, 0, F(1))
        self.assertEqual(result.code, Code.INVARIANT_VIOLATION)
        self.assertEqual(result.state, base())

    def test_ph09_current_horizon_is_bound_to_generation_and_revision(self):
        result = publish_horizon(base(), "cpu", "h-current", 0, 0, F(12))
        self.assertEqual(result.code, Code.OK)
        p = next(x for x in result.state.participants if x.identity == "cpu")
        self.assertEqual((p.horizon_generation, p.horizon_revision, p.horizon), (0, 0, F(12)))

    def test_ph10_grant_is_blocked_when_horizon_is_missing(self):
        state = admit_input(base(), event()).state
        result = issue_grant(state, "cpu", "g1", F(4))
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph11_grant_is_blocked_when_horizon_revision_is_stale(self):
        state = report_progress(base(), "cpu", "r1", 1, F(3)).state
        result = issue_grant(state, "cpu", "g1", F(4))
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph12_grant_cannot_exceed_safe_horizon(self):
        result = issue_grant(base(), "cpu", "g1", F(11))
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, base())

    def test_ph13_valid_grant_captures_generation_and_progress_revision(self):
        result = issue_grant(base(), "cpu", "g1", F(4))
        self.assertEqual(result.code, Code.OK)
        item = result.state.grants[0]
        self.assertEqual((item.generation, item.progress_revision, item.start, item.target), (0, 0, F(2), F(4)))

    def test_ph14_grant_must_be_issued_before_in_flight(self):
        state = grant(base())
        result = begin_grant(state, "g1")
        self.assertEqual(result.code, Code.OK)
        self.assertEqual(result.state.grants[0].status, GrantStatus.IN_FLIGHT)

    def test_ph15_unstarted_grant_cannot_commit(self):
        state = grant(base())
        result = commit_grant(state, "g1")
        self.assertEqual(result.code, Code.INVALID_INPUT)
        self.assertEqual(result.state, state)

    def test_ph16_commit_advances_exactly_to_grant_target(self):
        state = begin_grant(grant(base()), "g1").state
        result = commit_grant(state, "g1")
        self.assertEqual(result.code, Code.OK)
        p = next(x for x in result.state.participants if x.identity == "cpu")
        self.assertEqual((p.progress, p.progress_revision), (F(4), 1))

    def test_ph17_completion_requires_successful_commit(self):
        state = grant(base())
        result = complete_grant(state, "g1")
        self.assertEqual(result.code, Code.INVALID_INPUT)
        self.assertEqual(result.state, state)

    def test_ph18_missing_class_contract_blocks_admission(self):
        result = admit_input(base(), Input("x", "unknown", "cpu", F(5)))
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, base())

    def test_ph19_input_at_participant_progress_is_late(self):
        result = admit_input(base(), event(F(3)))
        self.assertEqual(result.code, Code.LATE_INPUT)
        self.assertEqual(result.state, base())

    def test_ph20_input_at_watermark_is_late(self):
        state = replace(base(), watermark=F(5))
        result = admit_input(state, event(F(5)))
        self.assertEqual(result.code, Code.LATE_INPUT)
        self.assertEqual(result.state, state)

    def test_ph21_admission_increments_generation_for_affected_participants(self):
        result = admit_input(base(), event())
        self.assertEqual(result.code, Code.OK)
        values = {p.identity: p.generation for p in result.state.participants}
        self.assertEqual(values, {"cpu": 1, "vdp": 1, "psg": 0})

    def test_ph22_admission_invalidates_only_affected_horizons(self):
        result = admit_input(base(), event())
        values = {p.identity: p.horizon for p in result.state.participants}
        self.assertEqual(values, {"cpu": None, "vdp": None, "psg": F(8)})

    def test_ph23_admission_fences_issued_grant_atomically(self):
        state = grant(base())
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.OK)
        self.assertEqual(result.state.grants[0].status, GrantStatus.FENCED)

    def test_candidate_inflight_grant_blocks_admission_without_boundary_proof(self):
        state = begin_grant(grant(base()), "g1").state
        admitted = admit_input(state, event())
        self.assertEqual(admitted.code, Code.BLOCKED)
        self.assertEqual(admitted.state, state)

    def test_ph25_progress_commit_linearized_before_admission_makes_input_late(self):
        state = begin_grant(grant(base()), "g1").state
        committed = commit_grant(state, "g1")
        admitted = admit_input(committed.state, event(F(4)))
        self.assertEqual(admitted.code, Code.LATE_INPUT)
        self.assertEqual(admitted.state, committed.state)

    def test_candidate_admission_before_grant_start_fences_unstarted_grant(self):
        state = grant(base())
        admitted = admit_input(state, event(F(5)))
        self.assertEqual(admitted.code, Code.OK)
        fenced = commit_grant(admitted.state, "g1")
        self.assertEqual(fenced.code, Code.FENCED)
        self.assertEqual(fenced.state, admitted.state)
        self.assertEqual(next(p.progress for p in fenced.state.participants if p.identity == "cpu"), F(2))

    def test_ph27_unaffected_participant_grant_survives_admission(self):
        state = issue_grant(base(), "psg", "psg-grant", F(3)).state
        result = admit_input(state, event())
        self.assertEqual(result.state.grants[0].status, GrantStatus.ISSUED)

    def test_candidate_progress_report_blocks_while_grant_is_inflight(self):
        state = begin_grant(grant(base()), "g1").state
        result = report_progress(state, "cpu", "external-r1", 1, F(3))
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_candidate_snapshot_restore_preserves_inflight_grant_and_ledgers(self):
        state = begin_grant(grant(base()), "g1").state
        restored = restore(snapshot(state))
        self.assertEqual(restored.code, Code.OK)
        self.assertEqual(restored.state, state)
        self.assertEqual(restored.state.grants[0].status, GrantStatus.IN_FLIGHT)
        self.assertEqual(restored.state.admission_revision, 0)

    def test_ph30_duplicate_admission_is_idempotent_and_does_not_refence(self):
        once = admit_input(base(), event()).state
        twice = admit_input(once, event())
        self.assertEqual(twice.code, Code.OK)
        self.assertEqual(twice.state, once)

    def test_ph31_identical_horizon_report_retry_is_idempotent(self):
        once = publish_horizon(base(), "cpu", "h-cpu-1", 0, 0, F(12)).state
        twice = publish_horizon(once, "cpu", "h-cpu-1", 0, 0, F(12))
        self.assertEqual(twice.code, Code.OK)
        self.assertEqual(twice.state, once)
        self.assertEqual(len(twice.state.horizon_reports), 1)

    def test_ph32_reused_horizon_report_identity_with_divergent_payload_is_invalid(self):
        once = publish_horizon(base(), "cpu", "h-cpu-1", 0, 0, F(12)).state
        result = publish_horizon(once, "cpu", "h-cpu-1", 0, 0, F(13))
        self.assertEqual(result.code, Code.INVALID_INPUT)
        self.assertEqual(result.state, once)

    def test_ph33_horizon_report_identity_is_global_across_participants(self):
        once = publish_horizon(base(), "cpu", "h-shared", 0, 0, F(12)).state
        result = publish_horizon(once, "vdp", "h-shared", 0, 0, F(12))
        self.assertEqual(result.code, Code.INVALID_INPUT)
        self.assertEqual(result.state, once)

    def test_ph34_stale_generation_horizon_report_is_not_recorded(self):
        state = admit_input(base(), event()).state
        result = publish_horizon(state, "cpu", "h-old-generation", 0, 0, F(9))
        self.assertEqual(result.code, Code.FENCED)
        self.assertEqual(result.state, state)
        self.assertEqual(result.state.horizon_reports, ())

    def test_ph35_stale_progress_revision_horizon_report_is_not_recorded(self):
        state = report_progress(base(), "cpu", "r1", 1, F(3)).state
        result = publish_horizon(state, "cpu", "h-old-progress", 0, 0, F(9))
        self.assertEqual(result.code, Code.FENCED)
        self.assertEqual(result.state, state)
        self.assertEqual(result.state.horizon_reports, ())

    def test_ph36_horizon_behind_progress_is_not_recorded(self):
        state = base()
        result = publish_horizon(state, "cpu", "h-behind", 0, 0, F(1))
        self.assertEqual(result.code, Code.INVARIANT_VIOLATION)
        self.assertEqual(result.state, state)
        self.assertEqual(result.state.horizon_reports, ())

    def test_ph37_snapshot_restore_preserves_horizon_report_identity_ledger(self):
        state = publish_horizon(base(), "cpu", "h-cpu-1", 0, 0, F(12)).state
        restored = restore(snapshot(state))
        self.assertEqual(restored.code, Code.OK)
        self.assertEqual(restored.state.horizon_reports, state.horizon_reports)
        self.assertEqual(restored.state, state)

    def test_ph38_duplicate_horizon_report_identity_invalidates_snapshot(self):
        first = HorizonReport("cpu", "h-duplicate", 0, 0, F(12))
        second = HorizonReport("vdp", "h-duplicate", 0, 0, F(12))
        invalid = replace(base(), horizon_reports=(first, second))
        restored = restore(invalid)
        self.assertEqual(restored.code, Code.INVALID_INPUT)
        self.assertEqual(restored.state, invalid)

    def test_ph39_missing_profile_participant_declaration_blocks_admission(self):
        contract = Contract("port_write", ("cpu", "vdp"))
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph40_profile_declared_incomplete_participant_set_blocks_admission(self):
        contract = replace(base().contracts[0], participant_set_status=ParticipantSetStatus.INCOMPLETE)
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph41_unknown_profile_participant_completeness_blocks_admission(self):
        contract = replace(base().contracts[0], participant_set_status=ParticipantSetStatus.UNKNOWN)
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph42_profile_identity_mismatch_blocks_admission(self):
        contract = replace(base().contracts[0], profile_identity="SMS-PAL")
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph43_stale_profile_revision_blocks_admission(self):
        contract = replace(base().contracts[0], profile_revision=0)
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph44_empty_profile_participant_set_blocks_without_partial_frontier(self):
        contract = replace(base().contracts[0], participants=())
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph45_declared_but_absent_participant_blocks_without_partial_frontier(self):
        contract = replace(base().contracts[0], participants=("cpu", "vdp", "bus"))
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph46_direct_owner_must_be_in_profile_participant_set(self):
        contract = replace(base().contracts[0], participants=("vdp",))
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph47_duplicate_profile_participant_identity_is_invalid(self):
        contract = replace(base().contracts[0], participants=("cpu", "cpu"))
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INVALID_INPUT)
        self.assertEqual(result.state, state)

    def test_ph48_profile_declaration_ref_is_required_for_complete_claim(self):
        contract = replace(base().contracts[0], declaration_ref=None)
        state = replace(base(), contracts=(contract,))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.BLOCKED)
        self.assertEqual(result.state, state)

    def test_ph49_effective_frontier_is_unavailable_without_current_complete_declaration(self):
        contract = replace(base().contracts[0], participant_set_status=ParticipantSetStatus.UNKNOWN)
        state = replace(base(), contracts=(contract,))
        from progress_horizon_candidate import effective_frontier
        self.assertIsNone(effective_frontier(state, "port_write"))

    def test_ph50_admission_uses_exact_converted_progress_not_local_coordinates(self):
        state = base()
        conversions = (
            ClockConversion("cpu", "cpu-map-v2", "SMS-NTSC", 1, ConversionStatus.VALID, F(2), F(1)),
            ClockConversion("vdp", "vdp-map-v1", "SMS-NTSC", 1, ConversionStatus.VALID, F(1), F(0)),
        )
        state = replace(state, conversions=conversions)
        result = admit_input(state, event(F(5)))
        self.assertEqual(result.code, Code.LATE_INPUT)
        self.assertEqual(result.state, state)

    def test_ph51_exact_fractional_conversion_preserves_rational_coordinate(self):
        state = base()
        conversions = (
            ClockConversion("cpu", "cpu-map-rational", "SMS-NTSC", 1, ConversionStatus.VALID, F(3, 2), F(1, 3)),
            ClockConversion("vdp", "vdp-map-v1", "SMS-NTSC", 1, ConversionStatus.VALID, F(1), F(0)),
        )
        state = replace(state, conversions=conversions)
        result = admit_input(state, event(F(10, 3)))
        self.assertEqual(result.code, Code.LATE_INPUT)
        self.assertEqual(result.state, state)

    def test_ph52_missing_conversion_for_one_participant_is_indeterminate(self):
        state = replace(base(), conversions=base().conversions[:1])
        result = admit_input(state, event(F(5)))
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph53_nonpositive_conversion_ratio_is_indeterminate(self):
        state = base()
        conversions = (replace(state.conversions[0], local_to_common=F(0)), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph54_float_conversion_ratio_is_indeterminate_not_time_truth(self):
        state = base()
        conversions = (replace(state.conversions[0], local_to_common=1.5), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph55_profile_mismatched_conversion_is_indeterminate(self):
        state = base()
        conversions = (replace(state.conversions[0], profile_identity="SMS-PAL"), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph56_stale_profile_revision_conversion_is_indeterminate(self):
        state = base()
        conversions = (replace(state.conversions[0], profile_revision=0), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph57_duplicate_conversion_for_participant_is_indeterminate(self):
        state = base()
        conversions = state.conversions + (state.conversions[0],)
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph58_explicit_missing_conversion_status_is_indeterminate(self):
        state = base()
        conversions = (replace(state.conversions[0], status=ConversionStatus.MISSING), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph59_watermark_does_not_mask_invalid_participant_conversion(self):
        state = replace(base(), watermark=F(100))
        conversions = (replace(state.conversions[0], status=ConversionStatus.INVALID), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event(F(101)))
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph60_effective_frontier_is_unavailable_when_conversion_is_invalid(self):
        from progress_horizon_candidate import effective_frontier
        state = base()
        conversions = (replace(state.conversions[0], local_to_common=F(-1)), state.conversions[1])
        state = replace(state, conversions=conversions)
        self.assertIsNone(effective_frontier(state, "port_write"))

    def test_ph61_malformed_conversion_ledger_entry_cannot_be_ignored(self):
        state = replace(base(), conversions=base().conversions + (object(),))
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)

    def test_ph62_nonexact_common_offset_is_indeterminate(self):
        state = base()
        conversions = (replace(state.conversions[0], common_offset=0.25), state.conversions[1])
        state = replace(state, conversions=conversions)
        result = admit_input(state, event())
        self.assertEqual(result.code, Code.INDETERMINATE)
        self.assertEqual(result.state, state)


if __name__ == "__main__":
    unittest.main(verbosity=2)
