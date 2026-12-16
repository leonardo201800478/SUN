//! Typed, fail-closed admission profile registry.
//!
//! The production registry intentionally contains no SMS entries. A profile
//! can be resolved only from coordinator-owned definitions; callers can select
//! a key but cannot provide or mutate trusted participant declarations.
//! Verified A(E) preflight is separate from operation-specific mutation.

use crate::{
    AdmissionClass, AdmissionError, AdmissionInput, AdmittedCancellation, AdmittedReplacement,
    ParticipantProgress, ProgressConversionError, TemporalIdentity, calculate_admission_frontier,
};
use sun_chronos_time::{ClockDomain, ClockDomainSnapshot, ClockError, ClockRatio, MachineTime};
use sun_device_contracts::{
    AuthorizationError as DeviceAuthorizationError,
    CompatibilityBoundary,
    DeviceIdentity as ContractDeviceIdentity,
    DeviceRevision as ContractDeviceRevision,
    EvidenceClass as ContractEvidenceClass,
    EvidenceReviewDisposition as ContractEvidenceReviewDisposition,
    IoCommitAuthorization,
    IoCommitAuthorizationSelector,
    IoDirection,
    IoOperationId,
    IoCommitRendezvous,
    PortMatch,
    ProfileIdentity as ContractProfileIdentity,
    resolve_io_commit_authorization as resolve_device_io_commit_authorization,
};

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
pub struct ProfileRevision(u32);

