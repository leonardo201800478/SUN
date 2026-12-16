//! Deterministic composition of BUS-A08 participant-closure evidence.
//!
//! This is a candidate-only boundary. It does not authenticate evidence
//! locators, resolve the referenced causal-scope contents, run deadline/effect
//! preflight, canonicalize bytes, compute a digest, mutate a ledger, or publish W.
//! Those responsibilities remain outside A08-3.

use crate::{
    AdmissionProfileKey, CausalScopeReference, ClosureEvidenceId, ParticipantId,
    StructurallyValidatedWatermarkManifest, TimelineId, VerifiedParticipantClosure,
    WatermarkManifestVersion,
};
use sun_chronos_time::MachineTime;

/// Failure while composing a complete participant-closure candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkClosureCandidateError {
    /// The validated manifest or one of its required participant closures is incomplete.
    Blocked,
    /// A closure has invalid evidence identity, is duplicated or undeclared, or has a mismatched
    /// binding.
    InvalidInput,
}

/// Immutable, coordinator-composed set of exactly one closure per declared participant.
///
/// Closures are ordered by the stable numeric ParticipantId. This ordering is
/// an in-memory logical order only; it is not a canonical encoding or digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkClosureCandidate {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    manifest_version: WatermarkManifestVersion,
    causal_scope: CausalScopeReference,
    target: MachineTime,
    closures: Vec<VerifiedParticipantClosure>,
}

impl WatermarkClosureCandidate {
    /// Compose a candidate from a structurally validated manifest and closure proofs.
    ///
    /// The operation is read-only with respect to all inputs. On failure, no
    /// candidate is returned and no participant, manifest, or coordinator state
    /// is mutated. Every closure must match the exact profile/revision/contract,
    /// timeline and target, and each declared participant must occur exactly once.
    pub fn build(
        manifest: StructurallyValidatedWatermarkManifest<'_>,
        target: MachineTime,
        closures: &[VerifiedParticipantClosure],
    ) -> Result<Self, WatermarkClosureCandidateError> {
        let declared = manifest.participants();
        let mut ordered = Vec::with_capacity(closures.len());

        // Structural defects take precedence over a missing-attestation result.
        for closure in closures {
            if closure.profile() != manifest.profile()
                || closure.timeline() != manifest.timeline()
                || closure.through() != target
                || closure.evidence().as_str().is_empty()
                || !declared.contains(&closure.participant())
                || ordered
                    .iter()
                    .any(|existing: &VerifiedParticipantClosure| {
                        existing.participant() == closure.participant()
                    })
            {
                return Err(WatermarkClosureCandidateError::InvalidInput);
            }

            ordered.push(*closure);
        }

        // A declared participant without exactly one closure blocks composition.
        if declared
            .iter()
            .any(|participant| {
                !ordered
                    .iter()
                    .any(|closure| closure.participant() == *participant)
            })
        {
            return Err(WatermarkClosureCandidateError::Blocked);
        }

        // ParticipantId is the stable typed identity; never use input order or
        // allocation/hash iteration as the candidate's logical ordering.
        ordered.sort_unstable_by_key(|closure| closure.participant().get());

        Ok(Self {
            profile: manifest.profile(),
            timeline: manifest.timeline(),
            manifest_version: manifest.version(),
            causal_scope: manifest.causal_scope(),
            target,
            closures: ordered,
        })
    }

    pub const fn profile(&self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(&self) -> TimelineId {
        self.timeline
    }

    pub const fn manifest_version(&self) -> WatermarkManifestVersion {
        self.manifest_version
    }

    pub const fn causal_scope(&self) -> CausalScopeReference {
        self.causal_scope
    }

    pub const fn target(&self) -> MachineTime {
        self.target
    }

    pub fn closures(&self) -> &[VerifiedParticipantClosure] {
        &self.closures
    }

    pub fn participant_count(&self) -> usize {
        self.closures.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CausalScopeDisposition, CausalScopeId, CausalScopeRevision, ContractVersion, ProfileId,
        ProfileRevision, SyntheticClosureFixture, WatermarkManifestDefinition,
        WatermarkManifestDisposition, issue_synthetic_closure,
    };

    fn profile() -> AdmissionProfileKey {
        AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(22),
        )
    }

    fn timeline() -> TimelineId {
        TimelineId::new("synthetic.common.timeline").unwrap()
    }

    fn scope() -> CausalScopeReference {
        CausalScopeReference::new(
            CausalScopeId::new("synthetic.causal.scope").unwrap(),
            CausalScopeRevision::new(3).unwrap(),
            CausalScopeDisposition::Declared,
        )
    }

