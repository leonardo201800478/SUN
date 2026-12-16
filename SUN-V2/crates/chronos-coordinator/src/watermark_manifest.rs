//! Structural representation of the profile-wide participant manifest for BUS-A08.
//!
//! This increment deliberately stops at structural validation. A validated
//! definition is not an owner attestation, a trusted production registry entry,
//! a closure candidate, or authority to publish a machine watermark. The
//! production registry remains empty until a separately reviewed profile
//! declaration and its evidence are available.

use crate::{AdmissionProfileKey, ParticipantId, TimelineId};

/// Version of the profile-owned machine-watermark manifest format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WatermarkManifestVersion(u32);

impl WatermarkManifestVersion {
    /// Creates a non-zero manifest format version.
    pub const fn new(value: u32) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Stable identity of a separately versioned causal dependency/independence scope.
///
/// The identifier names the reviewed scope declaration; it does not encode or
/// infer any relationship, ordering, clock, phase, or hardware fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CausalScopeId(&'static str);

impl CausalScopeId {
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

/// Revision of the separately versioned causal dependency/independence scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CausalScopeRevision(u32);

impl CausalScopeRevision {
    pub const fn new(value: u32) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Whether the manifest explicitly declares its causal-scope reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CausalScopeDisposition {
    /// A scope declaration is named by ID and revision; its content is not verified here.
    Declared,
    /// The dependency/independence scope is not established.
    Unresolved,
}

/// Versioned reference to the profile's dependency/independence declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CausalScopeReference {
    id: CausalScopeId,
    revision: CausalScopeRevision,
    disposition: CausalScopeDisposition,
}

impl CausalScopeReference {
    pub const fn new(
        id: CausalScopeId,
        revision: CausalScopeRevision,
        disposition: CausalScopeDisposition,
    ) -> Self {
        Self {
            id,
            revision,
            disposition,
        }
    }

    pub const fn id(self) -> CausalScopeId {
        self.id
    }

    pub const fn revision(self) -> CausalScopeRevision {
        self.revision
    }

    pub const fn disposition(self) -> CausalScopeDisposition {
        self.disposition
    }
}

/// Whether the profile declares its machine-wide participant set complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WatermarkManifestDisposition {
    /// The profile owner declares the participant set complete for this revision.
    Complete,
    /// Completeness has not been established; closure must remain blocked.
    Unresolved,
}

/// Profile-owned declaration of all participants relevant to machine watermark W.
///
/// This is a definition input, not a trusted registry entry. Structural
/// validation checks identity, explicit completeness, and duplicate/empty
/// participants only. It does not authenticate the owner, resolve the referenced
/// causal scope, prove participant closure, or authorize any operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkManifestDefinition<'a> {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    version: WatermarkManifestVersion,
    disposition: WatermarkManifestDisposition,
    participants: &'a [ParticipantId],
    causal_scope: CausalScopeReference,
}

impl<'a> WatermarkManifestDefinition<'a> {
    pub const fn new(
        profile: AdmissionProfileKey,
        timeline: TimelineId,
        version: WatermarkManifestVersion,
        disposition: WatermarkManifestDisposition,
        participants: &'a [ParticipantId],
        causal_scope: CausalScopeReference,
    ) -> Self {
        Self {
            profile,
            timeline,
            version,
            disposition,
            participants,
            causal_scope,
        }
    }

    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(self) -> TimelineId {
        self.timeline
    }

    pub const fn version(self) -> WatermarkManifestVersion {
        self.version
    }

    pub const fn disposition(self) -> WatermarkManifestDisposition {
        self.disposition
    }

    pub const fn participants(self) -> &'a [ParticipantId] {
        self.participants
    }

    pub const fn causal_scope(self) -> CausalScopeReference {
        self.causal_scope
    }

    /// Validates structure without granting trust or production authority.
    pub fn validate(
        self,
    ) -> Result<StructurallyValidatedWatermarkManifest<'a>, WatermarkManifestError> {
        if self.disposition == WatermarkManifestDisposition::Unresolved
            || self.participants.is_empty()
            || self.causal_scope.disposition == CausalScopeDisposition::Unresolved
        {
            return Err(WatermarkManifestError::Blocked);
        }

        for (index, participant) in self.participants.iter().enumerate() {
            if self.participants[..index].contains(participant) {
                return Err(WatermarkManifestError::InvalidInput);
            }
        }

        Ok(StructurallyValidatedWatermarkManifest {
            profile: self.profile,
            timeline: self.timeline,
            version: self.version,
            participants: self.participants,
            causal_scope: self.causal_scope,
        })
    }
}

