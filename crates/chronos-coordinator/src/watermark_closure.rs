//! Opaque participant-closure evidence for BUS-A08.
//!
//! A closure value binds one participant's claimed local closure to an exact
//! profile revision, common timeline, target and evidence reference. The type
//! does not calculate closure from progress, timestamps or caller-provided
//! digests. Its fields are private and this module intentionally has no
//! production issuer: a real issuer must live with the participant owner and
//! prove every local-closure condition before it can be added in a later,
//! evidence-backed increment.
//!
//! The only issuer in this increment is private and compiled under `cfg(test)`.
//! It accepts an explicit synthetic fixture marker; it cannot be called by
//! production code and its output is not evidence about SMS hardware.

use crate::{AdmissionProfileKey, ParticipantId, TimelineId};
use sun_chronos_time::MachineTime;

/// Stable locator for the source evidence supporting a participant closure.
///
/// This is an opaque provenance reference, not a digest, signature, owner
/// identity, or proof by itself. Canonical encoding and digest selection remain
/// deferred to A08-5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClosureEvidenceId(&'static str);

impl ClosureEvidenceId {
    /// Creates a non-empty evidence locator.
    pub const fn new(value: &'static str) -> Option<Self> {
        if value.is_empty() {
            None
        } else {
            Some(Self(value))
        }
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Opaque evidence that one declared participant is causally closed through a target.
///
/// A legitimate production value must mean that its owner has:
/// - applied every local transition and effect due through `through`;
/// - resolved or explicitly represented every obligation that can affect that target;
/// - no unresolved local causal conflict capable of changing the result through that target; and
/// - retained only effects strictly later than the target.
///
/// This increment defines the binding contract only. It does not provide a
/// production issuer or independently verify those statements. Synthetic
/// construction is private to unit tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedParticipantClosure {
    profile: AdmissionProfileKey,
    participant: ParticipantId,
    timeline: TimelineId,
    through: MachineTime,
    evidence: ClosureEvidenceId,
}

impl VerifiedParticipantClosure {
    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn participant(self) -> ParticipantId {
        self.participant
    }

    pub const fn timeline(self) -> TimelineId {
        self.timeline
    }

    /// Common-timeline target through which the owner claims causal closure.
    pub const fn through(self) -> MachineTime {
        self.through
    }

    pub const fn evidence(self) -> ClosureEvidenceId {
        self.evidence
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct SyntheticClosureFixture;

#[cfg(test)]
pub(crate) fn issue_synthetic_closure(
    profile: AdmissionProfileKey,
    participant: ParticipantId,
    timeline: TimelineId,
    through: MachineTime,
    evidence: ClosureEvidenceId,
    _fixture: SyntheticClosureFixture,
) -> VerifiedParticipantClosure {
    VerifiedParticipantClosure {
        profile,
        participant,
        timeline,
        through,
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ContractVersion, ProfileId, ProfileRevision};

    fn profile() -> AdmissionProfileKey {
        AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(22),
        )
    }

    fn closure(
        participant: ParticipantId,
        timeline: TimelineId,
        through: u128,
        evidence: &'static str,
    ) -> VerifiedParticipantClosure {
        issue_synthetic_closure(
            profile(),
            participant,
            timeline,
            MachineTime::from_ticks(through),
            ClosureEvidenceId::new(evidence).unwrap(),
            SyntheticClosureFixture,
        )
    }

    #[test]
    fn synthetic_closure_preserves_exact_profile_participant_timeline_target_and_evidence() {
        let participant = ParticipantId::new(11);
        let timeline = TimelineId::new("synthetic.common.timeline").unwrap();
        let closure = closure(participant, timeline, 123, "fixture:closure:participant-11");

        assert_eq!(closure.profile(), profile());
        assert_eq!(closure.participant(), participant);
        assert_eq!(closure.timeline(), timeline);
        assert_eq!(closure.through(), MachineTime::from_ticks(123));
        assert_eq!(
            closure.evidence().as_str(),
            "fixture:closure:participant-11"
        );
    }

    #[test]
    fn closure_identity_is_not_interchangeable_across_participants_or_targets() {
        let timeline = TimelineId::new("synthetic.common.timeline").unwrap();
        let first = closure(
            ParticipantId::new(11),
            timeline,
            123,
            "fixture:closure:first",
        );
        let other_participant = closure(
            ParticipantId::new(29),
            timeline,
            123,
            "fixture:closure:other-participant",
        );
        let other_target = closure(
            ParticipantId::new(11),
            timeline,
            124,
            "fixture:closure:other-target",
        );

        assert_ne!(first, other_participant);
        assert_ne!(first, other_target);
    }

    #[test]
    fn empty_evidence_locator_is_rejected() {
        assert_eq!(ClosureEvidenceId::new(""), None);
    }

    #[test]
    fn closure_is_bound_to_exact_profile_revision_and_contract() {
        let participant = ParticipantId::new(11);
        let timeline = TimelineId::new("synthetic.common.timeline").unwrap();
        let first = issue_synthetic_closure(
            profile(),
            participant,
            timeline,
            MachineTime::from_ticks(123),
            ClosureEvidenceId::new("fixture:closure:profile-7").unwrap(),
            SyntheticClosureFixture,
        );
        let other_revision = AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(8),
            ContractVersion::new(22),
        );
        let other_contract = AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(23),
        );
        let revision_mismatch = issue_synthetic_closure(
            other_revision,
            participant,
            timeline,
            MachineTime::from_ticks(123),
            ClosureEvidenceId::new("fixture:closure:profile-8").unwrap(),
            SyntheticClosureFixture,
        );
        let contract_mismatch = issue_synthetic_closure(
            other_contract,
            participant,
            timeline,
            MachineTime::from_ticks(123),
            ClosureEvidenceId::new("fixture:closure:contract-23").unwrap(),
            SyntheticClosureFixture,
        );

        assert_ne!(first, revision_mismatch);
        assert_ne!(first, contract_mismatch);
    }
}