    fn manifest(
        participants: &[ParticipantId],
    ) -> StructurallyValidatedWatermarkManifest<'_> {
        WatermarkManifestDefinition::new(
            profile(),
            timeline(),
            WatermarkManifestVersion::new(1).unwrap(),
            WatermarkManifestDisposition::Complete,
            participants,
            scope(),
        )
        .validate()
        .unwrap()
    }

    fn closure(
        profile: AdmissionProfileKey,
        participant: ParticipantId,
        timeline: TimelineId,
        target: u128,
        evidence: &'static str,
    ) -> VerifiedParticipantClosure {
        issue_synthetic_closure(
            profile,
            participant,
            timeline,
            MachineTime::from_ticks(target),
            ClosureEvidenceId::new(evidence).unwrap(),
            SyntheticClosureFixture,
        )
    }

    fn valid_closures() -> [VerifiedParticipantClosure; 2] {
        [
            closure(
                profile(),
                ParticipantId::new(29),
                timeline(),
                123,
                "fixture:29",
            ),
            closure(
                profile(),
                ParticipantId::new(11),
                timeline(),
                123,
                "fixture:11",
            ),
        ]
    }

    #[test]
    fn builds_exact_complete_candidate_and_sorts_by_typed_participant_identity() {
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let closures = valid_closures();
        let candidate = WatermarkClosureCandidate::build(
            manifest(&participants),
            MachineTime::from_ticks(123),
            &closures,
        )
        .unwrap();

        assert_eq!(candidate.profile(), profile());
        assert_eq!(candidate.timeline(), timeline());
        assert_eq!(candidate.target(), MachineTime::from_ticks(123));
        assert_eq!(candidate.participant_count(), 2);
        assert_eq!(
            candidate.closures()[0].participant(),
            ParticipantId::new(11)
        );
        assert_eq!(
            candidate.closures()[1].participant(),
            ParticipantId::new(29)
        );
    }

    #[test]
    fn missing_attestation_is_blocked() {
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let closures = [closure(
            profile(),
            participants[0],
            timeline(),
            123,
            "fixture:11",
        )];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::Blocked)
        );
    }

    #[test]
    fn duplicate_attestation_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let duplicate = closure(profile(), participants[0], timeline(), 123, "fixture:11");
        let closures = [duplicate, duplicate];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn extra_attestation_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let closures = [
            closure(
                profile(),
                participants[0],
                timeline(),
                123,
                "fixture:11",
            ),
            closure(
                profile(),
                ParticipantId::new(29),
                timeline(),
                123,
                "fixture:29",
            ),
        ];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn undeclared_participant_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let closures = [closure(
            profile(),
            ParticipantId::new(29),
            timeline(),
            123,
            "fixture:29",
        )];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn profile_mismatch_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let other = AdmissionProfileKey::new(
            ProfileId::new("synthetic.other").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(22),
        );
        let closures = [closure(
            other,
            participants[0],
            timeline(),
            123,
            "fixture:11",
        )];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn revision_mismatch_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let other = AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(8),
            ContractVersion::new(22),
        );
        let closures = [closure(other, participants[0], timeline(), 123, "fixture:11")];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn contract_mismatch_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let other = AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(23),
        );
        let closures = [closure(other, participants[0], timeline(), 123, "fixture:11")];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn timeline_mismatch_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let other = TimelineId::new("synthetic.other.timeline").unwrap();
        let closures = [closure(
            profile(),
            participants[0],
            other,
            123,
            "fixture:11",
        )];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn target_mismatch_is_invalid_input() {
        let participants = [ParticipantId::new(11)];
        let closures = [closure(
            profile(),
            participants[0],
            timeline(),
            124,
            "fixture:11",
        )];
        assert_eq!(
            WatermarkClosureCandidate::build(
                manifest(&participants),
                MachineTime::from_ticks(123),
                &closures
            ),
            Err(WatermarkClosureCandidateError::InvalidInput)
        );
    }

    #[test]
    fn permutation_of_input_attestations_produces_identical_candidate() {
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let first = valid_closures();
        let reversed = [first[1], first[0]];
        let a = WatermarkClosureCandidate::build(
            manifest(&participants),
            MachineTime::from_ticks(123),
            &first,
        )
        .unwrap();
        let b = WatermarkClosureCandidate::build(
            manifest(&participants),
            MachineTime::from_ticks(123),
            &reversed,
        )
        .unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn unresolved_manifest_is_blocked_before_candidate_construction() {
        let participants = [ParticipantId::new(11)];
        let unresolved = WatermarkManifestDefinition::new(
            profile(),
            timeline(),
            WatermarkManifestVersion::new(1).unwrap(),
            WatermarkManifestDisposition::Unresolved,
            &participants,
            scope(),
        );
        assert_eq!(unresolved.validate(), Err(crate::WatermarkManifestError::Blocked));
    }

    #[test]
    fn empty_evidence_identity_cannot_be_constructed() {
        assert_eq!(ClosureEvidenceId::new(""), None);
    }
}