impl ProfileRevision {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Exact version of the temporal contract used by a profile definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContractVersion(u32);

impl ContractVersion {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Stable CHRONOS participant identity; not a device enum or display label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParticipantId(u64);

impl ParticipantId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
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
    Exact(u32),
}

impl DeviceRevision {
    pub const fn exact(value: u32) -> Self {
        Self::Exact(value)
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

/// Stable identity for a participant's source clock domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClockDomainId(&'static str);

impl ClockDomainId {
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

/// Identity of the profile's common virtual-time coordinate system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimelineId(&'static str);

impl TimelineId {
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

/// Stable identity of one reviewed clock conversion definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConversionId(&'static str);

impl ConversionId {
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

/// A profile-owned conversion declaration. Missing ratio, phase, or epoch
/// remains UNKNOWN and cannot produce verified progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ClockConversionDefinition {
    id: ConversionId,
    source_domain: ClockDomainId,
    target_timeline: TimelineId,
    ratio: Option<ClockRatio>,
    initial_phase: Option<u128>,
    registration_start: Option<MachineTime>,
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
    conversion_id: Option<ConversionId>,
    source_domain: Option<ClockDomainId>,
    target_timeline: Option<TimelineId>,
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
    clock_conversion: Option<ClockConversionDefinition>,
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

/// Opaque progress value verified against one profile-owned conversion record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedParticipantProgress {
    profile: AdmissionProfileKey,
    participant: ParticipantId,
    operation: OperationId,
    conversion: ConversionId,
    source_domain: ClockDomainId,
    target_timeline: TimelineId,
    local_cycles: u128,
    common_progress: MachineTime,
    residual_phase: u128,
    provenance_digest: [u8; 32],
}

impl VerifiedParticipantProgress {
    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn participant(self) -> ParticipantId {
        self.participant
    }

    pub const fn operation(self) -> OperationId {
        self.operation
    }

    pub const fn conversion(self) -> ConversionId {
        self.conversion
    }

    pub const fn source_domain(self) -> ClockDomainId {
        self.source_domain
    }

    pub const fn target_timeline(self) -> TimelineId {
        self.target_timeline
    }

    pub const fn local_cycles(self) -> u128 {
        self.local_cycles
    }

    pub const fn common_progress(self) -> MachineTime {
        self.common_progress
    }

    pub const fn residual_phase(self) -> u128 {
        self.residual_phase
    }

    pub const fn provenance_digest(self) -> [u8; 32] {
        self.provenance_digest
    }
}

/// Opaque result of a successful coordinator-owned registry lookup.
///
/// Its fields and construction remain private. Operation-specific proof-token
/// issuance and runtime mutation through this profile remain separate A07 work.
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

    pub fn participant_count(self) -> usize {
        self.bindings
            .iter()
            .enumerate()
            .filter(|(index, binding)| {
                !self.bindings[..*index]
                    .iter()
                    .any(|prior| prior.participant == binding.participant)
            })
            .count()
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

/// Resolve one exact device-I/O COMMIT capability from a verified profile.
///
/// The caller selects a participant, operation and port. Participant/operation
/// must match exactly one profile-owned binding; profile, device, evidence and
/// owner are derived from that binding. The private device-contracts registry
/// must contain the exact port/direction record. No authorization record is
/// duplicated in this coordinator registry.
pub fn resolve_io_commit_authorization(
    profile: VerifiedAdmissionProfile,
    participant: ParticipantId,
    operation: OperationId,
    port: PortMatch,
) -> Result<IoCommitAuthorization, AdmissionError> {
    if profile.class != AdmissionClass::DeviceIoCommit {
        return Err(AdmissionError::Blocked);
    }
    validate_io_commit_bindings(profile.key, profile.bindings)?;

    let mut matching = profile
        .bindings
        .iter()
        .filter(|binding| binding.participant == participant && binding.operation == operation);
    let binding = matching.next().copied().ok_or(AdmissionError::Blocked)?;
    if matching.next().is_some() {
        return Err(AdmissionError::InvalidInput);
    }

    let selector = io_commit_selector(profile.key, binding, port)?;
    let authorization = resolve_device_io_commit_authorization(selector).map_err(|error| {
        match error {
            DeviceAuthorizationError::InvalidSelector => AdmissionError::InvalidInput,
            DeviceAuthorizationError::Blocked | DeviceAuthorizationError::EvidenceNotAccepted => {
                AdmissionError::Blocked
            }
        }
    })?;
    validate_resolved_io_commit_authorization(
        profile.key,
        participant,
        binding,
        port,
        authorization,
    )?;
    Ok(authorization)
}

fn io_commit_selector(
    key: AdmissionProfileKey,
    binding: ParticipantBinding,
    port: PortMatch,
) -> Result<IoCommitAuthorizationSelector, AdmissionError> {
    let profile = ContractProfileIdentity::new(
        key.profile.as_str(),
        key.revision.get(),
        key.contract.get(),
    )
    .ok_or(AdmissionError::InvalidInput)?;
    let device_revision = match binding.device.revision {
        DeviceRevision::Unknown => ContractDeviceRevision::Unknown,
        DeviceRevision::Exact(revision) => ContractDeviceRevision::Exact(revision),
    };
    let device = ContractDeviceIdentity::new(binding.device.family.as_str(), device_revision)
        .ok_or(AdmissionError::InvalidInput)?;
    let operation =
        IoOperationId::new(binding.operation.as_str()).ok_or(AdmissionError::InvalidInput)?;
    Ok(IoCommitAuthorizationSelector::new(
        profile,
        device,
        operation,
        port,
        IoDirection::Write,
    ))
}

fn validate_resolved_io_commit_authorization(
    key: AdmissionProfileKey,
    participant: ParticipantId,
    binding: ParticipantBinding,
    port: PortMatch,
    authorization: IoCommitAuthorization,
) -> Result<(), AdmissionError> {
    let selector = io_commit_selector(key, binding, port)?;
    let expected_evidence_class = match binding.evidence.class {
        EvidenceClass::Fact => ContractEvidenceClass::Fact,
        EvidenceClass::Observation => ContractEvidenceClass::Observation,
        EvidenceClass::Hypothesis => ContractEvidenceClass::Hypothesis,
        EvidenceClass::Unknown => ContractEvidenceClass::Unknown,
    };
    if authorization.profile() != selector.profile()
        || authorization.device() != selector.device()
        || authorization.operation() != selector.operation()
        || authorization.port() != port
        || authorization.direction() != IoDirection::Write
        || authorization.owner_id() != participant.get()
        || authorization.evidence_class() != expected_evidence_class
        || authorization.evidence_review_disposition()
            != ContractEvidenceReviewDisposition::Accepted
        || authorization.evidence_digest() != binding.evidence.digest
        || authorization.evidence_source_locator() != binding.evidence.source_locator
        || authorization.evidence_source_revision() != binding.evidence.source_revision
        || authorization.observation_scenario() != binding.evidence.observation_scenario
        || authorization.compatibility_boundary()
            != CompatibilityBoundary::CompletedIoWriteOperation
        || authorization.rendezvous() != IoCommitRendezvous::CpuBridgeCompletion
        || !authorization.authorizes_port_write(port.value())
    {
        return Err(AdmissionError::InvalidInput);
    }
    Ok(())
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
        ClassDisposition::Resolved([]) => {
            return Err(AdmissionError::Blocked);
        }
        ClassDisposition::Resolved(bindings) => bindings,
    };

    match class {
        AdmissionClass::DeviceIoCommit => validate_io_commit_bindings(key, bindings)?,
        AdmissionClass::DeadlinePublish
        | AdmissionClass::DeadlineCancel
        | AdmissionClass::DeadlineReplace => validate_bindings(key, bindings)?,
    }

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
        validate_binding(key, binding)?;
    }
    Ok(())
}

/// Device-I/O profiles bind one participant to several exact operations.
/// A participant may repeat only when the operation differs and the device
/// identity remains identical. These bindings never carry clock conversion.
fn validate_io_commit_bindings(
    key: AdmissionProfileKey,
    bindings: &[ParticipantBinding],
) -> Result<(), AdmissionError> {
    if bindings.is_empty() {
        return Err(AdmissionError::Blocked);
    }
    for (index, binding) in bindings.iter().enumerate() {
        if bindings[..index].iter().any(|prior| {
            prior.participant == binding.participant
                && (prior.operation == binding.operation || prior.device != binding.device)
        }) || binding.clock_conversion.is_some()
        {
            return Err(AdmissionError::InvalidInput);
        }
        validate_binding(key, binding)?;
    }
    Ok(())
}

fn validate_binding(
    key: AdmissionProfileKey,
    binding: &ParticipantBinding,
) -> Result<(), AdmissionError> {
    if binding.profile != key.profile
        || binding.profile_revision != key.revision
        || binding.contract != key.contract
        || binding.device.family.0.is_empty()
        || binding.operation.0.is_empty()
        || binding.evidence.device != binding.device
        || binding.evidence.profile != key.profile
        || binding.evidence.profile_revision != key.revision
        || binding.evidence.contract != key.contract
        || binding.evidence.operation != binding.operation
        || binding.evidence.source_locator.is_empty()
        || binding.evidence.source_revision.is_empty()
        || binding.evidence.digest.iter().all(|byte| *byte == 0)
    {
        return Err(AdmissionError::InvalidInput);
    }

    match binding.clock_conversion {
        Some(conversion) => {
            if binding.evidence.conversion_id != Some(conversion.id)
                || binding.evidence.source_domain != Some(conversion.source_domain)
                || binding.evidence.target_timeline != Some(conversion.target_timeline)
            {
                return Err(AdmissionError::InvalidInput);
            }
        }
        None => {
            if binding.evidence.conversion_id.is_some()
                || binding.evidence.source_domain.is_some()
                || binding.evidence.target_timeline.is_some()
            {
                return Err(AdmissionError::InvalidInput);
            }
        }
    }

    // UNKNOWN is retained as data, but it cannot authorize a binding.
    match binding.device.revision {
        DeviceRevision::Unknown => return Err(AdmissionError::Blocked),
        DeviceRevision::Exact(revision) => {
            let _revision_number = revision;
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

    Ok(())
}

/// Verify one participant snapshot against the profile-owned conversion declaration.
///
/// This function is crate-private: only coordinator code may turn a raw clock
/// snapshot into trusted progress. The conversion ratio, initial phase, and
/// registration epoch must all be explicitly declared; UNKNOWN remains blocked.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "verified progress remains a staged BUS-A07 primitive until A(E) is routed through it"
    )
)]
pub(crate) fn verify_participant_progress(
    profile: VerifiedAdmissionProfile,
    participant: ParticipantId,
    source_domain: ClockDomainId,
    target_timeline: TimelineId,
    conversion_id: ConversionId,
    snapshot: ClockDomainSnapshot,
) -> Result<VerifiedParticipantProgress, AdmissionError> {
    let binding = profile
        .bindings
        .iter()
        .find(|binding| binding.participant == participant)
        .ok_or(AdmissionError::InvalidInput)?;

    let conversion = binding.clock_conversion.ok_or(AdmissionError::Blocked)?;

    if conversion.id != conversion_id
        || conversion.source_domain != source_domain
        || conversion.target_timeline != target_timeline
    {
        return Err(AdmissionError::InvalidInput);
    }

    let ratio = conversion.ratio.ok_or(AdmissionError::Blocked)?;
    let initial_phase = conversion.initial_phase.ok_or(AdmissionError::Blocked)?;
    let registration_start = conversion
        .registration_start
        .ok_or(AdmissionError::Blocked)?;

    if snapshot.ratio != ratio
        || snapshot.initial_phase != initial_phase
        || snapshot.registration_start != registration_start
    {
        return Err(AdmissionError::IndeterminateCausalOrder {
            owner: participant.get(),
            reason: ProgressConversionError::ProfileMismatch,
        });
    }

    ClockDomain::restore(snapshot).map_err(|error| {
        let reason = match error {
            ClockError::ArithmeticOverflow => ProgressConversionError::Overflow,
            ClockError::PhaseOutOfRange => ProgressConversionError::PhaseUnavailable,
            ClockError::InvalidClockHistory
            | ClockError::TimeWentBackwards
            | ClockError::StalePreview
            | ClockError::ZeroEdgeIndex
            | ClockError::ZeroClockNumerator
            | ClockError::ZeroClockDenominator => ProgressConversionError::InvalidClockHistory,
        };
        AdmissionError::IndeterminateCausalOrder {
            owner: participant.get(),
            reason,
        }
    })?;

    Ok(VerifiedParticipantProgress {
        profile: profile.key,
        participant,
        operation: binding.operation,
        conversion: conversion.id,
        source_domain,
        target_timeline,
        local_cycles: snapshot.total_cycles,
        common_progress: snapshot.time,
        residual_phase: snapshot.phase,
        provenance_digest: binding.evidence.digest,
    })
}

/// Coordinator-issued watermark tied to one exact profile and common timeline.
///
/// Construction is crate-private; raw MachineTime values cannot cross the
/// verified A(E) boundary as trusted watermarks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedWatermark {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    value: MachineTime,
    provenance_digest: [u8; 32],
}

impl VerifiedWatermark {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "watermark lifecycle is a subsequent BUS-A08 integration"
        )
    )]
    pub(crate) fn new(
        profile: VerifiedAdmissionProfile,
        timeline: TimelineId,
        value: MachineTime,
        provenance_digest: [u8; 32],
    ) -> Result<Self, AdmissionError> {
        validate_bindings(profile.key, profile.bindings)?;
        if provenance_digest.iter().all(|byte| *byte == 0) {
            return Err(AdmissionError::InvalidInput);
        }

        for binding in profile.bindings {
            let conversion = binding.clock_conversion.ok_or(AdmissionError::Blocked)?;
            if conversion.target_timeline != timeline {
                return Err(AdmissionError::IndeterminateCausalOrder {
                    owner: binding.participant.get(),
                    reason: ProgressConversionError::ProfileMismatch,
                });
            }
        }

        Ok(Self {
            profile: profile.key,
            timeline,
            value,
            provenance_digest,
        })
    }

    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(self) -> TimelineId {
        self.timeline
    }

    pub const fn value(self) -> MachineTime {
        self.value
    }

    pub const fn provenance_digest(self) -> [u8; 32] {
        self.provenance_digest
    }
}