/// Result of structural manifest validation; it is not a trusted profile entry or closure evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructurallyValidatedWatermarkManifest<'a> {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    version: WatermarkManifestVersion,
    participants: &'a [ParticipantId],
    causal_scope: CausalScopeReference,
}

impl<'a> StructurallyValidatedWatermarkManifest<'a> {
    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(self) -> TimelineId {
        self.timeline
    }

    pub const fn version(self) -> WatermarkManifestVersion {
        self.version
    }

    pub const fn participants(self) -> &'a [ParticipantId] {
        self.participants
    }

    pub const fn participant_count(self) -> usize {
        self.participants.len()
    }

    pub const fn causal_scope(self) -> CausalScopeReference {
        self.causal_scope
    }
}

/// Structural failure while validating a machine-watermark manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkManifestError {
    /// The manifest, participant set, or causal-scope declaration is unresolved.
    Blocked,
    /// The manifest contains a structurally invalid identity or duplicate.
    InvalidInput,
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

    fn scope(disposition: CausalScopeDisposition) -> CausalScopeReference {
        CausalScopeReference::new(
            CausalScopeId::new("synthetic.causal.scope").unwrap(),
            CausalScopeRevision::new(3).unwrap(),
            disposition,
        )
    }

    fn manifest(
        participants: &[ParticipantId],
        disposition: WatermarkManifestDisposition,
        scope_disposition: CausalScopeDisposition,
    ) -> WatermarkManifestDefinition<'_> {
        WatermarkManifestDefinition::new(
            profile(),
            TimelineId::new("synthetic.common.timeline").unwrap(),
            WatermarkManifestVersion::new(1).unwrap(),
            disposition,
            participants,
            scope(scope_disposition),
        )
    }

    #[test]
    fn complete_manifest_preserves_exact_profile_timeline_version_and_participants() {
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let validated = manifest(
            &participants,
            WatermarkManifestDisposition::Complete,
            CausalScopeDisposition::Declared,
        )
        .validate()
        .unwrap();

        assert_eq!(validated.profile(), profile());
        assert_eq!(
            validated.timeline(),
            TimelineId::new("synthetic.common.timeline").unwrap()
        );
        assert_eq!(validated.version().get(), 1);
        assert_eq!(validated.participants(), participants.as_slice());
        assert_eq!(validated.participant_count(), 2);
        assert_eq!(
            validated.causal_scope().id().as_str(),
            "synthetic.causal.scope"
        );
        assert_eq!(validated.causal_scope().revision().get(), 3);
    }

    #[test]
    fn unresolved_manifest_is_blocked() {
        let participants = [ParticipantId::new(11)];
        assert_eq!(
            manifest(
                &participants,
                WatermarkManifestDisposition::Unresolved,
                CausalScopeDisposition::Declared,
            )
            .validate(),
            Err(WatermarkManifestError::Blocked)
        );
    }

    #[test]
    fn empty_participant_set_is_blocked_not_a_complete_empty_manifest() {
        assert_eq!(
            manifest(
                &[],
                WatermarkManifestDisposition::Complete,
                CausalScopeDisposition::Declared,
            )
            .validate(),
            Err(WatermarkManifestError::Blocked)
        );
    }

    #[test]
    fn unresolved_causal_scope_is_blocked() {
        let participants = [ParticipantId::new(11)];
        assert_eq!(
            manifest(
                &participants,
                WatermarkManifestDisposition::Complete,
                CausalScopeDisposition::Unresolved,
            )
            .validate(),
            Err(WatermarkManifestError::Blocked)
        );
    }

    #[test]
    fn duplicate_participant_identity_is_invalid() {
        let participants = [
            ParticipantId::new(11),
            ParticipantId::new(29),
            ParticipantId::new(11),
        ];
        assert_eq!(
            manifest(
                &participants,
                WatermarkManifestDisposition::Complete,
                CausalScopeDisposition::Declared,
            )
            .validate(),
            Err(WatermarkManifestError::InvalidInput)
        );
    }

    #[test]
    fn manifest_and_scope_versions_must_be_nonzero() {
        assert_eq!(WatermarkManifestVersion::new(0), None);
        assert_eq!(CausalScopeRevision::new(0), None);
        assert_eq!(CausalScopeId::new(""), None);
    }

    #[test]
    fn structural_validation_preserves_manifest_identity_without_watermark_authority() {
        let participants = [ParticipantId::new(11)];
        let validated = manifest(
            &participants,
            WatermarkManifestDisposition::Complete,
            CausalScopeDisposition::Declared,
        )
        .validate()
        .unwrap();

        assert_eq!(validated.participant_count(), 1);
        // Structural validation does not issue closure evidence or a watermark.
    }
}
