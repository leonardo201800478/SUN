//! Typed, fail-closed admission profile registry.
//!
//! The production registry intentionally contains no SMS entries. A profile
//! can be resolved only from coordinator-owned definitions; callers can select
//! a key but cannot provide or mutate trusted participant declarations.
//! Clock conversion and profile-bound progress remain a separate A07 step.

use core::num::{NonZeroU32, NonZeroU64};

use crate::{AdmissionClass, AdmissionError};

/// Stable key for a named compatibility profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileId(&'static str);

impl ProfileId {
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

/// Monotonic revision of a profile definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileRevision(NonZeroU32);

impl ProfileRevision {
    pub const fn new(value: u32) -> Option<Self> {
        match NonZeroU32::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// Exact version of the temporal contract used by a profile definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContractVersion(NonZeroU32);

impl ContractVersion {
    pub const fn new(value: u32) -> Option<Self> {
        match NonZeroU32::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// Stable CHRONOS participant identity; not a device enum or display label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParticipantId(NonZeroU64);

impl ParticipantId {
    pub const fn new(value: u64) -> Option<Self> {
        match NonZeroU64::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

/// Device family identity. A family label does not imply a hardware revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceFamilyId(&'static str);

impl DeviceFamilyId {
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

/// Hardware revision is explicit; UNKNOWN is never an exact-revision wildcard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceRevision {
    Unknown,
    Exact(NonZeroU32),
}

impl DeviceRevision {
    pub const fn exact(value: u32) -> Option<Self> {
        match NonZeroU32::new(value) {
            Some(value) => Some(Self::Exact(value)),
            None => None,
        }
    }
}

/// Hardware family and revision as one identity value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceIdentity {
    family: DeviceFamilyId,
    revision: DeviceRevision,
}

impl DeviceIdentity {
    pub const fn new(family: DeviceFamilyId, revision: DeviceRevision) -> Self {
        Self { family, revision }
    }

    pub const fn family(self) -> DeviceFamilyId {
        self.family
    }

    pub const fn revision(self) -> DeviceRevision {
        self.revision
    }
}

/// Software-visible operation scope; it is deliberately narrower than a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperationId(&'static str);

impl OperationId {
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

/// Evidence classification used by the admission trust boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvidenceClass {
    Fact,
    Observation,
    Hypothesis,
    Unknown,
}

/// Immutable digest and exact scope of evidence supporting a participant binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
enum EvidenceReviewDisposition {
    Accepted,
    Pending,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct EvidenceRef {
    digest: [u8; 32],
    class: EvidenceClass,
    source_locator: &'static str,
    source_revision: &'static str,
    review: EvidenceReviewDisposition,
    profile: ProfileId,
    profile_revision: ProfileRevision,
    contract: ContractVersion,
    device: DeviceIdentity,
    operation: OperationId,
    observation_scenario: Option<&'static str>,
}

/// Exact participant-to-device/operation binding owned by a profile definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ParticipantBinding {
    participant: ParticipantId,
    device: DeviceIdentity,
    operation: OperationId,
    profile: ProfileId,
    profile_revision: ProfileRevision,
    contract: ContractVersion,
    evidence: EvidenceRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum ClassDisposition {
    Unresolved,
    Resolved(&'static [ParticipantBinding]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClassAdmissionDefinition {
    class: AdmissionClass,
    disposition: ClassDisposition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProfileDefinition {
    key: AdmissionProfileKey,
    classes: &'static [ClassAdmissionDefinition],
}

/// Exact profile/revision/contract selector accepted from a caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AdmissionProfileKey {
    profile: ProfileId,
    revision: ProfileRevision,
    contract: ContractVersion,
}

impl AdmissionProfileKey {
    pub const fn new(
        profile: ProfileId,
        revision: ProfileRevision,
        contract: ContractVersion,
    ) -> Self {
        Self {
            profile,
            revision,
            contract,
        }
    }

    pub const fn profile(self) -> ProfileId {
        self.profile
    }

    pub const fn revision(self) -> ProfileRevision {
        self.revision
    }

    pub const fn contract(self) -> ContractVersion {
        self.contract
    }
}

/// Opaque result of a successful coordinator-owned registry lookup.
///
/// Its fields and construction remain private. This type is not yet consumed by
/// A(E); profile-bound progress/conversion provenance is the next A07 increment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedAdmissionProfile {
    key: AdmissionProfileKey,
    class: AdmissionClass,
    bindings: &'static [ParticipantBinding],
}

impl VerifiedAdmissionProfile {
    pub const fn key(self) -> AdmissionProfileKey {
        self.key
    }

    pub const fn class(self) -> AdmissionClass {
        self.class
    }

    pub const fn participant_count(self) -> usize {
        self.bindings.len()
    }
}

// Deliberately empty: no reviewed SMS participant sets or exact production
// clock/provenance manifests have been approved for any admission class.
const PRODUCTION_REGISTRY: &[ProfileDefinition] = &[];

/// Resolve one class from the immutable coordinator-owned production registry.
///
/// Unknown profiles, revisions, contracts, missing classes, and unresolved
/// class definitions fail closed. No caller-provided participant list is
/// accepted by this API.
pub fn resolve_admission_profile(
    key: AdmissionProfileKey,
    class: AdmissionClass,
) -> Result<VerifiedAdmissionProfile, AdmissionError> {
    resolve_from_registry(PRODUCTION_REGISTRY, key, class)
}

fn resolve_from_registry(
    registry: &[ProfileDefinition],
    key: AdmissionProfileKey,
    class: AdmissionClass,
) -> Result<VerifiedAdmissionProfile, AdmissionError> {
    let mut matching_profiles = registry.iter().filter(|entry| entry.key == key);
    let Some(profile) = matching_profiles.next() else {
        return Err(AdmissionError::Blocked);
    };
    if matching_profiles.next().is_some() {
        return Err(AdmissionError::InvalidInput);
    }

    let mut matching_classes = profile
        .classes
        .iter()
        .filter(|definition| definition.class == class);
    let Some(definition) = matching_classes.next() else {
        return Err(AdmissionError::Blocked);
    };
    if matching_classes.next().is_some() {
        return Err(AdmissionError::InvalidInput);
    }

    let bindings = match definition.disposition {
        ClassDisposition::Unresolved => return Err(AdmissionError::Blocked),
        ClassDisposition::Resolved(bindings) if bindings.is_empty() => {
            return Err(AdmissionError::Blocked);
        }
        ClassDisposition::Resolved(bindings) => bindings,
    };

    validate_bindings(key, bindings)?;

    Ok(VerifiedAdmissionProfile {
        key,
        class,
        bindings,
    })
}

fn validate_bindings(
    key: AdmissionProfileKey,
    bindings: &[ParticipantBinding],
) -> Result<(), AdmissionError> {
    for (index, binding) in bindings.iter().enumerate() {
        if bindings[..index]
            .iter()
            .any(|prior| prior.participant == binding.participant)
        {
            return Err(AdmissionError::InvalidInput);
        }

        if binding.profile != key.profile
            || binding.profile_revision != key.revision
            || binding.contract != key.contract
            || binding.device.family.0.is_empty()
            || binding.operation.0.is_empty()
            || binding.evidence.device != binding.device
            || binding.evidence.profile != key.profile
            || binding.evidence.profile_revision != key.revision
            || binding.evidence.contract != key.contract
            || binding.evidence.device_family != binding.device_family
            || binding.evidence.device_revision != binding.device_revision
            || binding.evidence.operation != binding.operation
            || binding.evidence.source_locator.is_empty()
            || binding.evidence.source_revision.is_empty()
            || binding.evidence.digest.iter().all(|byte| *byte == 0)
        {
            return Err(AdmissionError::InvalidInput);
        }

        // UNKNOWN is retained as data, but it cannot authorize a binding.
        match binding.device.revision {
            DeviceRevision::Unknown => return Err(AdmissionError::Blocked),
            DeviceRevision::Exact(revision) => {
                let _revision_number = revision.get();
            }
        }

        if binding.evidence.review != EvidenceReviewDisposition::Accepted {
            return Err(AdmissionError::Blocked);
        }

        match binding.evidence.class {
            EvidenceClass::Fact => {}
            EvidenceClass::Observation => {
                if binding
                    .evidence
                    .observation_scenario
                    .is_none_or(str::is_empty)
                {
                    return Err(AdmissionError::Blocked);
                }
            }
            EvidenceClass::Hypothesis | EvidenceClass::Unknown => {
                return Err(AdmissionError::Blocked);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: ProfileId = ProfileId("fixture-profile");
    const REVISION: ProfileRevision = ProfileRevision(NonZeroU32::MIN);
    const CONTRACT: ContractVersion = ContractVersion(NonZeroU32::MIN);
    const PARTICIPANT: ParticipantId = ParticipantId(NonZeroU64::MIN);
    const FAMILY: DeviceFamilyId = DeviceFamilyId("fixture-device");
    const DEVICE_REVISION: DeviceRevision =
        DeviceRevision::Exact(NonZeroU32::MIN);
    const OPERATION: OperationId = OperationId("fixture-deadline-cancel");
    const KEY: AdmissionProfileKey = AdmissionProfileKey::new(PROFILE, REVISION, CONTRACT);

    const FACT_EVIDENCE: EvidenceRef = EvidenceRef {
        digest: [1; 32],
        class: EvidenceClass::Fact,
        source_locator: "fixture://reviewed-contract",
        source_revision: "fixture-revision-1",
        review: EvidenceReviewDisposition::Accepted,
        profile: PROFILE,
        profile_revision: REVISION,
        contract: CONTRACT,
        device: DeviceIdentity::new(FAMILY, DEVICE_REVISION),
        operation: OPERATION,
        observation_scenario: None,
    };

    const BINDING: ParticipantBinding = ParticipantBinding {
        participant: PARTICIPANT,
        device_family: FAMILY,
        device_revision: DEVICE_REVISION,
        operation: OPERATION,
        profile: PROFILE,
        profile_revision: REVISION,
        contract: CONTRACT,
        evidence: FACT_EVIDENCE,
    };

    const BINDINGS: &[ParticipantBinding] = &[BINDING];
    const CLASSES: &[ClassAdmissionDefinition] = &[ClassAdmissionDefinition {
        class: AdmissionClass::DeadlineCancel,
        disposition: ClassDisposition::Resolved(BINDINGS),
    }];
    const FIXTURE_REGISTRY: &[ProfileDefinition] = &[ProfileDefinition {
        key: KEY,
        classes: CLASSES,
    }];

    #[test]
    fn production_registry_has_no_authoritative_sms_profile() {
        assert_eq!(
            resolve_admission_profile(KEY, AdmissionClass::DeadlineCancel),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn reviewed_fixture_resolves_exact_profile_revision_contract_and_class() {
        let verified =
            resolve_from_registry(FIXTURE_REGISTRY, KEY, AdmissionClass::DeadlineCancel).unwrap();

        assert_eq!(verified.key(), KEY);
        assert_eq!(verified.class(), AdmissionClass::DeadlineCancel);
        assert_eq!(verified.participant_count(), 1);
    }

    #[test]
    fn unknown_profile_revision_or_contract_is_blocked() {
        let other_revision =
            AdmissionProfileKey::new(PROFILE, ProfileRevision(NonZeroU32::new(2).unwrap()), CONTRACT);
        let other_contract =
            AdmissionProfileKey::new(PROFILE, REVISION, ContractVersion(NonZeroU32::new(2).unwrap()));

        assert_eq!(
            resolve_from_registry(FIXTURE_REGISTRY, other_revision, AdmissionClass::DeadlineCancel),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_from_registry(FIXTURE_REGISTRY, other_contract, AdmissionClass::DeadlineCancel),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn absent_or_unresolved_class_is_blocked() {
        let unresolved_classes = &[ClassAdmissionDefinition {
            class: AdmissionClass::DeadlineCancel,
            disposition: ClassDisposition::Unresolved,
        }];
        let unresolved_registry = &[ProfileDefinition {
            key: KEY,
            classes: unresolved_classes,
        }];

        assert_eq!(
            resolve_from_registry(FIXTURE_REGISTRY, KEY, AdmissionClass::DeadlinePublish),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_from_registry(unresolved_registry, KEY, AdmissionClass::DeadlineCancel),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn empty_resolved_set_is_blocked_not_a_successful_empty_admission() {
        let empty_classes = &[ClassAdmissionDefinition {
            class: AdmissionClass::DeadlineCancel,
            disposition: ClassDisposition::Resolved(&[]),
        }];
        let empty_registry = &[ProfileDefinition {
            key: KEY,
            classes: empty_classes,
        }];

        assert_eq!(
            resolve_from_registry(empty_registry, KEY, AdmissionClass::DeadlineCancel),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn duplicate_participant_binding_is_invalid() {
        let duplicate_bindings = &[BINDING, BINDING];
        assert_eq!(
            validate_bindings(KEY, duplicate_bindings),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn unknown_device_revision_cannot_authorize_a_binding() {
        let unknown = ParticipantBinding {
            device: DeviceIdentity::new(FAMILY, DeviceRevision::Unknown),
            ..BINDING
        };

        assert_eq!(
            validate_bindings(KEY, &[unknown]),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn hypothesis_or_unknown_evidence_cannot_authorize_a_binding() {
        for class in [EvidenceClass::Hypothesis, EvidenceClass::Unknown] {
            let binding = ParticipantBinding {
                evidence: EvidenceRef {
                    class,
                    ..FACT_EVIDENCE
                },
                ..BINDING
            };

            assert_eq!(
                validate_bindings(KEY, &[binding]),
                Err(AdmissionError::Blocked)
            );
        }
    }

    #[test]
    fn profile_or_contract_provenance_mismatch_is_invalid() {
        let wrong_profile = ParticipantBinding {
            evidence: EvidenceRef {
                profile: ProfileId("other-profile"),
                ..FACT_EVIDENCE
            },
            ..BINDING
        };
        let wrong_contract = ParticipantBinding {
            contract: ContractVersion(NonZeroU32::new(2).unwrap()),
            ..BINDING
        };

        assert_eq!(
            validate_bindings(KEY, &[wrong_profile]),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            validate_bindings(KEY, &[wrong_contract]),
            Err(AdmissionError::InvalidInput)
        );
    }


    #[test]
    fn unreviewed_or_rejected_evidence_cannot_authorize_a_binding() {
        for review in [
            EvidenceReviewDisposition::Pending,
            EvidenceReviewDisposition::Rejected,
        ] {
            let binding = ParticipantBinding {
                evidence: EvidenceRef {
                    review,
                    ..FACT_EVIDENCE
                },
                ..BINDING
            };

            assert_eq!(
                validate_bindings(KEY, &[binding]),
                Err(AdmissionError::Blocked)
            );
        }
    }

    #[test]
    fn observation_requires_an_exact_named_scenario_scope() {
        let observation_without_scenario = ParticipantBinding {
            evidence: EvidenceRef {
                class: EvidenceClass::Observation,
                ..FACT_EVIDENCE
            },
            ..BINDING
        };
        let observation_with_scenario = ParticipantBinding {
            evidence: EvidenceRef {
                class: EvidenceClass::Observation,
                observation_scenario: Some("fixture-scenario-001"),
                ..FACT_EVIDENCE
            },
            ..BINDING
        };

        assert_eq!(
            validate_bindings(KEY, &[observation_without_scenario]),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            validate_bindings(KEY, &[observation_with_scenario]),
            Ok(())
        );
    }


    #[test]
    fn evidence_device_identity_must_match_the_bound_hardware_revision() {
        let wrong_family = ParticipantBinding {
            evidence: EvidenceRef {
                device: DeviceIdentity::new(
                    DeviceFamilyId("other-device"),
                    DEVICE_REVISION,
                ),
                ..FACT_EVIDENCE
            },
            ..BINDING
        };
        let wrong_revision = ParticipantBinding {
            evidence: EvidenceRef {
                device: DeviceIdentity::new(
                    FAMILY,
                    DeviceRevision::exact(2).unwrap(),
                ),
                ..FACT_EVIDENCE
            },
            ..BINDING
        };

        assert_eq!(
            validate_bindings(KEY, &[wrong_family]),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            validate_bindings(KEY, &[wrong_revision]),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn evidence_contract_mismatch_is_invalid() {
        let wrong_contract = ParticipantBinding {
            evidence: EvidenceRef {
                contract: ContractVersion(NonZeroU32::new(2).unwrap()),
                ..FACT_EVIDENCE
            },
            ..BINDING
        };

        assert_eq!(
            validate_bindings(KEY, &[wrong_contract]),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn evidence_without_digest_or_source_locator_is_invalid() {
        let no_digest = ParticipantBinding {
            evidence: EvidenceRef {
                digest: [0; 32],
                ..FACT_EVIDENCE
            },
            ..BINDING
        };
        let no_locator = ParticipantBinding {
            evidence: EvidenceRef {
                source_locator: "",
                ..FACT_EVIDENCE
            },
            ..BINDING
        };

        assert_eq!(
            validate_bindings(KEY, &[no_digest]),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            validate_bindings(KEY, &[no_locator]),
            Err(AdmissionError::InvalidInput)
        );
    }
}
