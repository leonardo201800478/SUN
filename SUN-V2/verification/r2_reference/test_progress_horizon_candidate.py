"""PH-01..PH-26: non-normative logical progress/horizon/grant properties."""
import unittest
from dataclasses import replace
from fractions import Fraction as F

from progress_horizon_candidate import (
    Code, Contract, GrantStatus, Input, Participant, State, begin_grant,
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
        (Contract("port_write", ("cpu", "vdp")),),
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
        result = publish_horizon(state, "cpu", 0, 0, F(9))
        self.assertEqual(result.code, Code.FENCED)
        self.assertEqual(result.state, state)

    def test_ph07_horizon_report_from_old_progress_revision_is_fenced(self):
        state = report_progress(base(), "cpu", "r1", 1, F(3)).state
        result = publish_horizon(state, "cpu", 0, 0, F(9))
        self.assertEqual(result.code, Code.FENCED)
        self.assertEqual(result.state, state)

    def test_ph08_horizon_cannot_be_behind_committed_progress(self):
        result = publish_horizon(base(), "cpu", 0, 0, F(1))
        self.assertEqual(result.code, Code.INVARIANT_VIOLATION)
        self.assertEqual(result.state, base())

    def test_ph09_current_horizon_is_bound_to_generation_and_revision(self):
        result = publish_horizon(base(), "cpu", 0, 0, F(12))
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

    def test_ph24_admission_fences_inflight_grant_before_later_commit(self):
        state = begin_grant(grant(base()), "g1").state
        admitted = admit_input(state, event())
        self.assertEqual(admitted.code, Code.OK)
        committed = commit_grant(admitted.state, "g1")
        self.assertEqual(committed.code, Code.FENCED)
        self.assertEqual(committed.state, admitted.state)

    def test_ph25_progress_commit_linearized_before_admission_makes_input_late(self):
        state = begin_grant(grant(base()), "g1").state
        committed = commit_grant(state, "g1")
        admitted = admit_input(committed.state, event(F(4)))
        self.assertEqual(admitted.code, Code.LATE_INPUT)
        self.assertEqual(admitted.state, committed.state)

    def test_ph26_admission_linearized_before_commit_fences_without_rollback(self):
        state = begin_grant(grant(base()), "g1").state
        admitted = admit_input(state, event(F(5)))
        fenced = commit_grant(admitted.state, "g1")
        self.assertEqual(fenced.code, Code.FENCED)
        self.assertEqual(fenced.state, admitted.state)
        self.assertEqual(next(p.progress for p in fenced.state.participants if p.identity == "cpu"), F(2))

    def test_ph27_unaffected_participant_grant_survives_admission(self):
        state = issue_grant(base(), "psg", "psg-grant", F(3)).state
        result = admit_input(state, event())
        self.assertEqual(result.state.grants[0].status, GrantStatus.ISSUED)

    def test_ph28_progress_report_fences_inflight_grant(self):
        state = begin_grant(grant(base()), "g1").state
        result = report_progress(state, "cpu", "external-r1", 1, F(3))
        self.assertEqual(result.code, Code.OK)
        self.assertEqual(result.state.grants[0].status, GrantStatus.FENCED)

    def test_ph29_snapshot_restore_preserves_inflight_grant_and_ledgers(self):
        state = begin_grant(grant(base()), "g1").state
        state = admit_input(state, event()).state
        restored = restore(snapshot(state))
        self.assertEqual(restored.code, Code.OK)
        self.assertEqual(restored.state, state)
        self.assertEqual(restored.state.grants[0].status, GrantStatus.FENCED)
        self.assertEqual(restored.state.admission_revision, 1)

    def test_ph30_duplicate_admission_is_idempotent_and_does_not_refence(self):
        once = admit_input(base(), event()).state
        twice = admit_input(once, event())
        self.assertEqual(twice.code, Code.OK)
        self.assertEqual(twice.state, once)


if __name__ == "__main__":
    unittest.main(verbosity=2)