/// A(E) result that retains the exact profile and timeline identity used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedAdmissionFrontier {
    profile: AdmissionProfileKey,
    class: AdmissionClass,
    owner: ParticipantId,
    timeline: TimelineId,
    value: MachineTime,
    participant_count: usize,
    watermark_contributed: bool,
}

impl VerifiedAdmissionFrontier {
    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn class(self) -> AdmissionClass {
        self.class
    }

    pub const fn owner(self) -> ParticipantId {
        self.owner
    }

    pub const fn timeline(self) -> TimelineId {
        self.timeline
    }

    pub const fn value(self) -> MachineTime {
        self.value
    }

    pub const fn participant_count(self) -> usize {
        self.participant_count
    }

    pub const fn watermark_contributed(self) -> bool {
        self.watermark_contributed
    }
}

fn validate_verified_deadline_mutation(
    frontier: VerifiedAdmissionFrontier,
    expected_class: AdmissionClass,
    identity: TemporalIdentity,
    at: MachineTime,
) -> Result<(), AdmissionError> {
    if frontier.class != expected_class || frontier.owner.get() != identity.owner {
        return Err(AdmissionError::InvalidInput);
    }
    if at <= frontier.value {
        return Err(AdmissionError::LateInput);
    }
    Ok(())
}

/// Issue a cancellation proof only from a complete, provenance-verified A(E).
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "production cancellation issuance remains staged until the SMS coordinator consumes verified A(E)"
    )
)]
pub(crate) fn admit_verified_deadline_cancellation(
    frontier: VerifiedAdmissionFrontier,
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
) -> Result<AdmittedCancellation, AdmissionError> {
    validate_verified_deadline_mutation(frontier, AdmissionClass::DeadlineCancel, identity, at)?;
    Ok(AdmittedCancellation::new(identity, at, microstep))
}

/// Issue a replacement proof distinct from cancellation authority.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "production replacement issuance remains staged until the SMS coordinator consumes verified A(E)"
    )
)]
pub(crate) fn admit_verified_deadline_replacement(
    frontier: VerifiedAdmissionFrontier,
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
) -> Result<AdmittedReplacement, AdmissionError> {
    validate_verified_deadline_mutation(frontier, AdmissionClass::DeadlineReplace, identity, at)?;
    Ok(AdmittedReplacement::new(identity, at, microstep))
}

/// Calculate A(E) only from the complete participant set in a verified profile
/// and coordinator-verified progress. The raw arithmetic helper remains
/// non-authorizing and is called only after provenance checks succeed.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "operation-specific proof-token integration follows verified A(E)"
    )
)]
pub(crate) fn calculate_verified_admission_frontier(
    profile: VerifiedAdmissionProfile,
    owner: ParticipantId,
    progress: &[VerifiedParticipantProgress],
    watermark: Option<VerifiedWatermark>,
) -> Result<VerifiedAdmissionFrontier, AdmissionError> {
    if profile.class == AdmissionClass::DeviceIoCommit {
        return Err(AdmissionError::Blocked);
    }
    validate_bindings(profile.key, profile.bindings)?;

    if !profile
        .bindings
        .iter()
        .any(|binding| binding.participant == owner)
    {
        return Err(AdmissionError::Blocked);
    }

    for (index, item) in progress.iter().enumerate() {
        if progress[..index]
            .iter()
            .any(|prior| prior.participant == item.participant)
            || !profile
                .bindings
                .iter()
                .any(|binding| binding.participant == item.participant)
        {
            return Err(AdmissionError::InvalidInput);
        }
    }

    if progress.len() != profile.bindings.len() {
        return Err(AdmissionError::Blocked);
    }

    let mut timeline = None;
    for binding in profile.bindings {
        let conversion = binding.clock_conversion.ok_or(AdmissionError::Blocked)?;
        if conversion.ratio.is_none()
            || conversion.initial_phase.is_none()
            || conversion.registration_start.is_none()
        {
            return Err(AdmissionError::Blocked);
        }

        if timeline.is_some_and(|expected| expected != conversion.target_timeline) {
            return Err(AdmissionError::IndeterminateCausalOrder {
                owner: binding.participant.get(),
                reason: ProgressConversionError::ProfileMismatch,
            });
        }
        timeline = Some(conversion.target_timeline);

        let item = progress
            .iter()
            .find(|item| item.participant == binding.participant)
            .ok_or(AdmissionError::Blocked)?;

        if item.profile != profile.key {
            return Err(AdmissionError::InvalidInput);
        }

        if item.operation != binding.operation
            || item.conversion != conversion.id
            || item.source_domain != conversion.source_domain
            || item.target_timeline != conversion.target_timeline
            || item.provenance_digest != binding.evidence.digest
        {
            return Err(AdmissionError::IndeterminateCausalOrder {
                owner: binding.participant.get(),
                reason: ProgressConversionError::ProfileMismatch,
            });
        }
    }

    let timeline = timeline.ok_or(AdmissionError::Blocked)?;
    if let Some(watermark) = watermark {
        if watermark.profile != profile.key
            || watermark.provenance_digest.iter().all(|byte| *byte == 0)
        {
            return Err(AdmissionError::InvalidInput);
        }
        if watermark.timeline != timeline {
            return Err(AdmissionError::IndeterminateCausalOrder {
                owner: owner.get(),
                reason: ProgressConversionError::ProfileMismatch,
            });
        }
    }

    let expected: Vec<u64> = profile
        .bindings
        .iter()
        .map(|binding| binding.participant.get())
        .collect();
    let observations: Vec<ParticipantProgress> = progress
        .iter()
        .map(|item| ParticipantProgress::converted(item.participant.get(), item.common_progress))
        .collect();

    let frontier = calculate_admission_frontier(AdmissionInput::new(
        profile.class,
        owner.get(),
        &expected,
        &observations,
        watermark.map(|item| item.value),
    ))?;

    Ok(VerifiedAdmissionFrontier {
        profile: profile.key,
        class: profile.class,
        owner,
        timeline,
        value: frontier.value(),
        participant_count: frontier.participant_count(),
        watermark_contributed: frontier.watermark_contributed(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sun_device_contracts::TestEvidence;

    const PROFILE: ProfileId = ProfileId("fixture-profile");
    const REVISION: ProfileRevision = ProfileRevision(1);
    const CONTRACT: ContractVersion = ContractVersion(1);
    const PARTICIPANT: ParticipantId = ParticipantId(1);
    const FAMILY: DeviceFamilyId = DeviceFamilyId("fixture-device");
    const DEVICE_REVISION: DeviceRevision = DeviceRevision::Exact(1);
    const OPERATION: OperationId = OperationId("fixture-deadline-cancel");
    const SOURCE_DOMAIN: ClockDomainId = ClockDomainId("fixture-z80-clock");
    const TIMELINE: TimelineId = TimelineId("fixture-master-timeline");
    const CONVERSION: ConversionId = ConversionId("fixture-conversion-v1");
    const FIXTURE_RATIO: ClockRatio = match ClockRatio::new(2, 3) {
        Ok(ratio) => ratio,
        Err(_) => panic!("fixture ratio must be valid"),
    };
    const KEY: AdmissionProfileKey = AdmissionProfileKey::new(PROFILE, REVISION, CONTRACT);
    const CLOCK_CONVERSION: ClockConversionDefinition = ClockConversionDefinition {
        id: CONVERSION,
        source_domain: SOURCE_DOMAIN,
        target_timeline: TIMELINE,
        ratio: Some(FIXTURE_RATIO),
        initial_phase: Some(0),
        registration_start: Some(MachineTime::ZERO),
    };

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
        conversion_id: Some(CONVERSION),
        source_domain: Some(SOURCE_DOMAIN),
        target_timeline: Some(TIMELINE),
    };

    const BINDING: ParticipantBinding = ParticipantBinding {
        participant: PARTICIPANT,
        device: DeviceIdentity::new(FAMILY, DEVICE_REVISION),
        operation: OPERATION,
        profile: PROFILE,
        profile_revision: REVISION,
        contract: CONTRACT,
        clock_conversion: Some(CLOCK_CONVERSION),
        evidence: FACT_EVIDENCE,
    };

    const PARTICIPANT_TWO: ParticipantId = ParticipantId(2);
    const SOURCE_DOMAIN_TWO: ClockDomainId = ClockDomainId("fixture-psg-clock");
    const CONVERSION_TWO: ConversionId = ConversionId("fixture-psg-conversion-v1");
    const CLOCK_CONVERSION_TWO: ClockConversionDefinition = ClockConversionDefinition {
        id: CONVERSION_TWO,
        source_domain: SOURCE_DOMAIN_TWO,
        target_timeline: TIMELINE,
        ratio: Some(FIXTURE_RATIO),
        initial_phase: Some(0),
        registration_start: Some(MachineTime::ZERO),
    };
    const FACT_EVIDENCE_TWO: EvidenceRef = EvidenceRef {
        digest: [2; 32],
        class: EvidenceClass::Fact,
        source_locator: "fixture://reviewed-psg-contract",
        source_revision: "fixture-revision-1",
        review: EvidenceReviewDisposition::Accepted,
        profile: PROFILE,
        profile_revision: REVISION,
        contract: CONTRACT,
        device: DeviceIdentity::new(FAMILY, DEVICE_REVISION),
        operation: OPERATION,
        observation_scenario: None,
        conversion_id: Some(CONVERSION_TWO),
        source_domain: Some(SOURCE_DOMAIN_TWO),
        target_timeline: Some(TIMELINE),
    };
    const BINDING_TWO: ParticipantBinding = ParticipantBinding {
        participant: PARTICIPANT_TWO,
        device: DeviceIdentity::new(FAMILY, DEVICE_REVISION),
        operation: OPERATION,
        profile: PROFILE,
        profile_revision: REVISION,
        contract: CONTRACT,
        clock_conversion: Some(CLOCK_CONVERSION_TWO),
        evidence: FACT_EVIDENCE_TWO,
    };
    const OTHER_TIMELINE: TimelineId = TimelineId("fixture-other-timeline");
    const CLOCK_CONVERSION_TWO_OTHER_TIMELINE: ClockConversionDefinition =
        ClockConversionDefinition {
            target_timeline: OTHER_TIMELINE,
            ..CLOCK_CONVERSION_TWO
        };
    const FACT_EVIDENCE_TWO_OTHER_TIMELINE: EvidenceRef = EvidenceRef {
        target_timeline: Some(OTHER_TIMELINE),
        ..FACT_EVIDENCE_TWO
    };
    const BINDING_TWO_OTHER_TIMELINE: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(CLOCK_CONVERSION_TWO_OTHER_TIMELINE),
        evidence: FACT_EVIDENCE_TWO_OTHER_TIMELINE,
        ..BINDING_TWO
    };
    const BINDINGS: &[ParticipantBinding] = &[BINDING];
    const BINDINGS_TWO: &[ParticipantBinding] = &[BINDING, BINDING_TWO];
    const BINDINGS_TWO_OTHER_TIMELINE: &[ParticipantBinding] =
        &[BINDING, BINDING_TWO_OTHER_TIMELINE];
    const CLASSES: &[ClassAdmissionDefinition] = &[ClassAdmissionDefinition {
        class: AdmissionClass::DeadlineCancel,
        disposition: ClassDisposition::Resolved(BINDINGS),
    }];
    const FIXTURE_REGISTRY: &[ProfileDefinition] = &[ProfileDefinition {
        key: KEY,
        classes: CLASSES,
    }];
 
    const IO_PROFILE: ProfileId = ProfileId("sms1-japan");
    const IO_REVISION: ProfileRevision = ProfileRevision(1);
    const IO_CONTRACT: ContractVersion = ContractVersion(1);
    const IO_KEY: AdmissionProfileKey = AdmissionProfileKey {
        profile: IO_PROFILE,
        revision: IO_REVISION,
        contract: IO_CONTRACT,
    };
    const IO_PARTICIPANT: ParticipantId = ParticipantId(7);
    const IO_DEVICE: DeviceIdentity =
        DeviceIdentity::new("sms1", DeviceRevision::Exact(1));
    const IO_LATCH_OPERATION: OperationId =
        OperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap();
    const IO_DATA_OPERATION: OperationId =
        OperationId::new("sms1.psg.n02.tone0-volume-data").unwrap();
    const IO_LATCH_EVIDENCE: EvidenceRef = EvidenceRef {
        digest: [0xA5; 32],
        class: EvidenceClass::Observation,
        source_locator: "test://sms1/n02/psg-volume-latch",
        source_revision: "n02-fixture-r1",
        review: EvidenceReviewDisposition::Accepted,
        profile: IO_PROFILE,
        profile_revision: IO_REVISION,
        contract: IO_CONTRACT,
        device: IO_DEVICE,
        operation: IO_LATCH_OPERATION,
        observation_scenario: Some("N02 PSG Tone-0 volume-latch/DATA 12T"),
        conversion_id: None,
        source_domain: None,
        target_timeline: None,
    };
    const IO_DATA_EVIDENCE: EvidenceRef = EvidenceRef {
        digest: [0x5A; 32],
        operation: IO_DATA_OPERATION,
        source_locator: "test://sms1/n02/psg-volume-data",
        ..IO_LATCH_EVIDENCE
    };
    const IO_LATCH_BINDING: ParticipantBinding = ParticipantBinding {
        participant: IO_PARTICIPANT,
        device: IO_DEVICE,
        operation: IO_LATCH_OPERATION,
        profile: IO_PROFILE,
        profile_revision: IO_REVISION,
        contract: IO_CONTRACT,
        clock_conversion: None,
        evidence: IO_LATCH_EVIDENCE,
    };
    const IO_DATA_BINDING: ParticipantBinding = ParticipantBinding {
        operation: IO_DATA_OPERATION,
        evidence: IO_DATA_EVIDENCE,
        ..IO_LATCH_BINDING
    };
    const IO_BINDINGS: &[ParticipantBinding] = &[IO_LATCH_BINDING, IO_DATA_BINDING];
    const IO_CLASSES: &[ClassAdmissionDefinition] = &[ClassAdmissionDefinition {
        class: AdmissionClass::DeviceIoCommit,
        disposition: ClassDisposition::Resolved(IO_BINDINGS),
    }];
    const IO_PROFILE_DEFINITION: ProfileDefinition = ProfileDefinition {
        key: IO_KEY,
        classes: IO_CLASSES,
    };
    const IO_FIXTURE_REGISTRY: &[ProfileDefinition] = &[IO_PROFILE_DEFINITION];

    const IO_DUP_BINDINGS: &[ParticipantBinding] = &[IO_LATCH_BINDING, IO_LATCH_BINDING];
    const IO_DUP_CLASSES: &[ClassAdmissionDefinition] = &[ClassAdmissionDefinition {
        class: AdmissionClass::DeviceIoCommit,
        disposition: ClassDisposition::Resolved(IO_DUP_BINDINGS),
    }];
    const IO_DUP_PROFILE: ProfileDefinition = ProfileDefinition {
        key: IO_KEY,
        classes: IO_DUP_CLASSES,
    };
    const IO_DUP_REGISTRY: &[ProfileDefinition] = &[IO_DUP_PROFILE];

    const IO_OTHER_DEVICE: DeviceIdentity =
        DeviceIdentity::new("sms1-vdp", DeviceRevision::Exact(1));
    const IO_DATA_EVIDENCE_OTHER_DEVICE: EvidenceRef = EvidenceRef {
        device: IO_OTHER_DEVICE,
        ..IO_DATA_EVIDENCE
    };
    const IO_DATA_BINDING_OTHER_DEVICE: ParticipantBinding = ParticipantBinding {
        device: IO_OTHER_DEVICE,
        evidence: IO_DATA_EVIDENCE_OTHER_DEVICE,
        ..IO_DATA_BINDING
    };
    const IO_CONFLICT_BINDINGS: &[ParticipantBinding] =
        &[IO_LATCH_BINDING, IO_DATA_BINDING_OTHER_DEVICE];
    const IO_CONFLICT_CLASSES: &[ClassAdmissionDefinition] = &[ClassAdmissionDefinition {
        class: AdmissionClass::DeviceIoCommit,
        disposition: ClassDisposition::Resolved(IO_CONFLICT_BINDINGS),
    }];
    const IO_CONFLICT_PROFILE: ProfileDefinition = ProfileDefinition {
        key: IO_KEY,
        classes: IO_CONFLICT_CLASSES,
    };
    const IO_CONFLICT_REGISTRY: &[ProfileDefinition] = &[IO_CONFLICT_PROFILE];

    const IO_CLOCK_BINDING: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(CLOCK_CONVERSION),
        ..IO_LATCH_BINDING
    };
    const IO_CLOCK_BINDINGS: &[ParticipantBinding] = &[IO_CLOCK_BINDING];
    const IO_CLOCK_CLASSES: &[ClassAdmissionDefinition] = &[ClassAdmissionDefinition {
        class: AdmissionClass::DeviceIoCommit,
        disposition: ClassDisposition::Resolved(IO_CLOCK_BINDINGS),
    }];
    const IO_CLOCK_PROFILE: ProfileDefinition = ProfileDefinition {
        key: IO_KEY,
        classes: IO_CLOCK_CLASSES,
    };
    const IO_CLOCK_REGISTRY: &[ProfileDefinition] = &[IO_CLOCK_PROFILE];

    fn verified_io_profile() -> VerifiedAdmissionProfile {
        resolve_from_registry(IO_FIXTURE_REGISTRY, IO_KEY, AdmissionClass::DeviceIoCommit).unwrap()
    }

    fn io_test_token(
        binding: ParticipantBinding,
        port: PortMatch,
        owner_id: u64,
    ) -> IoCommitAuthorization {
        let selector = io_commit_selector(IO_KEY, binding, port).unwrap();
        IoCommitAuthorization::test_fixture(
            selector,
            TestEvidence {
                digest: binding.evidence.digest,
                class: ContractEvidenceClass::Observation,
                source_locator: binding.evidence.source_locator,
                source_revision: binding.evidence.source_revision,
                observation_scenario: binding.evidence.observation_scenario,
                owner_id,
            },
        )
        .unwrap()
    }

    fn verified_profile_with(bindings: &'static [ParticipantBinding]) -> VerifiedAdmissionProfile {
        verified_profile_with_class(AdmissionClass::DeadlineCancel, bindings)
    }

    fn verified_profile_with_class(
        class: AdmissionClass,
        bindings: &'static [ParticipantBinding],
    ) -> VerifiedAdmissionProfile {
        VerifiedAdmissionProfile {
            key: KEY,
            class,
            bindings,
        }
    }

    fn clock_snapshot(ratio: ClockRatio, end: u128) -> ClockDomainSnapshot {
        let mut clock = ClockDomain::new(ratio, MachineTime::ZERO);
        clock.advance_to(MachineTime::from_ticks(end)).unwrap();
        clock.snapshot()
    }

    fn two_verified_progress(
        first_end: u128,
        second_end: u128,
    ) -> [VerifiedParticipantProgress; 2] {
        let profile = verified_profile_with(BINDINGS_TWO);
        [
            verify_participant_progress(
                profile,
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                clock_snapshot(FIXTURE_RATIO, first_end),
            )
            .unwrap(),
            verify_participant_progress(
                profile,
                PARTICIPANT_TWO,
                SOURCE_DOMAIN_TWO,
                TIMELINE,
                CONVERSION_TWO,
                clock_snapshot(FIXTURE_RATIO, second_end),
            )
            .unwrap(),
        ]
    }

    const NO_RATIO_CONVERSION: ClockConversionDefinition = ClockConversionDefinition {
        ratio: None,
        ..CLOCK_CONVERSION
    };
    const NO_PHASE_CONVERSION: ClockConversionDefinition = ClockConversionDefinition {
        initial_phase: None,
        ..CLOCK_CONVERSION
    };
    const NO_EPOCH_CONVERSION: ClockConversionDefinition = ClockConversionDefinition {
        registration_start: None,
        ..CLOCK_CONVERSION
    };
    const DIFFERENT_RATIO: ClockRatio = match ClockRatio::new(3, 2) {
        Ok(ratio) => ratio,
        Err(_) => panic!("fixture ratio must be valid"),
    };
    const DIFFERENT_RATIO_CONVERSION: ClockConversionDefinition = ClockConversionDefinition {
        ratio: Some(DIFFERENT_RATIO),
        ..CLOCK_CONVERSION
    };
    const OVERFLOW_RATIO: ClockRatio = match ClockRatio::new(u64::MAX, 1) {
        Ok(ratio) => ratio,
        Err(_) => panic!("fixture ratio must be valid"),
    };
    const OVERFLOW_CONVERSION: ClockConversionDefinition = ClockConversionDefinition {
        ratio: Some(OVERFLOW_RATIO),
        ..CLOCK_CONVERSION
    };

    const NO_RATIO_BINDING: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(NO_RATIO_CONVERSION),
        ..BINDING
    };
    const NO_PHASE_BINDING: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(NO_PHASE_CONVERSION),
        ..BINDING
    };
    const NO_EPOCH_BINDING: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(NO_EPOCH_CONVERSION),
        ..BINDING
    };
    const DIFFERENT_RATIO_BINDING: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(DIFFERENT_RATIO_CONVERSION),
        ..BINDING
    };
    const OVERFLOW_BINDING: ParticipantBinding = ParticipantBinding {
        clock_conversion: Some(OVERFLOW_CONVERSION),
        ..BINDING
    };
    const NO_RATIO_BINDINGS: &[ParticipantBinding] = &[NO_RATIO_BINDING];
    const NO_PHASE_BINDINGS: &[ParticipantBinding] = &[NO_PHASE_BINDING];
    const NO_EPOCH_BINDINGS: &[ParticipantBinding] = &[NO_EPOCH_BINDING];
    const DIFFERENT_RATIO_BINDINGS: &[ParticipantBinding] = &[DIFFERENT_RATIO_BINDING];
    const OVERFLOW_BINDINGS: &[ParticipantBinding] = &[OVERFLOW_BINDING];

    #[test]
    fn verified_frontier_uses_complete_profile_set_and_profile_timeline_watermark() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let watermark =
            VerifiedWatermark::new(profile, TIMELINE, MachineTime::from_ticks(8), [8; 32]).unwrap();

        let frontier =
            calculate_verified_admission_frontier(profile, PARTICIPANT, &progress, Some(watermark))
                .unwrap();

        assert_eq!(frontier.profile(), KEY);
        assert_eq!(frontier.class(), AdmissionClass::DeadlineCancel);
        assert_eq!(frontier.owner(), PARTICIPANT);
        assert_eq!(frontier.timeline(), TIMELINE);
        assert_eq!(frontier.value(), MachineTime::from_ticks(8));
        assert_eq!(frontier.participant_count(), 2);
        assert!(frontier.watermark_contributed());
    }

    #[test]
    fn verified_frontier_uses_maximum_progress_when_watermark_is_behind() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let watermark =
            VerifiedWatermark::new(profile, TIMELINE, MachineTime::from_ticks(4), [4; 32]).unwrap();

        let frontier =
            calculate_verified_admission_frontier(profile, PARTICIPANT, &progress, Some(watermark))
                .unwrap();

        assert_eq!(frontier.value(), MachineTime::from_ticks(6));
        assert!(!frontier.watermark_contributed());
    }

    #[test]
    fn verified_frontier_is_invariant_under_participant_permutation() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let [first, second] = two_verified_progress(3, 6);
        let left = [first, second];
        let right = [second, first];

        let a = calculate_verified_admission_frontier(profile, PARTICIPANT, &left, None).unwrap();
        let b = calculate_verified_admission_frontier(profile, PARTICIPANT, &right, None).unwrap();

        assert_eq!(a, b);
    }

    #[test]
    fn verified_frontier_blocks_missing_progress_and_rejects_duplicates_or_extras() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let [first, second] = two_verified_progress(3, 6);

        assert_eq!(
            calculate_verified_admission_frontier(profile, PARTICIPANT, &[first], None),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            calculate_verified_admission_frontier(profile, PARTICIPANT, &[first, first], None),
            Err(AdmissionError::InvalidInput)
        );

        let undeclared = VerifiedParticipantProgress {
            participant: ParticipantId(99),
            ..second
        };
        assert_eq!(
            calculate_verified_admission_frontier(profile, PARTICIPANT, &[first, undeclared], None),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn verified_frontier_rejects_stale_profile_conversion_and_evidence_provenance() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let [first, second] = two_verified_progress(3, 6);

        let stale_profile = VerifiedParticipantProgress {
            profile: AdmissionProfileKey::new(PROFILE, ProfileRevision(2), CONTRACT),
            ..second
        };
        assert_eq!(
            calculate_verified_admission_frontier(
                profile,
                PARTICIPANT,
                &[first, stale_profile],
                None
            ),
            Err(AdmissionError::InvalidInput)
        );

        let stale_conversion = VerifiedParticipantProgress {
            conversion: ConversionId("stale-conversion"),
            ..second
        };
        assert_eq!(
            calculate_verified_admission_frontier(
                profile,
                PARTICIPANT,
                &[first, stale_conversion],
                None
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT_TWO.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );

        let stale_evidence = VerifiedParticipantProgress {
            provenance_digest: [9; 32],
            ..second
        };
        assert_eq!(
            calculate_verified_admission_frontier(
                profile,
                PARTICIPANT,
                &[first, stale_evidence],
                None
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT_TWO.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );
    }

    #[test]
    fn verified_frontier_rejects_mixed_timeline_progress_and_watermark() {
        let mixed_profile = verified_profile_with(BINDINGS_TWO_OTHER_TIMELINE);
        let [first, second] = two_verified_progress(3, 6);
        assert_eq!(
            calculate_verified_admission_frontier(
                mixed_profile,
                PARTICIPANT,
                &[first, second],
                None
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT_TWO.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );

        let profile = verified_profile_with(BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let wrong_timeline_watermark = VerifiedWatermark {
            profile: KEY,
            timeline: OTHER_TIMELINE,
            value: MachineTime::from_ticks(8),
            provenance_digest: [8; 32],
        };
        assert_eq!(
            calculate_verified_admission_frontier(
                profile,
                PARTICIPANT,
                &progress,
                Some(wrong_timeline_watermark)
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );
    }

    #[test]
    fn verified_watermark_from_another_profile_is_rejected() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let wrong_profile_watermark = VerifiedWatermark {
            profile: AdmissionProfileKey::new(PROFILE, ProfileRevision(2), CONTRACT),
            timeline: TIMELINE,
            value: MachineTime::from_ticks(8),
            provenance_digest: [8; 32],
        };

        assert_eq!(
            calculate_verified_admission_frontier(
                profile,
                PARTICIPANT,
                &progress,
                Some(wrong_profile_watermark)
            ),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn verified_frontier_blocks_an_undeclared_direct_owner() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);

        assert_eq!(
            calculate_verified_admission_frontier(profile, ParticipantId(99), &progress, None),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn verified_frontier_blocks_when_profile_conversion_is_unresolved() {
        let profile = verified_profile_with(NO_RATIO_BINDINGS);
        let progress = verify_participant_progress(
            verified_profile_with(BINDINGS),
            PARTICIPANT,
            SOURCE_DOMAIN,
            TIMELINE,
            CONVERSION,
            clock_snapshot(FIXTURE_RATIO, 3),
        )
        .unwrap();

        assert_eq!(
            calculate_verified_admission_frontier(profile, PARTICIPANT, &[progress], None),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn verified_frontier_rejects_progress_on_a_different_timeline() {
        let profile = verified_profile_with(BINDINGS_TWO);
        let [first, second] = two_verified_progress(3, 6);
        let wrong_timeline = VerifiedParticipantProgress {
            target_timeline: OTHER_TIMELINE,
            ..second
        };

        assert_eq!(
            calculate_verified_admission_frontier(
                profile,
                PARTICIPANT,
                &[first, wrong_timeline],
                None
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT_TWO.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );
    }

    #[test]
    fn verified_watermark_rejects_missing_provenance_digest() {
        let profile = verified_profile_with(BINDINGS_TWO);
        assert_eq!(
            VerifiedWatermark::new(profile, TIMELINE, MachineTime::from_ticks(8), [0; 32]),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn verified_progress_preserves_profile_participant_and_conversion_provenance() {
        let snapshot = clock_snapshot(FIXTURE_RATIO, 3);
        let progress = verify_participant_progress(
            verified_profile_with(BINDINGS),
            PARTICIPANT,
            SOURCE_DOMAIN,
            TIMELINE,
            CONVERSION,
            snapshot,
        )
        .unwrap();

        assert_eq!(progress.profile(), KEY);
        assert_eq!(progress.participant(), PARTICIPANT);
        assert_eq!(progress.operation(), OPERATION);
        assert_eq!(progress.conversion(), CONVERSION);
        assert_eq!(progress.source_domain(), SOURCE_DOMAIN);
        assert_eq!(progress.target_timeline(), TIMELINE);
        assert_eq!(progress.local_cycles(), 2);
        assert_eq!(progress.common_progress(), MachineTime::from_ticks(3));
        assert_eq!(progress.residual_phase(), 0);
        assert_eq!(progress.provenance_digest(), FACT_EVIDENCE.digest);
    }

    #[test]
    fn progress_from_an_undeclared_participant_is_rejected() {
        assert_eq!(
            verify_participant_progress(
                verified_profile_with(BINDINGS),
                ParticipantId(99),
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                clock_snapshot(FIXTURE_RATIO, 3),
            ),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn progress_rejects_wrong_source_timeline_or_conversion_identity() {
        let profile = verified_profile_with(BINDINGS);
        let snapshot = clock_snapshot(FIXTURE_RATIO, 3);

        assert_eq!(
            verify_participant_progress(
                profile,
                PARTICIPANT,
                ClockDomainId("other-source"),
                TIMELINE,
                CONVERSION,
                snapshot,
            ),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            verify_participant_progress(
                profile,
                PARTICIPANT,
                SOURCE_DOMAIN,
                TimelineId("other-timeline"),
                CONVERSION,
                snapshot,
            ),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            verify_participant_progress(
                profile,
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                ConversionId("other-conversion"),
                snapshot,
            ),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn missing_ratio_phase_or_registration_epoch_blocks_progress() {
        for bindings in [NO_RATIO_BINDINGS, NO_PHASE_BINDINGS, NO_EPOCH_BINDINGS] {
            assert_eq!(
                verify_participant_progress(
                    verified_profile_with(bindings),
                    PARTICIPANT,
                    SOURCE_DOMAIN,
                    TIMELINE,
                    CONVERSION,
                    clock_snapshot(FIXTURE_RATIO, 3),
                ),
                Err(AdmissionError::Blocked)
            );
        }
    }

    #[test]
    fn snapshot_ratio_mismatch_is_indeterminate_not_reinterpreted() {
        assert_eq!(
            verify_participant_progress(
                verified_profile_with(DIFFERENT_RATIO_BINDINGS),
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                clock_snapshot(FIXTURE_RATIO, 3),
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );
    }

    #[test]
    fn stale_initial_phase_and_registration_epoch_are_indeterminate() {
        let phase_snapshot = ClockDomain::with_phase(FIXTURE_RATIO, MachineTime::ZERO, 1)
            .unwrap()
            .snapshot();
        assert_eq!(
            verify_participant_progress(
                verified_profile_with(BINDINGS),
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                phase_snapshot,
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );

        let epoch_snapshot = clock_snapshot(FIXTURE_RATIO, 3);
        let wrong_epoch = ClockDomain::new(FIXTURE_RATIO, MachineTime::from_ticks(1)).snapshot();
        assert_ne!(
            epoch_snapshot.registration_start,
            wrong_epoch.registration_start
        );
        assert_eq!(
            verify_participant_progress(
                verified_profile_with(BINDINGS),
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                wrong_epoch,
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT.get(),
                reason: ProgressConversionError::ProfileMismatch,
            })
        );
    }

    #[test]
    fn inconsistent_clock_history_is_indeterminate() {
        let mut snapshot = clock_snapshot(FIXTURE_RATIO, 3);
        snapshot.total_cycles = 99;

        assert_eq!(
            verify_participant_progress(
                verified_profile_with(BINDINGS),
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                snapshot,
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT.get(),
                reason: ProgressConversionError::InvalidClockHistory,
            })
        );
    }

    #[test]
    fn conversion_overflow_is_indeterminate_and_never_returns_partial_progress() {
        let mut snapshot = ClockDomain::new(OVERFLOW_RATIO, MachineTime::ZERO).snapshot();
        snapshot.time = MachineTime::from_ticks(u128::MAX);

        assert_eq!(
            verify_participant_progress(
                verified_profile_with(OVERFLOW_BINDINGS),
                PARTICIPANT,
                SOURCE_DOMAIN,
                TIMELINE,
                CONVERSION,
                snapshot,
            ),
            Err(AdmissionError::IndeterminateCausalOrder {
                owner: PARTICIPANT.get(),
                reason: ProgressConversionError::Overflow,
            })
        );
    }

    #[test]
    fn verified_progress_is_invariant_under_permitted_clock_chunking() {
        let mut whole = ClockDomain::new(FIXTURE_RATIO, MachineTime::ZERO);
        whole.advance_to(MachineTime::from_ticks(12)).unwrap();

        let mut chunks = ClockDomain::new(FIXTURE_RATIO, MachineTime::ZERO);
        chunks.advance_to(MachineTime::from_ticks(4)).unwrap();
        chunks.advance_to(MachineTime::from_ticks(7)).unwrap();
        chunks.advance_to(MachineTime::from_ticks(12)).unwrap();

        assert_eq!(whole.snapshot(), chunks.snapshot());

        let whole_progress = verify_participant_progress(
            verified_profile_with(BINDINGS),
            PARTICIPANT,
            SOURCE_DOMAIN,
            TIMELINE,
            CONVERSION,
            whole.snapshot(),
        )
        .unwrap();
        let chunked_progress = verify_participant_progress(
            verified_profile_with(BINDINGS),
            PARTICIPANT,
            SOURCE_DOMAIN,
            TIMELINE,
            CONVERSION,
            chunks.snapshot(),
        )
        .unwrap();

        assert_eq!(whole_progress, chunked_progress);
    }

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
        let other_revision = AdmissionProfileKey::new(PROFILE, ProfileRevision(2), CONTRACT);
        let other_contract = AdmissionProfileKey::new(PROFILE, REVISION, ContractVersion(2));

        assert_eq!(
            resolve_from_registry(
                FIXTURE_REGISTRY,
                other_revision,
                AdmissionClass::DeadlineCancel
            ),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_from_registry(
                FIXTURE_REGISTRY,
                other_contract,
                AdmissionClass::DeadlineCancel
            ),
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
        let unknown_device = DeviceIdentity::new(FAMILY, DeviceRevision::Unknown);
        let unknown = ParticipantBinding {
            device: unknown_device,
            evidence: EvidenceRef {
                device: unknown_device,
                ..FACT_EVIDENCE
            },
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
            contract: ContractVersion(2),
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
        assert_eq!(validate_bindings(KEY, &[observation_with_scenario]), Ok(()));
    }

    #[test]
    fn evidence_device_identity_must_match_the_bound_hardware_revision() {
        let wrong_family = ParticipantBinding {
            evidence: EvidenceRef {
                device: DeviceIdentity::new(DeviceFamilyId("other-device"), DEVICE_REVISION),
                ..FACT_EVIDENCE
            },
            ..BINDING
        };
        let wrong_revision = ParticipantBinding {
            evidence: EvidenceRef {
                device: DeviceIdentity::new(FAMILY, DeviceRevision::exact(2)),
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
                contract: ContractVersion(2),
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
    fn verified_frontier_issues_only_matching_cancellation_authority_after_a_e() {
        let profile = verified_profile_with_class(AdmissionClass::DeadlineCancel, BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let frontier =
            calculate_verified_admission_frontier(profile, PARTICIPANT, &progress, None).unwrap();
        let identity = TemporalIdentity {
            owner: PARTICIPANT.get(),
            id: 10,
            generation: 1,
        };

        let token = admit_verified_deadline_cancellation(
            frontier,
            identity,
            MachineTime::from_ticks(7),
            None,
        )
        .unwrap();
        assert_eq!(
            token,
            AdmittedCancellation::new(identity, MachineTime::from_ticks(7), None)
        );
        assert_eq!(
            admit_verified_deadline_cancellation(
                frontier,
                identity,
                MachineTime::from_ticks(6),
                None
            ),
            Err(AdmissionError::LateInput)
        );
        assert_eq!(
            admit_verified_deadline_cancellation(
                frontier,
                TemporalIdentity {
                    owner: 99,
                    ..identity
                },
                MachineTime::from_ticks(7),
                None
            ),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn verified_frontier_issues_distinct_replacement_authority_only_for_replace_class() {
        let profile = verified_profile_with_class(AdmissionClass::DeadlineReplace, BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let frontier =
            calculate_verified_admission_frontier(profile, PARTICIPANT, &progress, None).unwrap();
        let identity = TemporalIdentity {
            owner: PARTICIPANT.get(),
            id: 11,
            generation: 1,
        };

        let token = admit_verified_deadline_replacement(
            frontier,
            identity,
            MachineTime::from_ticks(7),
            None,
        )
        .unwrap();
        assert_eq!(
            token,
            AdmittedReplacement::new(identity, MachineTime::from_ticks(7), None)
        );
        assert_eq!(
            admit_verified_deadline_replacement(
                frontier,
                identity,
                MachineTime::from_ticks(6),
                None
            ),
            Err(AdmissionError::LateInput)
        );
        assert_eq!(
            admit_verified_deadline_cancellation(
                frontier,
                identity,
                MachineTime::from_ticks(7),
                None
            ),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn verified_token_issuance_rejects_wrong_operation_class() {
        let profile = verified_profile_with_class(AdmissionClass::DeadlineCancel, BINDINGS_TWO);
        let progress = two_verified_progress(3, 6);
        let frontier =
            calculate_verified_admission_frontier(profile, PARTICIPANT, &progress, None).unwrap();
        let identity = TemporalIdentity {
            owner: PARTICIPANT.get(),
            id: 12,
            generation: 1,
        };

        assert_eq!(
            admit_verified_deadline_replacement(
                frontier,
                identity,
                MachineTime::from_ticks(7),
                None
            ),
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
    #[test]
    fn device_io_commit_profile_allows_multiple_operations_for_one_owner_without_clock_mapping() {
        let profile = verified_io_profile();

        assert_eq!(profile.class(), AdmissionClass::DeviceIoCommit);
        assert_eq!(profile.participant_count(), 1);
        assert_eq!(profile.bindings.len(), 2);
        assert!(profile.bindings.iter().all(|binding| binding.clock_conversion.is_none()));
    }

    #[test]
    fn device_io_commit_profile_is_not_an_a_e_frontier() {
        let profile = verified_io_profile();

        assert_eq!(
            calculate_verified_admission_frontier(profile, IO_PARTICIPANT, &[], None),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn device_io_commit_resolution_fails_closed_without_profile_and_device_registry_entries() {
        let profile = verified_io_profile();
        let port = PortMatch::new(0x9F7E, 0xFFFF).unwrap();

        assert_eq!(
            resolve_io_commit_authorization(
                profile,
                IO_PARTICIPANT,
                IO_LATCH_OPERATION,
                port
            ),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_io_commit_authorization(
                profile,
                IO_PARTICIPANT,
                IO_DATA_OPERATION,
                port
            ),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_io_commit_authorization(
                profile,
                IO_PARTICIPANT,
                OperationId::new("sms1.psg.unlisted-operation").unwrap(),
                port
            ),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_io_commit_authorization(
                profile,
                ParticipantId::new(8).unwrap(),
                IO_LATCH_OPERATION,
                port
            ),
            Err(AdmissionError::Blocked)
        );
        let deadline_profile =
            verified_profile_with_class(AdmissionClass::DeadlineCancel, BINDINGS);
        assert_eq!(
            resolve_io_commit_authorization(
                deadline_profile,
                PARTICIPANT,
                OperationId::new("publish").unwrap(),
                port
            ),
            Err(AdmissionError::Blocked)
        );
        assert_eq!(
            resolve_admission_profile(IO_KEY, AdmissionClass::DeviceIoCommit),
            Err(AdmissionError::Blocked)
        );
    }

    #[test]
    fn device_io_commit_profile_rejects_duplicate_operations_conflicting_devices_and_clock_mapping() {
        assert_eq!(
            resolve_from_registry(IO_DUP_REGISTRY, IO_KEY, AdmissionClass::DeviceIoCommit),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            resolve_from_registry(IO_CONFLICT_REGISTRY, IO_KEY, AdmissionClass::DeviceIoCommit),
            Err(AdmissionError::InvalidInput)
        );
        assert_eq!(
            resolve_from_registry(IO_CLOCK_REGISTRY, IO_KEY, AdmissionClass::DeviceIoCommit),
            Err(AdmissionError::InvalidInput)
        );
    }

    #[test]
    fn device_io_authorization_validation_binds_profile_device_operation_port_evidence_and_owner() {
        let port = PortMatch::new(0x9F7E, 0xFFFF).unwrap();
        let exact = io_test_token(IO_LATCH_BINDING, port, IO_PARTICIPANT.get());
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                exact
            ),
            Ok(())
        );

        let wrong_owner = io_test_token(IO_LATCH_BINDING, port, IO_PARTICIPANT.get() + 1);
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_owner
            ),
            Err(AdmissionError::InvalidInput)
        );

        let other_port = PortMatch::new(0x9F7F, 0xFFFF).unwrap();
        let wrong_port = io_test_token(IO_LATCH_BINDING, other_port, IO_PARTICIPANT.get());
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_port
            ),
            Err(AdmissionError::InvalidInput)
        );

        let wrong_operation = io_test_token(IO_DATA_BINDING, port, IO_PARTICIPANT.get());
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_operation
            ),
            Err(AdmissionError::InvalidInput)
        );

        let selector = io_commit_selector(IO_KEY, IO_LATCH_BINDING, port).unwrap();
        let wrong_digest = IoCommitAuthorization::test_fixture(
            selector,
            TestEvidence {
                digest: [0x11; 32],
                class: ContractEvidenceClass::Observation,
                source_locator: IO_LATCH_EVIDENCE.source_locator,
                source_revision: IO_LATCH_EVIDENCE.source_revision,
                observation_scenario: IO_LATCH_EVIDENCE.observation_scenario,
                owner_id: IO_PARTICIPANT.get(),
            },
        )
        .unwrap();
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_digest
            ),
            Err(AdmissionError::InvalidInput)
        );

        let wrong_device_selector = IoCommitAuthorizationSelector::new(
            ContractProfileIdentity::new(IO_PROFILE.as_str(), 1, 1).unwrap(),
            ContractDeviceIdentity::new("sms1-vdp", ContractDeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new(IO_LATCH_OPERATION.as_str()).unwrap(),
            port,
            IoDirection::Write,
        );
        let wrong_device = IoCommitAuthorization::test_fixture(
            wrong_device_selector,
            TestEvidence {
                digest: IO_LATCH_EVIDENCE.digest,
                class: ContractEvidenceClass::Observation,
                source_locator: IO_LATCH_EVIDENCE.source_locator,
                source_revision: IO_LATCH_EVIDENCE.source_revision,
                observation_scenario: IO_LATCH_EVIDENCE.observation_scenario,
                owner_id: IO_PARTICIPANT.get(),
            },
        )
        .unwrap();
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_device
            ),
            Err(AdmissionError::InvalidInput)
        );

        let wrong_operation_selector = IoCommitAuthorizationSelector::new(
            ContractProfileIdentity::new(IO_PROFILE.as_str(), 1, 1).unwrap(),
            ContractDeviceIdentity::new("sms1", ContractDeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new(IO_DATA_OPERATION.as_str()).unwrap(),
            port,
            IoDirection::Write,
        );
        let wrong_operation_claim = IoCommitAuthorization::test_fixture(
            wrong_operation_selector,
            TestEvidence {
                digest: IO_LATCH_EVIDENCE.digest,
                class: ContractEvidenceClass::Observation,
                source_locator: IO_LATCH_EVIDENCE.source_locator,
                source_revision: IO_LATCH_EVIDENCE.source_revision,
                observation_scenario: IO_LATCH_EVIDENCE.observation_scenario,
                owner_id: IO_PARTICIPANT.get(),
            },
        )
        .unwrap();
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_operation_claim
            ),
            Err(AdmissionError::InvalidInput)
        );

        let wrong_profile_selector = IoCommitAuthorizationSelector::new(
            ContractProfileIdentity::new("sms1-export", 1, 1).unwrap(),
            ContractDeviceIdentity::new("sms1", ContractDeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new(IO_LATCH_OPERATION.as_str()).unwrap(),
            port,
            IoDirection::Write,
        );
        let wrong_profile = IoCommitAuthorization::test_fixture(
            wrong_profile_selector,
            TestEvidence {
                digest: IO_LATCH_EVIDENCE.digest,
                class: ContractEvidenceClass::Observation,
                source_locator: IO_LATCH_EVIDENCE.source_locator,
                source_revision: IO_LATCH_EVIDENCE.source_revision,
                observation_scenario: IO_LATCH_EVIDENCE.observation_scenario,
                owner_id: IO_PARTICIPANT.get(),
            },
        )
        .unwrap();
        assert_eq!(
            validate_resolved_io_commit_authorization(
                IO_KEY,
                IO_PARTICIPANT,
                IO_LATCH_BINDING,
                port,
                wrong_profile
            ),
            Err(AdmissionError::InvalidInput)
        );
    }

}
