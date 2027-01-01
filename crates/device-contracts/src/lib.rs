#![forbid(unsafe_code)]

//! Neutral, immutable contracts shared by device owners and the bus ledger.
//!
//! This crate deliberately depends on neither CHRONOS nor bus-core. Production
//! authorizations can only be resolved from this crate's private reviewed
//! registry. That registry is intentionally empty until an exact operation,
//! profile, device revision, port scope, and evidence record are approved.
//!
//! The public selector is untrusted input. It is not an authorization.
//! IoCommitAuthorization and IoReadAuthorization have private fields and no public production constructors.

use core::fmt;

/// Exact profile identity. Revision and contract version have no wildcard form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileIdentity {
    id: &'static str,
    revision: u32,
    contract_version: u32,
}

impl ProfileIdentity {
    pub const fn new(id: &'static str, revision: u32, contract_version: u32) -> Option<Self> {
        if id.is_empty() || revision == 0 || contract_version == 0 {
            None
        } else {
            Some(Self {
                id,
                revision,
                contract_version,
            })
        }
    }

    pub const fn id(self) -> &'static str {
        self.id
    }

    pub const fn revision(self) -> u32 {
        self.revision
    }

    pub const fn contract_version(self) -> u32 {
        self.contract_version
    }
}

/// Exact software model identity, distinct from physical hardware revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SoftwareDeviceModelIdentity {
    id: &'static str,
    revision: u32,
    contract_revision: u32,
}

impl SoftwareDeviceModelIdentity {
    pub const fn new(id: &'static str, revision: u32, contract_revision: u32) -> Option<Self> {
        if id.is_empty() || revision == 0 || contract_revision == 0 {
            None
        } else {
            Some(Self {
                id,
                revision,
                contract_revision,
            })
        }
    }

    pub const fn id(self) -> &'static str {
        self.id
    }
    pub const fn revision(self) -> u32 {
        self.revision
    }
    pub const fn contract_revision(self) -> u32 {
        self.contract_revision
    }
}

/// Explicit hardware revision. UNKNOWN never matches an exact revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceRevision {
    Unknown,
    Exact(u32),
}

/// Hardware family and revision identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceIdentity {
    family: &'static str,
    revision: DeviceRevision,
}

impl DeviceIdentity {
    pub const fn new(family: &'static str, revision: DeviceRevision) -> Option<Self> {
        if family.is_empty() {
            None
        } else {
            Some(Self { family, revision })
        }
    }

    pub const fn family(self) -> &'static str {
        self.family
    }

    pub const fn revision(self) -> DeviceRevision {
        self.revision
    }
}

/// Evidence attached to one physical hardware identity field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HardwareFieldEvidence {
    class: EvidenceClass,
    review: EvidenceReviewDisposition,
    source_locator: &'static str,
    source_revision: &'static str,
    observation_scenario: Option<&'static str>,
}

impl HardwareFieldEvidence {
    pub const fn new(
        class: EvidenceClass,
        review: EvidenceReviewDisposition,
        source_locator: &'static str,
        source_revision: &'static str,
        observation_scenario: Option<&'static str>,
    ) -> Option<Self> {
        if source_locator.is_empty() || source_revision.is_empty() {
            return None;
        }
        if matches!(class, EvidenceClass::Observation) {
            match observation_scenario {
                Some(scenario) if !scenario.is_empty() => {}
                _ => return None,
            }
        }
        Some(Self {
            class,
            review,
            source_locator,
            source_revision,
            observation_scenario,
        })
    }

    pub const fn unknown() -> Self {
        Self {
            class: EvidenceClass::Unknown,
            review: EvidenceReviewDisposition::Pending,
            source_locator: "UNKNOWN",
            source_revision: "UNKNOWN",
            observation_scenario: None,
        }
    }

    pub const fn class(self) -> EvidenceClass {
        self.class
    }
    pub const fn review(self) -> EvidenceReviewDisposition {
        self.review
    }
    pub const fn source_locator(self) -> &'static str {
        self.source_locator
    }
    pub const fn source_revision(self) -> &'static str {
        self.source_revision
    }
    pub const fn observation_scenario(self) -> Option<&'static str> {
        self.observation_scenario
    }

    const fn accepted_for_admission(self) -> bool {
        if !matches!(self.review, EvidenceReviewDisposition::Accepted) {
            return false;
        }
        match self.class {
            EvidenceClass::Fact => true,
            EvidenceClass::Observation => self.observation_scenario.is_some(),
            EvidenceClass::Hypothesis | EvidenceClass::Unknown => false,
        }
    }
}

/// One independently evidenced physical hardware field. None is UNKNOWN;
/// it is never treated as a wildcard or inferred from another field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HardwareFieldValue {
    value: Option<&'static str>,
    evidence: HardwareFieldEvidence,
}

impl HardwareFieldValue {
    pub const fn known(value: &'static str, evidence: HardwareFieldEvidence) -> Option<Self> {
        if value.is_empty() {
            None
        } else {
            Some(Self {
                value: Some(value),
                evidence,
            })
        }
    }

    pub const fn unknown() -> Self {
        Self {
            value: None,
            evidence: HardwareFieldEvidence::unknown(),
        }
    }

    pub const fn value(self) -> Option<&'static str> {
        self.value
    }
    pub const fn evidence(self) -> HardwareFieldEvidence {
        self.evidence
    }

    const fn is_admissible(self) -> bool {
        self.value.is_some() && self.evidence.accepted_for_admission()
    }
}

/// Structured physical SMS identity. Part numbers, board revision, region,
/// clock and BIOS state remain independent fields with independent evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SmsHardwareProfileIdentity {
    board_part_number: HardwareFieldValue,
    board_revision: HardwareFieldValue,
    silicon_revision: HardwareFieldValue,
    io_asic_part_number: HardwareFieldValue,
    vdp_part_number: HardwareFieldValue,
    cpu_part_number: HardwareFieldValue,
    region_video_standard: HardwareFieldValue,
    clock_profile: HardwareFieldValue,
    bios_state: HardwareFieldValue,
}

impl SmsHardwareProfileIdentity {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        board_part_number: HardwareFieldValue,
        board_revision: HardwareFieldValue,
        silicon_revision: HardwareFieldValue,
        io_asic_part_number: HardwareFieldValue,
        vdp_part_number: HardwareFieldValue,
        cpu_part_number: HardwareFieldValue,
        region_video_standard: HardwareFieldValue,
        clock_profile: HardwareFieldValue,
        bios_state: HardwareFieldValue,
    ) -> Self {
        Self {
            board_part_number,
            board_revision,
            silicon_revision,
            io_asic_part_number,
            vdp_part_number,
            cpu_part_number,
            region_video_standard,
            clock_profile,
            bios_state,
        }
    }

    pub const fn board_part_number(self) -> HardwareFieldValue {
        self.board_part_number
    }
    pub const fn board_revision(self) -> HardwareFieldValue {
        self.board_revision
    }
    pub const fn silicon_revision(self) -> HardwareFieldValue {
        self.silicon_revision
    }
    pub const fn io_asic_part_number(self) -> HardwareFieldValue {
        self.io_asic_part_number
    }
    pub const fn vdp_part_number(self) -> HardwareFieldValue {
        self.vdp_part_number
    }
    pub const fn cpu_part_number(self) -> HardwareFieldValue {
        self.cpu_part_number
    }
    pub const fn region_video_standard(self) -> HardwareFieldValue {
        self.region_video_standard
    }
    pub const fn clock_profile(self) -> HardwareFieldValue {
        self.clock_profile
    }
    pub const fn bios_state(self) -> HardwareFieldValue {
        self.bios_state
    }
}

/// Operation-local dimensions required for exact hardware admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HardwareIdentityRequirements {
    pub board_part_number: bool,
    pub board_revision: bool,
    pub silicon_revision: bool,
    pub io_asic_part_number: bool,
    pub vdp_part_number: bool,
    pub cpu_part_number: bool,
    pub region_video_standard: bool,
    pub clock_profile: bool,
    pub bios_state: bool,
}

impl HardwareIdentityRequirements {
    /// Build an operation-local requirement mask in this stable field order:
    /// board part, board revision, silicon revision, I/O ASIC, VDP, CPU,
    /// region/video, clock profile, BIOS state.
    pub const fn new(required: [bool; 9]) -> Self {
        Self {
            board_part_number: required[0],
            board_revision: required[1],
            silicon_revision: required[2],
            io_asic_part_number: required[3],
            vdp_part_number: required[4],
            cpu_part_number: required[5],
            region_video_standard: required[6],
            clock_profile: required[7],
            bios_state: required[8],
        }
    }

    const fn has_any_requirement(self) -> bool {
        self.board_part_number
            || self.board_revision
            || self.silicon_revision
            || self.io_asic_part_number
            || self.vdp_part_number
            || self.cpu_part_number
            || self.region_video_standard
            || self.clock_profile
            || self.bios_state
    }

    /// Production SMS I/O admission requires every physical identity dimension.
    /// Partial masks remain representable for test fixtures and untrusted
    /// selectors, but cannot authorize production reads or writes.
    const fn requires_all_dimensions(self) -> bool {
        self.board_part_number
            && self.board_revision
            && self.silicon_revision
            && self.io_asic_part_number
            && self.vdp_part_number
            && self.cpu_part_number
            && self.region_video_standard
            && self.clock_profile
            && self.bios_state
    }

    pub const fn is_satisfied_by(self, identity: SmsHardwareProfileIdentity) -> bool {
        (!self.board_part_number || identity.board_part_number.is_admissible())
            && (!self.board_revision || identity.board_revision.is_admissible())
            && (!self.silicon_revision || identity.silicon_revision.is_admissible())
            && (!self.io_asic_part_number || identity.io_asic_part_number.is_admissible())
            && (!self.vdp_part_number || identity.vdp_part_number.is_admissible())
            && (!self.cpu_part_number || identity.cpu_part_number.is_admissible())
            && (!self.region_video_standard || identity.region_video_standard.is_admissible())
            && (!self.clock_profile || identity.clock_profile.is_admissible())
            && (!self.bios_state || identity.bios_state.is_admissible())
    }
}

/// Stable identifier for one software-visible I/O operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoOperationId(&'static str);

impl IoOperationId {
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

/// Port/decode scope represented as an explicit value/mask pair.
/// Exact operation identity for a maskable interrupt acknowledge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InterruptAcknowledgeAuthorizationSelector {
    profile: ProfileIdentity,
    software_model: SoftwareDeviceModelIdentity,
    device: DeviceIdentity,
    operation: IoOperationId,
}

impl InterruptAcknowledgeAuthorizationSelector {
    pub const fn new(
        profile: ProfileIdentity,
        software_model: SoftwareDeviceModelIdentity,
        device: DeviceIdentity,
        operation: IoOperationId,
    ) -> Self {
        Self {
            profile,
            software_model,
            device,
            operation,
        }
    }
    pub const fn profile(self) -> ProfileIdentity {
        self.profile
    }
    pub const fn software_model(self) -> SoftwareDeviceModelIdentity {
        self.software_model
    }
    pub const fn device(self) -> DeviceIdentity {
        self.device
    }
    pub const fn operation(self) -> IoOperationId {
        self.operation
    }
}

/// What the external interrupting device is authorized to put on D0-D7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InterruptAcknowledgeVectorDisposition {
    /// The selected CPU mode is IM1; the supplied data byte is ignored.
    IgnoredByIm1,
    /// The device is authorized to drive the complete vector byte.
    FullByteDriven,
    /// No accepted evidence establishes the vector source/drive behavior.
    Unknown,
}

/// Device-side acknowledge effect, distinct from the CPU vector SAMPLE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InterruptAcknowledgeEffectDisposition {
    /// Acknowledge does not mutate the device's pending/service state.
    None,
    /// The device applies this named effect through its own authorized COMMIT plan.
    Stateful { effect: IoOperationId },
    /// The device effect is unresolved and must not be admitted.
    Unknown,
}

/// Current representable software boundary for a full-byte INTACK vector sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InterruptAcknowledgeSampleBoundary {
    T3Inference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortMatch {
    value: u16,
    mask: u16,
}

impl PortMatch {
    pub const fn new(value: u16, mask: u16) -> Option<Self> {
        if mask == 0 || value & !mask != 0 {
            None
        } else {
            Some(Self { value, mask })
        }
    }

    pub const fn value(self) -> u16 {
        self.value
    }

    pub const fn mask(self) -> u16 {
        self.mask
    }

    pub const fn matches(self, port: u16) -> bool {
        port & self.mask == self.value
    }
}

/// Admission basis distinguishes software compatibility from physical hardware evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoAuthorizationBasis {
    /// Requires the operation's complete accepted physical identity dimensions.
    PhysicalHardware,
    /// Binds only an explicit software profile/model; physical identity stays UNKNOWN.
    SoftwareCompatibility,
}

/// Direction is explicit even though this first contract authorizes writes only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoDirection {
    Write,
}

/// Project evidence taxonomy. It is not collapsed into a generic known/unknown bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvidenceClass {
    Fact,
    Observation,
    Hypothesis,
    Unknown,
}

/// Compatibility event accepted for the narrow I/O operation.
///
/// This is a software-visible operation completion, not a physical T-state,
/// WR edge, slot, callback, or sub-T-state boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompatibilityBoundary {
    CompletedIoWriteOperation,
}

/// Internal CPU/bridge rendezvous used to deliver the operation receipt.
///
/// This does not assert a physical device acceptance edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoCommitRendezvous {
    CpuBridgeCompletion,
}

/// Untrusted lookup request. Possessing or constructing this value grants nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoCommitAuthorizationSelector {
    profile: ProfileIdentity,
    software_model: SoftwareDeviceModelIdentity,
    device: DeviceIdentity,
    sms_hardware_profile: Option<SmsHardwareProfileIdentity>,
    hardware_requirements: Option<HardwareIdentityRequirements>,
    operation: IoOperationId,
    port: PortMatch,
    direction: IoDirection,
}

impl IoCommitAuthorizationSelector {
    pub const fn new(
        profile: ProfileIdentity,
        software_model: SoftwareDeviceModelIdentity,
        device: DeviceIdentity,
        operation: IoOperationId,
        port: PortMatch,
        direction: IoDirection,
    ) -> Self {
        Self {
            profile,
            software_model,
            device,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation,
            port,
            direction,
        }
    }

    /// Attach a structured physical identity and the exact dimensions required
    /// by this operation. Missing required fields and unaccepted evidence block.
    pub const fn with_sms_hardware_profile(
        mut self,
        identity: SmsHardwareProfileIdentity,
        requirements: HardwareIdentityRequirements,
    ) -> Self {
        self.sms_hardware_profile = Some(identity);
        self.hardware_requirements = Some(requirements);
        self
    }

    pub const fn sms_hardware_profile(self) -> Option<SmsHardwareProfileIdentity> {
        self.sms_hardware_profile
    }

    pub const fn hardware_requirements(self) -> Option<HardwareIdentityRequirements> {
        self.hardware_requirements
    }

    pub const fn profile(self) -> ProfileIdentity {
        self.profile
    }

    pub const fn software_model(self) -> SoftwareDeviceModelIdentity {
        self.software_model
    }

    pub const fn device(self) -> DeviceIdentity {
        self.device
    }

    pub const fn operation(self) -> IoOperationId {
        self.operation
    }

    pub const fn port(self) -> PortMatch {
        self.port
    }

    pub const fn direction(self) -> IoDirection {
        self.direction
    }
}

/// Review state attached to a field-level evidence record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvidenceReviewDisposition {
    Accepted,
    Pending,
    Rejected,
}

/// Why an authorization request could not be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationError {
    InvalidSelector,
    Blocked,
    EvidenceNotAccepted,
}

impl fmt::Display for AuthorizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSelector => f.write_str("invalid I/O authorization selector"),
            Self::Blocked => f.write_str("I/O authorization is unresolved"),
            Self::EvidenceNotAccepted => f.write_str("I/O authorization evidence is not accepted"),
        }
    }
}

impl std::error::Error for AuthorizationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct EvidenceIdentity {
    digest: [u8; 32],
    class: EvidenceClass,
    review: EvidenceReviewDisposition,
    source_locator: &'static str,
    source_revision: &'static str,
    observation_scenario: Option<&'static str>,
}

/// Runtime identity of the active SMS machine instance. It binds an otherwise
/// valid operation capability to one owner/generation pair; it is not evidence
/// of hardware compatibility or operation admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoCommitRuntimeIdentity {
    owner_id: u64,
    generation: u64,
}

impl IoCommitRuntimeIdentity {
    pub const fn new(owner_id: u64, generation: u64) -> Option<Self> {
        if owner_id == 0 || generation == 0 {
            None
        } else {
            Some(Self {
                owner_id,
                generation,
            })
        }
    }
    pub const fn owner_id(self) -> u64 {
        self.owner_id
    }
    pub const fn generation(self) -> u64 {
        self.generation
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct AuthorizationRecord {
    selector: IoCommitAuthorizationSelector,
    evidence: EvidenceIdentity,
    boundary: CompatibilityBoundary,
    rendezvous: IoCommitRendezvous,
}

/// Opaque proof of one exact, registry-resolved I/O commit authorization.
///
/// Its private representation prevents external crates from manufacturing a
/// token by filling public fields. It is Copy so the exact same identity can be
/// retained in a descriptor, retry state, and snapshot.
///
/// Construction is restricted to this crate's reviewed registry path. The
/// supplied runtime identity is copied into the resulting capability only after
/// the selector has matched a registry-owned operation/evidence record.
///
/// ```compile_fail
/// use sun_device_contracts::IoCommitAuthorization;
/// let _forged = IoCommitAuthorization { claims: todo!() };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoCommitAuthorization {
    record: &'static AuthorizationRecord,
    basis: IoAuthorizationBasis,
    runtime: IoCommitRuntimeIdentity,
}

impl IoCommitAuthorization {
    pub const fn basis(self) -> IoAuthorizationBasis {
        self.basis
    }

    pub const fn profile(self) -> ProfileIdentity {
        self.record.selector.profile
    }

    pub const fn device(self) -> DeviceIdentity {
        self.record.selector.device
    }

    pub const fn operation(self) -> IoOperationId {
        self.record.selector.operation
    }

    pub const fn port(self) -> PortMatch {
        self.record.selector.port
    }

    pub const fn direction(self) -> IoDirection {
        self.record.selector.direction
    }

    pub const fn evidence_class(self) -> EvidenceClass {
        self.record.evidence.class
    }

    pub const fn evidence_review_disposition(self) -> EvidenceReviewDisposition {
        self.record.evidence.review
    }

    pub const fn evidence_digest(self) -> [u8; 32] {
        self.record.evidence.digest
    }

    pub const fn evidence_source_locator(self) -> &'static str {
        self.record.evidence.source_locator
    }

    pub const fn evidence_source_revision(self) -> &'static str {
        self.record.evidence.source_revision
    }
    pub const fn observation_scenario(self) -> Option<&'static str> {
        self.record.evidence.observation_scenario
    }
    pub const fn compatibility_boundary(self) -> CompatibilityBoundary {
        self.record.boundary
    }

    pub const fn rendezvous(self) -> IoCommitRendezvous {
        self.record.rendezvous
    }

    pub const fn owner_id(self) -> u64 {
        self.runtime.owner_id()
    }

    pub const fn generation(self) -> u64 {
        self.runtime.generation()
    }

    pub const fn software_model(self) -> SoftwareDeviceModelIdentity {
        self.record.selector.software_model
    }

    /// Structured physical identity carried by this exact authorization.
    pub const fn sms_hardware_profile(self) -> Option<SmsHardwareProfileIdentity> {
        self.record.selector.sms_hardware_profile
    }

    /// Operation-local physical identity requirements carried by this authorization.
    pub const fn hardware_requirements(self) -> Option<HardwareIdentityRequirements> {
        self.record.selector.hardware_requirements
    }

    /// Check selector dimensions available to a bus transaction. The machine
    /// owner must separately compare the exact active profile and device.
    pub const fn authorizes_port_write(self, port_address: u16) -> bool {
        matches!(self.record.selector.direction, IoDirection::Write)
            && self.record.selector.port.matches(port_address)
            && matches!(
                self.record.boundary,
                CompatibilityBoundary::CompletedIoWriteOperation
            )
            && matches!(
                self.record.rendezvous,
                IoCommitRendezvous::CpuBridgeCompletion
            )
    }
}
/// Software-model sample boundary for an I/O read.
///
/// T3Inference is an inferred compatibility boundary only. It does not assert a
/// physical T3 edge, /RD transition, device latch edge, or sub-T-state timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoReadSampleBoundary {
    T3Inference,
}

/// Stable identifier for one device-side effect caused by sampling an I/O read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoReadEffectId(&'static str);

impl IoReadEffectId {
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

/// Device-state effect associated with the exact read operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoReadEffectDisposition {
    /// Sampling returns a value without mutating device state.
    NoStateMutation,
    /// Sampling performs this named effect and therefore requires staged commit.
    StatefulSample { effect: IoReadEffectId },
}

/// Electrical bus-drive disposition, distinct from semantic known-bit masks.
///
/// The first implementation can authorize only a fully driven byte. A partial
/// drive without a separately reviewed bus-resolution contract remains blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoReadDriveDisposition {
    /// The device electrically drives all eight data bits for this operation.
    FullByteDriven,
    /// The SMS software profile returns a complete compatibility byte without
    /// asserting physical electrical drive ownership for any data-bus bit.
    SoftwareCompatibilityByte,
    /// Some bits are undriven and no accepted resolver is bound to the contract.
    PartialDriveUnresolved { driven_mask: u8 },
}

/// Operation-local read semantics bound into one authorization selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoReadOperationContract {
    sample_boundary: IoReadSampleBoundary,
    effect_disposition: IoReadEffectDisposition,
    drive_disposition: IoReadDriveDisposition,
}

impl IoReadOperationContract {
    pub const fn new(
        sample_boundary: IoReadSampleBoundary,
        effect_disposition: IoReadEffectDisposition,
        drive_disposition: IoReadDriveDisposition,
    ) -> Self {
        Self {
            sample_boundary,
            effect_disposition,
            drive_disposition,
        }
    }

    pub const fn sample_boundary(self) -> IoReadSampleBoundary {
        self.sample_boundary
    }

    pub const fn effect_disposition(self) -> IoReadEffectDisposition {
        self.effect_disposition
    }

    pub const fn drive_disposition(self) -> IoReadDriveDisposition {
        self.drive_disposition
    }
}

/// Untrusted lookup request for one exact I/O read operation.
///
/// This selector is not an authorization. Production admission requires a
/// matching record in this crate's private read registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoReadAuthorizationSelector {
    profile: ProfileIdentity,
    software_model: SoftwareDeviceModelIdentity,
    device: DeviceIdentity,
    sms_hardware_profile: Option<SmsHardwareProfileIdentity>,
    hardware_requirements: Option<HardwareIdentityRequirements>,
    operation: IoOperationId,
    port: PortMatch,
    contract: IoReadOperationContract,
}

impl IoReadAuthorizationSelector {
    pub const fn new(
        profile: ProfileIdentity,
        software_model: SoftwareDeviceModelIdentity,
        device: DeviceIdentity,
        operation: IoOperationId,
        port: PortMatch,
        contract: IoReadOperationContract,
    ) -> Self {
        Self {
            profile,
            software_model,
            device,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation,
            port,
            contract,
        }
    }

    /// Attach the structured physical identity and exact fields required by
    /// this operation. Missing required fields remain inadmissible.
    pub const fn with_sms_hardware_profile(
        mut self,
        identity: SmsHardwareProfileIdentity,
        requirements: HardwareIdentityRequirements,
    ) -> Self {
        self.sms_hardware_profile = Some(identity);
        self.hardware_requirements = Some(requirements);
        self
    }

    pub const fn profile(self) -> ProfileIdentity {
        self.profile
    }

    pub const fn software_model(self) -> SoftwareDeviceModelIdentity {
        self.software_model
    }

    pub const fn device(self) -> DeviceIdentity {
        self.device
    }

    pub const fn sms_hardware_profile(self) -> Option<SmsHardwareProfileIdentity> {
        self.sms_hardware_profile
    }

    pub const fn hardware_requirements(self) -> Option<HardwareIdentityRequirements> {
        self.hardware_requirements
    }

    pub const fn operation(self) -> IoOperationId {
        self.operation
    }

    pub const fn port(self) -> PortMatch {
        self.port
    }

    pub const fn operation_contract(self) -> IoReadOperationContract {
        self.contract
    }

    pub const fn sample_boundary(self) -> IoReadSampleBoundary {
        self.contract.sample_boundary()
    }

    pub const fn effect_disposition(self) -> IoReadEffectDisposition {
        self.contract.effect_disposition()
    }

    pub const fn drive_disposition(self) -> IoReadDriveDisposition {
        self.contract.drive_disposition()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct IoReadAuthorizationRecord {
    selector: IoReadAuthorizationSelector,
    evidence: EvidenceIdentity,
}

/// Opaque proof of one exact, registry-resolved I/O read authorization.
///
/// Its basis distinguishes physical hardware from the separate software
/// compatibility path. The latter is restricted to full-byte operations and
/// never promotes unresolved electrical bus-drive behavior.
///
/// It is Copy so the same identity can be retained in a transaction descriptor,
/// retry state, and snapshot. It is distinct from IoCommitAuthorization and
/// cannot authorize a write.
///
/// Construction is restricted to this crate's reviewed registry path.
///
/// ```compile_fail
/// use sun_device_contracts::IoReadAuthorization;
/// let _forged = IoReadAuthorization { claims: todo!() };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IoReadAuthorization {
    record: &'static IoReadAuthorizationRecord,
    basis: IoAuthorizationBasis,
    runtime: IoCommitRuntimeIdentity,
}

impl IoReadAuthorization {
    pub const fn basis(self) -> IoAuthorizationBasis {
        self.basis
    }

    pub const fn profile(self) -> ProfileIdentity {
        self.record.selector.profile
    }

    pub const fn software_model(self) -> SoftwareDeviceModelIdentity {
        self.record.selector.software_model
    }

    pub const fn device(self) -> DeviceIdentity {
        self.record.selector.device
    }

    pub const fn operation(self) -> IoOperationId {
        self.record.selector.operation
    }

    pub const fn port(self) -> PortMatch {
        self.record.selector.port
    }

    pub const fn sample_boundary(self) -> IoReadSampleBoundary {
        self.record.selector.contract.sample_boundary()
    }

    pub const fn effect_disposition(self) -> IoReadEffectDisposition {
        self.record.selector.contract.effect_disposition()
    }

    pub const fn drive_disposition(self) -> IoReadDriveDisposition {
        self.record.selector.contract.drive_disposition()
    }

    pub const fn evidence_class(self) -> EvidenceClass {
        self.record.evidence.class
    }

    pub const fn evidence_review_disposition(self) -> EvidenceReviewDisposition {
        self.record.evidence.review
    }

    pub const fn evidence_digest(self) -> [u8; 32] {
        self.record.evidence.digest
    }

    pub const fn evidence_source_locator(self) -> &'static str {
        self.record.evidence.source_locator
    }

    pub const fn evidence_source_revision(self) -> &'static str {
        self.record.evidence.source_revision
    }

    pub const fn observation_scenario(self) -> Option<&'static str> {
        self.record.evidence.observation_scenario
    }

    pub const fn owner_id(self) -> u64 {
        self.runtime.owner_id()
    }

    pub const fn generation(self) -> u64 {
        self.runtime.generation()
    }

    /// Check the exact port and the only currently representable sample
    /// boundary/drive combination that can authorize a byte read.
    pub const fn authorizes_port_read(self, port_address: u16) -> bool {
        self.record.selector.port.matches(port_address)
            && matches!(
                self.record.selector.contract.sample_boundary,
                IoReadSampleBoundary::T3Inference
            )
            && matches!(
                self.record.selector.contract.drive_disposition,
                IoReadDriveDisposition::FullByteDriven
                    | IoReadDriveDisposition::SoftwareCompatibilityByte
            )
    }

    pub const fn sms_hardware_profile(self) -> Option<SmsHardwareProfileIdentity> {
        self.record.selector.sms_hardware_profile
    }

    pub const fn hardware_requirements(self) -> Option<HardwareIdentityRequirements> {
        self.record.selector.hardware_requirements
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct InterruptAcknowledgeAuthorizationRecord {
    selector: InterruptAcknowledgeAuthorizationSelector,
    evidence: EvidenceIdentity,
    vector_disposition: InterruptAcknowledgeVectorDisposition,
    effect_disposition: InterruptAcknowledgeEffectDisposition,
}

/// Opaque profile/device/operation authorization for one Z80 INTACK cycle.
///
/// Construction is limited to the crate-owned compatibility registry. The
/// token binds the exact active Z80 owner and machine generation and keeps
/// vector SAMPLE separate from any device-side acknowledge COMMIT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InterruptAcknowledgeAuthorization {
    record: &'static InterruptAcknowledgeAuthorizationRecord,
    basis: IoAuthorizationBasis,
    runtime: IoCommitRuntimeIdentity,
}

impl InterruptAcknowledgeAuthorization {
    pub const fn basis(self) -> IoAuthorizationBasis {
        self.basis
    }
    pub const fn profile(self) -> ProfileIdentity {
        self.record.selector.profile
    }
    pub const fn software_model(self) -> SoftwareDeviceModelIdentity {
        self.record.selector.software_model
    }
    pub const fn device(self) -> DeviceIdentity {
        self.record.selector.device
    }
    pub const fn operation(self) -> IoOperationId {
        self.record.selector.operation
    }
    pub const fn vector_disposition(self) -> InterruptAcknowledgeVectorDisposition {
        self.record.vector_disposition
    }
    pub const fn effect_disposition(self) -> InterruptAcknowledgeEffectDisposition {
        self.record.effect_disposition
    }
    pub const fn evidence_class(self) -> EvidenceClass {
        self.record.evidence.class
    }
    pub const fn evidence_review_disposition(self) -> EvidenceReviewDisposition {
        self.record.evidence.review
    }
    pub const fn evidence_digest(self) -> [u8; 32] {
        self.record.evidence.digest
    }
    pub const fn evidence_source_locator(self) -> &'static str {
        self.record.evidence.source_locator
    }
    pub const fn evidence_source_revision(self) -> &'static str {
        self.record.evidence.source_revision
    }
    pub const fn owner_id(self) -> u64 {
        self.runtime.owner_id()
    }
    pub const fn generation(self) -> u64 {
        self.runtime.generation()
    }
    pub const fn requires_vector_sample(self) -> bool {
        matches!(
            self.record.vector_disposition,
            InterruptAcknowledgeVectorDisposition::FullByteDriven
        )
    }
    pub const fn authorizes_mode(self, mode: u8) -> bool {
        match self.record.vector_disposition {
            InterruptAcknowledgeVectorDisposition::IgnoredByIm1 => mode == 1,
            InterruptAcknowledgeVectorDisposition::FullByteDriven => mode == 0 || mode == 2,
            InterruptAcknowledgeVectorDisposition::Unknown => false,
        }
    }
}

fn validate_production_hardware_requirements(
    requirements: HardwareIdentityRequirements,
) -> Result<(), AuthorizationError> {
    if requirements.requires_all_dimensions() {
        Ok(())
    } else {
        Err(AuthorizationError::Blocked)
    }
}

/// Physical-hardware registry remains intentionally empty; software compatibility
/// has its own separate registry below.
const PRODUCTION_REGISTRY: &[AuthorizationRecord] = &[];

/// Physical-hardware I/O-read registry remains intentionally empty.
const PRODUCTION_READ_REGISTRY: &[IoReadAuthorizationRecord] = &[];
/// Accepted SMS1 INTACK software-compatibility evidence. Digest is SHA-256
/// of docs/compatibility/SMS1_INTACK_COMPATIBILITY_20261226.md.
const SMS1_INTACK_COMPATIBILITY_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        175, 224, 220, 210, 206, 145, 92, 12, 84, 213, 90, 146, 204, 46, 41, 71, 151, 72, 228, 242,
        145, 121, 146, 147, 114, 223, 158, 10, 157, 123, 202, 242,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS1_INTACK_COMPATIBILITY_20261226.md",
    source_revision: "ad3c0fa54ab10282c766447ff1220be9331ff0f6",
    observation_scenario: Some(
        "SMS1 NTSC Japan INTACK: IM1 vector ignored; VDP pending state unchanged",
    ),
};

/// Owner-approved software compatibility evidence. Its digest is the
/// SHA-256 of the exact contract file below; it is not physical-hardware evidence.
const SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        47, 57, 255, 203, 243, 185, 112, 166, 114, 15, 153, 2, 72, 9, 119, 251, 254, 39, 217, 127,
        19, 195, 99, 67, 51, 125, 23, 129, 120, 219, 78, 155,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS1_VDP_STATUS_READ_COMPATIBILITY_20261228.md",
    source_revision: "SMS1-VDP-STATUS-READ-COMPAT-20261228-r1",
    observation_scenario: Some(
        "SMS1 NTSC Japan VDP status byte and destructive acknowledgement software compatibility",
    ),
};

/// Accepted owner-approved cross-region YM2413 software-compatibility evidence.
/// SHA-256 of docs/compatibility/SMS_YM2413_CROSS_REGION_SOFTWARE_COMPATIBILITY_20270101.md.
const SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        55, 37, 232, 66, 78, 219, 56, 206, 147, 203, 85, 50, 132, 119, 207, 132, 12, 5, 234, 113,
        219, 86, 52, 227, 192, 131, 48, 160, 161, 47, 205, 14,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS_YM2413_CROSS_REGION_SOFTWARE_COMPATIBILITY_20270101.md",
    source_revision: "SMS-YM2413-CROSS-REGION-20270101-r1",
    observation_scenario: Some(
        "owner-approved virtual YM2413 software interface across all seven SMS profiles; physical identity remains UNKNOWN",
    ),
};

const SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        18, 3, 243, 68, 53, 94, 174, 2, 137, 36, 127, 101, 242, 204, 72, 104, 133, 219, 206, 67,
        224, 235, 26, 75, 247, 163, 212, 103, 8, 178, 117, 43,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS1_NTSC_JAPAN_MAPPER_VDP_IO_ADMISSION_20261224.md",
    source_revision: "ecf047cb156b145ad826ae684c41bd90a0132e7d",
    observation_scenario: Some(
        "owner-authorized SMS1 NTSC Japan software compatibility; not physical silicon",
    ),
};

/// Dedicated evidence for the admitted SMS1 high-port no-effect write window.
const SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        81, 178, 191, 185, 39, 135, 109, 198, 64, 119, 209, 183, 118, 10, 214, 183, 136, 102, 71,
        227, 19, 172, 210, 236, 237, 87, 158, 119, 113, 31, 153, 100,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS1_IO_HIGH_PORT_WRITE_NO_EFFECT_20261227.md",
    source_revision: "SMS1-IO-HIGH-WRITE-NOEFFECT-20261227-r1",
    observation_scenario: Some(
        "SMS1 NTSC Japan writes to low-byte $C0-$DF complete without a peripheral write effect",
    ),
};

/// V1-derived evidence for optional Japanese FM ports when no YM2413 is selected.
const SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        197, 82, 149, 140, 222, 99, 206, 145, 103, 170, 92, 79, 217, 180, 202, 203, 204, 86, 243,
        35, 206, 241, 32, 167, 179, 36, 110, 38, 209, 64, 115, 67,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS1_FM_PORTS_WITHOUT_YM2413_20261228.md",
    source_revision: "SMS1-FM-PORT-NO-EFFECT-20261228-r1",
    observation_scenario: Some(
        "V1 SMS1 PSG-only software path: $F0-$F2 have no device effect when no YM2413 is attached",
    ),
};

/// Dedicated evidence for the admitted SDSC Debug Console write-only ports.
const SMS_SDSC_DEBUG_CONSOLE_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        153, 33, 165, 166, 140, 26, 215, 116, 180, 182, 22, 95, 41, 33, 89, 3, 153, 170, 121, 89,
        83, 142, 21, 196, 201, 164, 63, 23, 239, 178, 132, 41,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS_SDSC_DEBUG_CONSOLE_20270101.md",
    source_revision: "SMS-SDSC-DEBUG-CONSOLE-20270101-r1",
    observation_scenario: Some(
        "SDSC Debug Console: $FC control and $FD data are write-only diagnostic sink ports for the seven admitted SMS software profiles",
    ),
};

/// Dedicated evidence for the admitted SMS I/O read window `$00-$3F`:
/// open bus on SMS1 profiles, `$FF` on SMS2 profiles.
const SMS_IO_LOW_PORT_READ_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        16, 199, 142, 31, 241, 176, 102, 253, 62, 52, 76, 69, 222, 220, 4, 49, 119, 151, 155, 78,
        132, 206, 118, 254, 54, 112, 79, 206, 147, 75, 137, 169,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS_IO_LOW_PORT_READ_WINDOW_20270101.md",
    source_revision: "SMS-IO-LOW-PORT-READ-20270101-r1",
    observation_scenario: Some(
        "SMS I/O reads $00-$3F: SMS1 profiles sample the open-bus byte (last memory byte sampled by the CPU); SMS2 profiles sample $FF",
    ),
};

/// Dedicated evidence for the admitted SMS1 PSG output decode window.
const SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE: EvidenceIdentity = EvidenceIdentity {
    digest: [
        32, 8, 133, 144, 216, 4, 174, 88, 209, 196, 155, 145, 205, 206, 237, 84, 135, 197, 21, 179,
        184, 64, 251, 120, 234, 204, 162, 230, 93, 132, 176, 223,
    ],
    class: EvidenceClass::Observation,
    review: EvidenceReviewDisposition::Accepted,
    source_locator: "docs/compatibility/SMS1_PSG_IO_COMPATIBILITY_20261227.md",
    source_revision: "SMS1-PSG-IO-20261227-r2",
    observation_scenario: Some(
        "SMS1 NTSC Japan software I/O A7/A6/A0 decode: VDP mirrors, VCounter read, PSG writes, controller and memory-control mirrors",
    ),
};

const SMS1_COMPATIBILITY_PROFILE: ProfileIdentity = ProfileIdentity {
    id: "sms1-ntsc-japan",
    revision: 1,
    contract_version: 1,
};
const SMS1_COMPATIBILITY_MODEL: SoftwareDeviceModelIdentity = SoftwareDeviceModelIdentity {
    id: "sms1-ntsc-japan",
    revision: 1,
    contract_revision: 1,
};
const SMS_PHYSICAL_IDENTITY_UNRESOLVED: DeviceIdentity = DeviceIdentity {
    family: "sms-physical-identity-unresolved",
    revision: DeviceRevision::Unknown,
};
const SMS1_VDP_DATA_PORT: PortMatch = PortMatch {
    value: 0x0080,
    mask: 0x00C1,
};
const SMS1_VDP_CONTROL_PORT: PortMatch = PortMatch {
    value: 0x0081,
    mask: 0x00C1,
};
const SMS1_VCOUNTER_PORT: PortMatch = PortMatch {
    value: 0x0040,
    mask: 0x00C1,
};
const SMS1_HCOUNTER_PORT: PortMatch = PortMatch {
    value: 0x0041,
    mask: 0x00C1,
};
const SMS1_PSG_PORT_WINDOW: PortMatch = PortMatch {
    value: 0x0040,
    mask: 0x00C0,
};
const SMS1_MEMORY_CONTROL_PORT: PortMatch = PortMatch {
    value: 0x0000,
    mask: 0x00C1,
};
const SMS1_CONTROLLER_PORT_CONTROL: PortMatch = PortMatch {
    value: 0x0001,
    mask: 0x00C1,
};
const SMS1_HIGH_PORT_NO_EFFECT_WINDOW: PortMatch = PortMatch {
    value: 0x00C0,
    mask: 0x00E0,
};
const SMS1_CONTROLLER_PORT_A: PortMatch = PortMatch {
    value: 0x00C0,
    mask: 0x00C1,
};
const SMS1_CONTROLLER_PORT_B: PortMatch = PortMatch {
    value: 0x00C1,
    mask: 0x00C1,
};
/// Low I/O read window `$00-$3F` (memory-control / I/O-port-control reads):
/// open bus on SMS1 profiles, `$FF` on SMS2 profiles. See
/// `SMS_IO_LOW_PORT_READ_EVIDENCE`.
const SMS1_LOW_PORT_READ_WINDOW: PortMatch = PortMatch {
    value: 0x0000,
    mask: 0x00C0,
};

/// Separate software-only registry; the physical nine-field registry above
/// remains empty and unchanged.
// YM2413 is a software-visible optional device for every declared SMS software profile.
// These records preserve each profile/model identity and do not assert physical chip presence.
const SMS_PROFILE_IDS: [&str; 7] = [
    "sms1-ntsc-japan",
    "sms1-ntsc-export",
    "sms1-pal-europe",
    "sms1-pal-m-brazil",
    "sms2-ntsc-export",
    "sms2-pal-europe",
    "sms2-pal-m-brazil",
];

const fn sms_profile_identity(id: &'static str) -> ProfileIdentity {
    match ProfileIdentity::new(id, 1, 1) {
        Some(identity) => identity,
        None => panic!("invalid static SMS FM profile identity"),
    }
}

const fn sms_software_model_identity(id: &'static str) -> SoftwareDeviceModelIdentity {
    match SoftwareDeviceModelIdentity::new(id, 1, 1) {
        Some(identity) => identity,
        None => panic!("invalid static SMS FM software model identity"),
    }
}

const fn fm_write_record(
    profile_id: &'static str,
    operation: &'static str,
    port: u16,
) -> AuthorizationRecord {
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector::new(
            sms_profile_identity(profile_id),
            sms_software_model_identity(profile_id),
            SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            IoOperationId(operation),
            PortMatch {
                value: port,
                mask: 0x00FF,
            },
            IoDirection::Write,
        ),
        evidence: SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    }
}

const fn fm_read_record(profile_id: &'static str) -> IoReadAuthorizationRecord {
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: sms_profile_identity(profile_id),
            software_model: sms_software_model_identity(profile_id),
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.audio-control-read"),
            port: PortMatch {
                value: 0x00F2,
                mask: 0x00FF,
            },
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE,
    }
}

const fn sms_write_record(
    profile_id: &'static str,
    operation: &'static str,
    port: PortMatch,
    evidence: EvidenceIdentity,
) -> AuthorizationRecord {
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector::new(
            sms_profile_identity(profile_id),
            sms_software_model_identity(profile_id),
            SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            IoOperationId(operation),
            port,
            IoDirection::Write,
        ),
        evidence,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    }
}

const fn sms_read_record(
    profile_id: &'static str,
    operation: &'static str,
    port: PortMatch,
    effect_disposition: IoReadEffectDisposition,
    drive_disposition: IoReadDriveDisposition,
    evidence: EvidenceIdentity,
) -> IoReadAuthorizationRecord {
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: sms_profile_identity(profile_id),
            software_model: sms_software_model_identity(profile_id),
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId(operation),
            port,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition,
                drive_disposition,
            },
        },
        evidence,
    }
}

const fn sms_intack_record(profile_id: &'static str) -> InterruptAcknowledgeAuthorizationRecord {
    InterruptAcknowledgeAuthorizationRecord {
        selector: InterruptAcknowledgeAuthorizationSelector {
            profile: sms_profile_identity(profile_id),
            software_model: sms_software_model_identity(profile_id),
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            operation: IoOperationId("sms1.vdp.interrupt-acknowledge"),
        },
        evidence: SMS1_INTACK_COMPATIBILITY_EVIDENCE,
        vector_disposition: InterruptAcknowledgeVectorDisposition::IgnoredByIm1,
        effect_disposition: InterruptAcknowledgeEffectDisposition::None,
    }
}

static SMS_FM_WRITE_REGISTRY: [AuthorizationRecord; 21] = [
    fm_write_record(SMS_PROFILE_IDS[0], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[0], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[0], "sms1.fm.audio-control-write", 0x00F2),
    fm_write_record(SMS_PROFILE_IDS[1], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[1], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[1], "sms1.fm.audio-control-write", 0x00F2),
    fm_write_record(SMS_PROFILE_IDS[2], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[2], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[2], "sms1.fm.audio-control-write", 0x00F2),
    fm_write_record(SMS_PROFILE_IDS[3], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[3], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[3], "sms1.fm.audio-control-write", 0x00F2),
    fm_write_record(SMS_PROFILE_IDS[4], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[4], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[4], "sms1.fm.audio-control-write", 0x00F2),
    fm_write_record(SMS_PROFILE_IDS[5], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[5], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[5], "sms1.fm.audio-control-write", 0x00F2),
    fm_write_record(SMS_PROFILE_IDS[6], "sms1.fm.ym2413-address-write", 0x00F0),
    fm_write_record(SMS_PROFILE_IDS[6], "sms1.fm.ym2413-data-write", 0x00F1),
    fm_write_record(SMS_PROFILE_IDS[6], "sms1.fm.audio-control-write", 0x00F2),
];

static SMS_FM_READ_REGISTRY: [IoReadAuthorizationRecord; 7] = [
    fm_read_record(SMS_PROFILE_IDS[0]),
    fm_read_record(SMS_PROFILE_IDS[1]),
    fm_read_record(SMS_PROFILE_IDS[2]),
    fm_read_record(SMS_PROFILE_IDS[3]),
    fm_read_record(SMS_PROFILE_IDS[4]),
    fm_read_record(SMS_PROFILE_IDS[5]),
    fm_read_record(SMS_PROFILE_IDS[6]),
];

/// Cross-region software-compatibility records for the ordinary SMS I/O
/// operations. Each record preserves the selected profile/model identity;
/// physical identity remains `SMS_PHYSICAL_IDENTITY_UNRESOLVED`. Evidence is
/// the owner-authorized SMS software-compatibility contract (OBSERVATION),
/// not a claim about physical silicon in any region.
static SMS_REGIONAL_WRITE_REGISTRY: [AuthorizationRecord; 78] = [
    // PSG data write ($40-$7F window)
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.psg.data-write",
        SMS1_PSG_PORT_WINDOW,
        SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // High-port no-effect write ($C0-$DF)
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.io.high-port-write-no-effect",
        SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
        SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
    ),
    // FM ports without YM2413 attached (no-effect)
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F0,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F1,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.fm.port-write-no-effect-without-ym2413",
        PortMatch {
            value: 0x00F2,
            mask: 0x00FF,
        },
        SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
    ),
    // VDP data/control writes (mirrored decode)
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.vdp.data-write",
        SMS1_VDP_DATA_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.vdp.control-write",
        SMS1_VDP_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // Memory control ($3E, mirrored) and controller port control ($3F, mirrored)
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.memory-control.ram-and-io-enable",
        SMS1_MEMORY_CONTROL_PORT,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.controller.port-control-write",
        SMS1_CONTROLLER_PORT_CONTROL,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // SDSC Debug Console write-only ports ($FC control / $FD data), captured
    // as diagnostic sink state. Same software-compatibility basis as the
    // ordinary operations above; no physical identity is asserted.
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[1],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[2],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[3],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[4],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[5],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.sdsc.control-write",
        PortMatch {
            value: 0x00FC,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    sms_write_record(
        SMS_PROFILE_IDS[6],
        "sms1.sdsc.data-write",
        PortMatch {
            value: 0x00FD,
            mask: 0x00FF,
        },
        SMS_SDSC_DEBUG_CONSOLE_EVIDENCE,
    ),
    // GG high-port no-effect window (shared software registry entry, kept for GG/SG reuse)
    sms_write_record(
        SMS_PROFILE_IDS[0],
        "gg.io.high-port-write-no-effect",
        PortMatch {
            value: 0x00C0,
            mask: 0x00C0,
        },
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
];

static SMS_REGIONAL_READ_REGISTRY: [IoReadAuthorizationRecord; 7 * 7] = [
    // VDP status read ($BF mirrored): stateful, software-compatibility byte
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.vdp.status-read",
        SMS1_VDP_CONTROL_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.status-read"),
        },
        IoReadDriveDisposition::SoftwareCompatibilityByte,
        SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    ),
    // VDP data read ($BE mirrored): stateful
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.vdp.data-read",
        SMS1_VDP_DATA_PORT,
        IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId("sms1.vdp.data-read"),
        },
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // VCounter read ($7E mirrored)
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.vdp.v-counter-read",
        SMS1_VCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // HCounter read ($7F mirrored)
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.vdp.h-counter-read",
        SMS1_HCOUNTER_PORT,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // Controller port A/B reads ($DC/$DD mirrored)
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.controller.port-a-read",
        SMS1_CONTROLLER_PORT_A,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.controller.port-b-read",
        SMS1_CONTROLLER_PORT_B,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    ),
    // Low I/O read window $00-$3F: SMS1 profiles sample the open-bus byte
    // (last memory byte sampled by the CPU); SMS2 profiles sample $FF.
    // See SMS_IO_LOW_PORT_READ_EVIDENCE.
    sms_read_record(
        SMS_PROFILE_IDS[0],
        "sms1.io.low-port-read-open-bus",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[1],
        "sms1.io.low-port-read-open-bus",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[2],
        "sms1.io.low-port-read-open-bus",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[3],
        "sms1.io.low-port-read-open-bus",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[4],
        "sms1.io.low-port-read-ff",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[5],
        "sms1.io.low-port-read-ff",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
    sms_read_record(
        SMS_PROFILE_IDS[6],
        "sms1.io.low-port-read-ff",
        SMS1_LOW_PORT_READ_WINDOW,
        IoReadEffectDisposition::NoStateMutation,
        IoReadDriveDisposition::FullByteDriven,
        SMS_IO_LOW_PORT_READ_EVIDENCE,
    ),
];

static SMS_REGIONAL_INTACK_REGISTRY: [InterruptAcknowledgeAuthorizationRecord; 7] = [
    sms_intack_record(SMS_PROFILE_IDS[0]),
    sms_intack_record(SMS_PROFILE_IDS[1]),
    sms_intack_record(SMS_PROFILE_IDS[2]),
    sms_intack_record(SMS_PROFILE_IDS[3]),
    sms_intack_record(SMS_PROFILE_IDS[4]),
    sms_intack_record(SMS_PROFILE_IDS[5]),
    sms_intack_record(SMS_PROFILE_IDS[6]),
];

const SOFTWARE_COMPATIBILITY_REGISTRY: &[AuthorizationRecord] = &[
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.psg.data-write"),
            port: SMS1_PSG_PORT_WINDOW,
            direction: IoDirection::Write,
        },
        evidence: SMS1_PSG_SOFTWARE_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.io.high-port-write-no-effect"),
            port: SMS1_HIGH_PORT_NO_EFFECT_WINDOW,
            direction: IoDirection::Write,
        },
        evidence: SMS1_HIGH_PORT_NO_EFFECT_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.port-write-no-effect-without-ym2413"),
            port: PortMatch {
                value: 0x00F0,
                mask: 0x00FF,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.port-write-no-effect-without-ym2413"),
            port: PortMatch {
                value: 0x00F1,
                mask: 0x00FF,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.port-write-no-effect-without-ym2413"),
            port: PortMatch {
                value: 0x00F2,
                mask: 0x00FF,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS1_FM_PORT_NO_EFFECT_WITHOUT_YM2413_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.ym2413-address-write"),
            port: PortMatch {
                value: 0x00F0,
                mask: 0x00FF,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.ym2413-data-write"),
            port: PortMatch {
                value: 0x00F1,
                mask: 0x00FF,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.audio-control-write"),
            port: PortMatch {
                value: 0x00F2,
                mask: 0x00FF,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.vdp.data-write"),
            port: SMS1_VDP_DATA_PORT,
            direction: IoDirection::Write,
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.vdp.control-write"),
            port: SMS1_VDP_CONTROL_PORT,
            direction: IoDirection::Write,
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.memory-control.ram-and-io-enable"),
            port: SMS1_MEMORY_CONTROL_PORT,
            direction: IoDirection::Write,
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.controller.port-control-write"),
            port: SMS1_CONTROLLER_PORT_CONTROL,
            direction: IoDirection::Write,
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
    AuthorizationRecord {
        selector: IoCommitAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("gg.io.high-port-write-no-effect"),
            port: PortMatch {
                value: 0x00C0,
                mask: 0x00C0,
            },
            direction: IoDirection::Write,
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
        boundary: CompatibilityBoundary::CompletedIoWriteOperation,
        rendezvous: IoCommitRendezvous::CpuBridgeCompletion,
    },
];

const SOFTWARE_COMPATIBILITY_INTERRUPT_ACK_REGISTRY: &[InterruptAcknowledgeAuthorizationRecord] =
    &[InterruptAcknowledgeAuthorizationRecord {
        selector: InterruptAcknowledgeAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            operation: IoOperationId("sms1.vdp.interrupt-acknowledge"),
        },
        evidence: SMS1_INTACK_COMPATIBILITY_EVIDENCE,
        vector_disposition: InterruptAcknowledgeVectorDisposition::IgnoredByIm1,
        effect_disposition: InterruptAcknowledgeEffectDisposition::None,
    }];

const SOFTWARE_COMPATIBILITY_READ_REGISTRY: &[IoReadAuthorizationRecord] = &[
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.vdp.status-read"),
            port: SMS1_VDP_CONTROL_PORT,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::StatefulSample {
                    effect: IoReadEffectId("sms1.vdp.status-read"),
                },
                drive_disposition: IoReadDriveDisposition::SoftwareCompatibilityByte,
            },
        },
        evidence: SMS1_VDP_STATUS_READ_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.vdp.data-read"),
            port: SMS1_VDP_DATA_PORT,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::StatefulSample {
                    effect: IoReadEffectId("sms1.vdp.data-read"),
                },
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.vdp.v-counter-read"),
            port: SMS1_VCOUNTER_PORT,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.vdp.h-counter-read"),
            port: SMS1_HCOUNTER_PORT,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.controller.port-a-read"),
            port: SMS1_CONTROLLER_PORT_A,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.controller.port-b-read"),
            port: SMS1_CONTROLLER_PORT_B,
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("sms1.fm.audio-control-read"),
            port: PortMatch {
                value: 0x00F2,
                mask: 0x00FF,
            },
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS_YM2413_CROSS_REGION_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("gg.system.port-read"),
            port: PortMatch {
                value: 0x0000,
                mask: 0x00C0,
            },
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
    IoReadAuthorizationRecord {
        selector: IoReadAuthorizationSelector {
            profile: SMS1_COMPATIBILITY_PROFILE,
            software_model: SMS1_COMPATIBILITY_MODEL,
            device: SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            sms_hardware_profile: None,
            hardware_requirements: None,
            operation: IoOperationId("gg.vdp.h-counter-read"),
            port: PortMatch {
                value: 0x0041,
                mask: 0x00C1,
            },
            contract: IoReadOperationContract {
                sample_boundary: IoReadSampleBoundary::T3Inference,
                effect_disposition: IoReadEffectDisposition::NoStateMutation,
                drive_disposition: IoReadDriveDisposition::FullByteDriven,
            },
        },
        evidence: SMS1_SOFTWARE_COMPATIBILITY_EVIDENCE,
    },
];

/// Resolve a selector only against the immutable, crate-owned production registry.
///
/// Callers cannot supply evidence, a boundary, or a registry entry. The runtime
/// identity only binds a registry-authorized operation to the active machine;
/// it is not compatibility evidence. Until a reviewed record is added here,
/// every valid request fails closed.
/// Resolve an owner-approved software compatibility I/O write without
/// manufacturing or satisfying any physical hardware identity field.
pub fn resolve_software_compatibility_io_commit_authorization(
    selector: IoCommitAuthorizationSelector,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoCommitAuthorization, AuthorizationError> {
    validate_software_compatibility_selector(selector)?;
    let record = SOFTWARE_COMPATIBILITY_REGISTRY
        .iter()
        .find(|record| record.selector == selector)
        .or_else(|| {
            SMS_FM_WRITE_REGISTRY
                .iter()
                .find(|record| record.selector == selector)
        })
        .or_else(|| {
            SMS_REGIONAL_WRITE_REGISTRY
                .iter()
                .find(|record| record.selector == selector)
        })
        .ok_or(AuthorizationError::Blocked)?;
    build_static_authorization(record, IoAuthorizationBasis::SoftwareCompatibility, runtime)
}

pub fn resolve_io_commit_authorization(
    selector: IoCommitAuthorizationSelector,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoCommitAuthorization, AuthorizationError> {
    validate_selector(selector)?;
    let (Some(hardware), Some(requirements)) = (
        selector.sms_hardware_profile,
        selector.hardware_requirements,
    ) else {
        return Err(AuthorizationError::Blocked);
    };
    validate_production_hardware_requirements(requirements)?;
    if !requirements.is_satisfied_by(hardware) {
        return Err(AuthorizationError::Blocked);
    }
    let record = PRODUCTION_REGISTRY
        .iter()
        .find(|record| record.selector == selector)
        .ok_or(AuthorizationError::Blocked)?;
    build_static_authorization(record, IoAuthorizationBasis::PhysicalHardware, runtime)
}
/// Resolve a read selector only against the immutable, crate-owned production registry.
///
/// Callers cannot supply evidence or registry records. The runtime identity only
/// binds an already reviewed operation to the active machine instance. Until a
/// reviewed read record exists, every valid request fails closed.
/// Resolve an owner-approved software compatibility I/O read. The
/// physical identity remains UNKNOWN; only a full-byte reviewed read record
/// can be issued through this path.
pub fn resolve_software_compatibility_io_read_authorization(
    selector: IoReadAuthorizationSelector,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoReadAuthorization, AuthorizationError> {
    validate_software_compatibility_io_read_selector(selector)?;
    let record = SOFTWARE_COMPATIBILITY_READ_REGISTRY
        .iter()
        .find(|record| record.selector == selector)
        .or_else(|| {
            SMS_FM_READ_REGISTRY
                .iter()
                .find(|record| record.selector == selector)
        })
        .or_else(|| {
            SMS_REGIONAL_READ_REGISTRY
                .iter()
                .find(|record| record.selector == selector)
        })
        .ok_or(AuthorizationError::Blocked)?;
    build_static_io_read_authorization(record, IoAuthorizationBasis::SoftwareCompatibility, runtime)
}

/// Resolve the exact SMS1 software-compatibility INTACK contract. The
/// physical-hardware registry remains separate and empty; unknown profiles,
/// devices, modes, vector sources, or device effects do not receive a token.
pub fn resolve_software_compatibility_interrupt_acknowledge_authorization(
    selector: InterruptAcknowledgeAuthorizationSelector,
    runtime: IoCommitRuntimeIdentity,
) -> Result<InterruptAcknowledgeAuthorization, AuthorizationError> {
    if selector.device != SMS_PHYSICAL_IDENTITY_UNRESOLVED
        || selector.operation.0 != "sms1.vdp.interrupt-acknowledge"
        || !SMS_PROFILE_IDS.iter().any(|id| {
            selector.profile == sms_profile_identity(id)
                && selector.software_model == sms_software_model_identity(id)
        })
    {
        return Err(AuthorizationError::Blocked);
    }
    let record = SOFTWARE_COMPATIBILITY_INTERRUPT_ACK_REGISTRY
        .iter()
        .find(|record| record.selector == selector)
        .or_else(|| {
            SMS_REGIONAL_INTACK_REGISTRY
                .iter()
                .find(|record| record.selector == selector)
        })
        .ok_or(AuthorizationError::Blocked)?;
    if record.vector_disposition == InterruptAcknowledgeVectorDisposition::Unknown
        || record.effect_disposition == InterruptAcknowledgeEffectDisposition::Unknown
    {
        return Err(AuthorizationError::Blocked);
    }
    validate_evidence_identity(record.evidence)?;
    Ok(InterruptAcknowledgeAuthorization {
        record,
        basis: IoAuthorizationBasis::SoftwareCompatibility,
        runtime,
    })
}

pub fn resolve_io_read_authorization(
    selector: IoReadAuthorizationSelector,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoReadAuthorization, AuthorizationError> {
    validate_io_read_selector(selector)?;
    let (Some(hardware), Some(requirements)) = (
        selector.sms_hardware_profile,
        selector.hardware_requirements,
    ) else {
        return Err(AuthorizationError::Blocked);
    };
    validate_production_hardware_requirements(requirements)?;
    if !requirements.is_satisfied_by(hardware) {
        return Err(AuthorizationError::Blocked);
    }
    let record = PRODUCTION_READ_REGISTRY
        .iter()
        .find(|record| record.selector == selector)
        .ok_or(AuthorizationError::Blocked)?;
    build_static_io_read_authorization(record, IoAuthorizationBasis::PhysicalHardware, runtime)
}

fn validate_io_read_selector(
    selector: IoReadAuthorizationSelector,
) -> Result<(), AuthorizationError> {
    if selector.profile.id.is_empty()
        || selector.profile.revision == 0
        || selector.profile.contract_version == 0
        || selector.software_model.id.is_empty()
        || selector.software_model.revision == 0
        || selector.software_model.contract_revision == 0
        || selector.device.family.is_empty()
        || selector.device.revision == DeviceRevision::Unknown
        || matches!(selector.device.revision, DeviceRevision::Exact(0))
        || selector.operation.0.is_empty()
        || selector.port.mask == 0
        || selector.port.value & !selector.port.mask != 0
        || matches!(
            selector.hardware_requirements,
            Some(requirements) if !requirements.has_any_requirement()
        )
        || matches!(
            selector.contract.effect_disposition(),
            IoReadEffectDisposition::StatefulSample { effect } if effect.0.is_empty()
        )
    {
        return Err(AuthorizationError::InvalidSelector);
    }

    match selector.contract.drive_disposition() {
        IoReadDriveDisposition::FullByteDriven => Ok(()),
        IoReadDriveDisposition::SoftwareCompatibilityByte => Err(AuthorizationError::Blocked),
        IoReadDriveDisposition::PartialDriveUnresolved { driven_mask } => {
            if driven_mask == 0 || driven_mask == u8::MAX {
                Err(AuthorizationError::InvalidSelector)
            } else {
                Err(AuthorizationError::Blocked)
            }
        }
    }
}

fn build_static_io_read_authorization(
    record: &'static IoReadAuthorizationRecord,
    basis: IoAuthorizationBasis,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoReadAuthorization, AuthorizationError> {
    match basis {
        IoAuthorizationBasis::PhysicalHardware => validate_io_read_selector(record.selector)?,
        IoAuthorizationBasis::SoftwareCompatibility => {
            validate_software_compatibility_io_read_selector(record.selector)?
        }
    }
    validate_evidence_identity(record.evidence)?;
    Ok(IoReadAuthorization {
        record,
        basis,
        runtime,
    })
}

#[cfg(any(test, feature = "test-fixtures"))]
fn build_io_read_authorization(
    selector: IoReadAuthorizationSelector,
    evidence: EvidenceIdentity,
    basis: IoAuthorizationBasis,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoReadAuthorization, AuthorizationError> {
    match basis {
        IoAuthorizationBasis::PhysicalHardware => validate_io_read_selector(selector)?,
        IoAuthorizationBasis::SoftwareCompatibility => {
            validate_software_compatibility_io_read_selector(selector)?
        }
    }
    validate_evidence_identity(evidence)?;
    let record = Box::leak(Box::new(IoReadAuthorizationRecord { selector, evidence }));
    Ok(IoReadAuthorization {
        record,
        basis,
        runtime,
    })
}

fn validate_software_compatibility_selector(
    selector: IoCommitAuthorizationSelector,
) -> Result<(), AuthorizationError> {
    if selector.profile.id.is_empty()
        || selector.profile.revision == 0
        || selector.profile.contract_version == 0
        || selector.software_model.id.is_empty()
        || selector.software_model.revision == 0
        || selector.software_model.contract_revision == 0
        || selector.device.family != "sms-physical-identity-unresolved"
        || selector.device.revision != DeviceRevision::Unknown
        || selector.sms_hardware_profile.is_some()
        || selector.hardware_requirements.is_some()
        || selector.operation.0.is_empty()
        || selector.port.mask == 0
        || selector.port.value & !selector.port.mask != 0
        || selector.direction != IoDirection::Write
    {
        return Err(AuthorizationError::InvalidSelector);
    }
    Ok(())
}

fn validate_software_compatibility_io_read_selector(
    selector: IoReadAuthorizationSelector,
) -> Result<(), AuthorizationError> {
    if selector.profile.id.is_empty()
        || selector.profile.revision == 0
        || selector.profile.contract_version == 0
        || selector.software_model.id.is_empty()
        || selector.software_model.revision == 0
        || selector.software_model.contract_revision == 0
        || selector.device.family != "sms-physical-identity-unresolved"
        || selector.device.revision != DeviceRevision::Unknown
        || selector.sms_hardware_profile.is_some()
        || selector.hardware_requirements.is_some()
        || selector.operation.0.is_empty()
        || selector.port.mask == 0
        || selector.port.value & !selector.port.mask != 0
        || matches!(
            selector.contract.effect_disposition(),
            IoReadEffectDisposition::StatefulSample { effect } if effect.0.is_empty()
        )
        || !matches!(
            selector.contract.drive_disposition(),
            IoReadDriveDisposition::FullByteDriven
                | IoReadDriveDisposition::SoftwareCompatibilityByte
        )
    {
        return Err(AuthorizationError::InvalidSelector);
    }
    Ok(())
}

fn validate_selector(selector: IoCommitAuthorizationSelector) -> Result<(), AuthorizationError> {
    if selector.profile.id.is_empty()
        || selector.profile.revision == 0
        || selector.profile.contract_version == 0
        || selector.software_model.id.is_empty()
        || selector.software_model.revision == 0
        || selector.software_model.contract_revision == 0
        || selector.device.family.is_empty()
        || selector.device.revision == DeviceRevision::Unknown
        || matches!(selector.device.revision, DeviceRevision::Exact(0))
        || selector.operation.0.is_empty()
        || selector.port.mask == 0
        || selector.port.value & !selector.port.mask != 0
        || selector.direction != IoDirection::Write
    {
        return Err(AuthorizationError::InvalidSelector);
    }
    Ok(())
}

fn validate_evidence_identity(evidence: EvidenceIdentity) -> Result<(), AuthorizationError> {
    if evidence.review != EvidenceReviewDisposition::Accepted
        || evidence.digest.iter().all(|byte| *byte == 0)
        || evidence.source_locator.is_empty()
        || evidence.source_revision.is_empty()
    {
        return Err(AuthorizationError::EvidenceNotAccepted);
    }
    match evidence.class {
        EvidenceClass::Fact => {}
        EvidenceClass::Observation => {
            if evidence.observation_scenario.is_none_or(str::is_empty) {
                return Err(AuthorizationError::EvidenceNotAccepted);
            }
        }
        EvidenceClass::Hypothesis | EvidenceClass::Unknown => {
            return Err(AuthorizationError::EvidenceNotAccepted);
        }
    }
    Ok(())
}

fn build_static_authorization(
    record: &'static AuthorizationRecord,
    basis: IoAuthorizationBasis,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoCommitAuthorization, AuthorizationError> {
    match basis {
        IoAuthorizationBasis::PhysicalHardware => validate_selector(record.selector)?,
        IoAuthorizationBasis::SoftwareCompatibility => {
            validate_software_compatibility_selector(record.selector)?
        }
    }
    validate_evidence_identity(record.evidence)?;
    Ok(IoCommitAuthorization {
        record,
        basis,
        runtime,
    })
}

#[cfg(any(test, feature = "test-fixtures"))]
fn build_authorization(
    selector: IoCommitAuthorizationSelector,
    evidence: EvidenceIdentity,
    basis: IoAuthorizationBasis,
    boundary: CompatibilityBoundary,
    rendezvous: IoCommitRendezvous,
    runtime: IoCommitRuntimeIdentity,
) -> Result<IoCommitAuthorization, AuthorizationError> {
    match basis {
        IoAuthorizationBasis::PhysicalHardware => validate_selector(selector)?,
        IoAuthorizationBasis::SoftwareCompatibility => {
            validate_software_compatibility_selector(selector)?
        }
    }
    validate_evidence_identity(evidence)?;
    let record = Box::leak(Box::new(AuthorizationRecord {
        selector,
        evidence,
        boundary,
        rendezvous,
    }));
    Ok(IoCommitAuthorization {
        record,
        basis,
        runtime,
    })
}

/// Explicitly test-only evidence input. This type is absent unless the
/// test-fixtures feature is enabled by a development/test dependency.
#[cfg(any(test, feature = "test-fixtures"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestEvidence {
    pub digest: [u8; 32],
    pub class: EvidenceClass,
    pub source_locator: &'static str,
    pub source_revision: &'static str,
    pub observation_scenario: Option<&'static str>,
}
#[cfg(any(test, feature = "test-fixtures"))]
impl IoCommitAuthorization {
    /// Create a synthetic token for unit/integration tests only.
    /// Do not enable test-fixtures in production dependency graphs.
    pub fn test_fixture(
        selector: IoCommitAuthorizationSelector,
        evidence: TestEvidence,
        runtime: IoCommitRuntimeIdentity,
    ) -> Result<Self, AuthorizationError> {
        build_authorization(
            selector,
            EvidenceIdentity {
                digest: evidence.digest,
                class: evidence.class,
                review: EvidenceReviewDisposition::Accepted,
                source_locator: evidence.source_locator,
                source_revision: evidence.source_revision,
                observation_scenario: evidence.observation_scenario,
            },
            IoAuthorizationBasis::PhysicalHardware,
            CompatibilityBoundary::CompletedIoWriteOperation,
            IoCommitRendezvous::CpuBridgeCompletion,
            runtime,
        )
    }
}

#[cfg(any(test, feature = "test-fixtures"))]
impl IoReadAuthorization {
    /// Create a synthetic read token for tests only.
    /// Do not enable test-fixtures in production dependency graphs.
    pub fn test_fixture(
        selector: IoReadAuthorizationSelector,
        evidence: TestEvidence,
        runtime: IoCommitRuntimeIdentity,
    ) -> Result<Self, AuthorizationError> {
        build_io_read_authorization(
            selector,
            EvidenceIdentity {
                digest: evidence.digest,
                class: evidence.class,
                review: EvidenceReviewDisposition::Accepted,
                source_locator: evidence.source_locator,
                source_revision: evidence.source_revision,
                observation_scenario: evidence.observation_scenario,
            },
            IoAuthorizationBasis::PhysicalHardware,
            runtime,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selector() -> IoCommitAuthorizationSelector {
        IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-test-profile", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-vdp-test-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-test-double", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("vdp-control-write-fixture").unwrap(),
            PortMatch::new(0x00bf, 0xffff).unwrap(),
            IoDirection::Write,
        )
    }

    fn evidence(class: EvidenceClass, scenario: Option<&'static str>) -> EvidenceIdentity {
        EvidenceIdentity {
            digest: [0xA5; 32],
            class,
            review: EvidenceReviewDisposition::Accepted,
            source_locator: "test://fixture/evidence",
            source_revision: "fixture-rev-1",
            observation_scenario: scenario,
        }
    }

    #[test]
    fn test_fixture_constructor_uses_the_same_evidence_validation() {
        let token = IoCommitAuthorization::test_fixture(
            selector(),
            TestEvidence {
                digest: [0x5A; 32],
                class: EvidenceClass::Observation,
                source_locator: "test://fixture/api",
                source_revision: "fixture-api-rev-1",
                observation_scenario: Some("fixture-api-scenario"),
            },
            IoCommitRuntimeIdentity::new(9, 4).unwrap(),
        )
        .unwrap();

        assert!(token.authorizes_port_write(0x00bf));
        assert_eq!(
            token.evidence_review_disposition(),
            EvidenceReviewDisposition::Accepted
        );
        assert_eq!(token.owner_id(), 9);
        assert_eq!(token.generation(), 4);
        assert_eq!(token.software_model(), selector().software_model());
    }

    #[test]
    fn production_registry_is_fail_closed() {
        assert_eq!(
            resolve_io_commit_authorization(
                selector(),
                IoCommitRuntimeIdentity::new(1, 1).unwrap()
            ),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn unknown_revision_is_not_a_wildcard() {
        let mut request = selector();
        request.device =
            DeviceIdentity::new("sms-vdp-test-double", DeviceRevision::Unknown).unwrap();
        assert_eq!(
            resolve_io_commit_authorization(request, IoCommitRuntimeIdentity::new(1, 1).unwrap()),
            Err(AuthorizationError::InvalidSelector)
        );
    }

    #[test]
    fn malformed_port_mask_is_rejected_at_construction() {
        assert_eq!(PortMatch::new(0x0100, 0x00ff), None);
        assert_eq!(PortMatch::new(0x0000, 0x0000), None);
    }

    #[test]
    fn hypothesis_and_unknown_evidence_never_issue_a_token() {
        for class in [EvidenceClass::Hypothesis, EvidenceClass::Unknown] {
            assert_eq!(
                build_authorization(
                    selector(),
                    evidence(class, None),
                    IoAuthorizationBasis::PhysicalHardware,
                    CompatibilityBoundary::CompletedIoWriteOperation,
                    IoCommitRendezvous::CpuBridgeCompletion,
                    IoCommitRuntimeIdentity::new(1, 1).unwrap(),
                ),
                Err(AuthorizationError::EvidenceNotAccepted)
            );
        }
    }

    #[test]
    fn pending_or_rejected_review_never_issues_a_token() {
        for review in [
            EvidenceReviewDisposition::Pending,
            EvidenceReviewDisposition::Rejected,
        ] {
            let mut evidence = evidence(EvidenceClass::Fact, None);
            evidence.review = review;
            assert_eq!(
                build_authorization(
                    selector(),
                    evidence,
                    IoAuthorizationBasis::PhysicalHardware,
                    CompatibilityBoundary::CompletedIoWriteOperation,
                    IoCommitRendezvous::CpuBridgeCompletion,
                    IoCommitRuntimeIdentity::new(1, 1).unwrap(),
                ),
                Err(AuthorizationError::EvidenceNotAccepted)
            );
        }
    }

    #[test]
    fn observation_requires_a_named_scenario() {
        assert_eq!(
            build_authorization(
                selector(),
                evidence(EvidenceClass::Observation, None),
                IoAuthorizationBasis::PhysicalHardware,
                CompatibilityBoundary::CompletedIoWriteOperation,
                IoCommitRendezvous::CpuBridgeCompletion,
                IoCommitRuntimeIdentity::new(1, 1).unwrap(),
            ),
            Err(AuthorizationError::EvidenceNotAccepted)
        );
    }

    #[test]
    fn accepted_observation_is_bound_to_exact_selector_and_rendezvous() {
        let token = build_authorization(
            selector(),
            evidence(
                EvidenceClass::Observation,
                Some("single-control-byte-write"),
            ),
            IoAuthorizationBasis::PhysicalHardware,
            CompatibilityBoundary::CompletedIoWriteOperation,
            IoCommitRendezvous::CpuBridgeCompletion,
            IoCommitRuntimeIdentity::new(7, 2).unwrap(),
        )
        .unwrap();

        assert!(token.authorizes_port_write(0x00bf));
        assert!(!token.authorizes_port_write(0x00be));
        assert_eq!(token.profile().id(), "sms1-test-profile");
        assert_eq!(token.device().revision(), DeviceRevision::Exact(1));
        assert_eq!(token.evidence_class(), EvidenceClass::Observation);
        assert_eq!(
            token.compatibility_boundary(),
            CompatibilityBoundary::CompletedIoWriteOperation
        );
        assert_eq!(token.rendezvous(), IoCommitRendezvous::CpuBridgeCompletion);
        assert_eq!(token.owner_id(), 7);
    }

    #[test]
    fn zero_digest_and_missing_source_identity_are_rejected() {
        let mut invalid = evidence(EvidenceClass::Fact, None);
        invalid.digest = [0; 32];
        assert_eq!(
            build_authorization(
                selector(),
                invalid,
                IoAuthorizationBasis::PhysicalHardware,
                CompatibilityBoundary::CompletedIoWriteOperation,
                IoCommitRendezvous::CpuBridgeCompletion,
                IoCommitRuntimeIdentity::new(1, 1).unwrap(),
            ),
            Err(AuthorizationError::EvidenceNotAccepted)
        );

        let mut invalid = evidence(EvidenceClass::Fact, None);
        invalid.source_locator = "";
        assert_eq!(
            build_authorization(
                selector(),
                invalid,
                IoAuthorizationBasis::PhysicalHardware,
                CompatibilityBoundary::CompletedIoWriteOperation,
                IoCommitRendezvous::CpuBridgeCompletion,
                IoCommitRuntimeIdentity::new(1, 1).unwrap(),
            ),
            Err(AuthorizationError::EvidenceNotAccepted)
        );
    }

    fn read_selector() -> IoReadAuthorizationSelector {
        IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-read-test-profile", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-read-test-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-read-test-double", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("vdp-read-test-operation").unwrap(),
            PortMatch::new(0x00bf, 0xffff).unwrap(),
            IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                IoReadEffectDisposition::NoStateMutation,
                IoReadDriveDisposition::FullByteDriven,
            ),
        )
    }

    #[test]
    fn io_read_fixture_binds_exact_port_boundary_drive_and_runtime() {
        let token = IoReadAuthorization::test_fixture(
            read_selector(),
            TestEvidence {
                digest: [0x6B; 32],
                class: EvidenceClass::Observation,
                source_locator: "test://fixture/io-read",
                source_revision: "fixture-read-rev-1",
                observation_scenario: Some("single-byte-read"),
            },
            IoCommitRuntimeIdentity::new(12, 3).unwrap(),
        )
        .unwrap();

        assert!(token.authorizes_port_read(0x00bf));
        assert!(!token.authorizes_port_read(0x00be));
        assert_eq!(token.sample_boundary(), IoReadSampleBoundary::T3Inference);
        assert_eq!(
            token.effect_disposition(),
            IoReadEffectDisposition::NoStateMutation
        );
        assert_eq!(
            token.drive_disposition(),
            IoReadDriveDisposition::FullByteDriven
        );
        assert_eq!(token.owner_id(), 12);
        assert_eq!(token.generation(), 3);
        assert_eq!(token.evidence_class(), EvidenceClass::Observation);
        assert_eq!(
            token.evidence_review_disposition(),
            EvidenceReviewDisposition::Accepted
        );
    }

    #[test]
    fn production_read_registry_is_empty_and_fails_closed() {
        assert!(PRODUCTION_READ_REGISTRY.is_empty());
        let request = read_selector().with_sms_hardware_profile(
            hardware_profile(),
            HardwareIdentityRequirements::new([
                true, true, false, true, true, false, true, false, false,
            ]),
        );
        assert_eq!(
            resolve_io_read_authorization(request, IoCommitRuntimeIdentity::new(1, 1).unwrap()),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn sms1_status_read_uses_software_compatibility_byte_not_physical_drive() {
        let operation = IoOperationId::new("sms1.vdp.status-read").unwrap();
        let effect = IoReadEffectId::new("sms1.vdp.status-read").unwrap();
        let selector = IoReadAuthorizationSelector::new(
            SMS1_COMPATIBILITY_PROFILE,
            SMS1_COMPATIBILITY_MODEL,
            SMS_PHYSICAL_IDENTITY_UNRESOLVED,
            operation,
            SMS1_VDP_CONTROL_PORT,
            IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                IoReadEffectDisposition::StatefulSample { effect },
                IoReadDriveDisposition::SoftwareCompatibilityByte,
            ),
        );
        let token = resolve_software_compatibility_io_read_authorization(
            selector,
            IoCommitRuntimeIdentity::new(31, 4).unwrap(),
        )
        .unwrap();

        assert_eq!(token.basis(), IoAuthorizationBasis::SoftwareCompatibility);
        assert_eq!(
            token.drive_disposition(),
            IoReadDriveDisposition::SoftwareCompatibilityByte
        );
        assert!(token.authorizes_port_read(0x12BF));
        assert!(!token.authorizes_port_read(0x12BE));

        let physical_request = IoReadAuthorizationSelector::new(
            SMS1_COMPATIBILITY_PROFILE,
            SMS1_COMPATIBILITY_MODEL,
            DeviceIdentity::new("sms1-status-read-physical-test", DeviceRevision::Exact(1))
                .unwrap(),
            operation,
            SMS1_VDP_CONTROL_PORT,
            IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                IoReadEffectDisposition::StatefulSample { effect },
                IoReadDriveDisposition::SoftwareCompatibilityByte,
            ),
        )
        .with_sms_hardware_profile(
            hardware_profile(),
            HardwareIdentityRequirements::new([
                true, true, false, true, true, false, true, false, false,
            ]),
        );
        assert_eq!(
            validate_io_read_selector(physical_request),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn empty_hardware_requirements_are_invalid_for_read() {
        let request = read_selector().with_sms_hardware_profile(
            hardware_profile(),
            HardwareIdentityRequirements::new([false; 9]),
        );
        assert_eq!(
            validate_io_read_selector(request),
            Err(AuthorizationError::InvalidSelector)
        );
    }

    #[test]
    fn unresolved_partial_drive_cannot_issue_read_authorization() {
        let mut request = read_selector();
        request.contract.drive_disposition =
            IoReadDriveDisposition::PartialDriveUnresolved { driven_mask: 0xe0 };
        assert_eq!(
            validate_io_read_selector(request),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn malformed_partial_drive_masks_are_invalid() {
        for driven_mask in [0, u8::MAX] {
            let mut request = read_selector();
            request.contract.drive_disposition =
                IoReadDriveDisposition::PartialDriveUnresolved { driven_mask };
            assert_eq!(
                validate_io_read_selector(request),
                Err(AuthorizationError::InvalidSelector)
            );
        }
    }

    #[test]
    fn stateful_read_requires_a_named_effect() {
        assert!(IoReadEffectId::new("").is_none());
        let mut request = read_selector();
        request.contract.effect_disposition = IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId::new("status-read-ack-fixture").unwrap(),
        };
        assert_eq!(validate_io_read_selector(request), Ok(()));
        assert_eq!(
            request.effect_disposition(),
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("status-read-ack-fixture").unwrap()
            }
        );
    }

    #[test]
    fn unknown_read_device_revision_is_not_a_wildcard() {
        let mut request = read_selector();
        request.device =
            DeviceIdentity::new("sms-vdp-read-test-double", DeviceRevision::Unknown).unwrap();
        assert_eq!(
            validate_io_read_selector(request),
            Err(AuthorizationError::InvalidSelector)
        );
    }

    #[test]
    fn read_authorization_rejects_hypothesis_unknown_and_unreviewed_evidence() {
        for class in [EvidenceClass::Hypothesis, EvidenceClass::Unknown] {
            assert_eq!(
                build_io_read_authorization(
                    read_selector(),
                    evidence(class, None),
                    IoAuthorizationBasis::PhysicalHardware,
                    IoCommitRuntimeIdentity::new(1, 1).unwrap()
                ),
                Err(AuthorizationError::EvidenceNotAccepted)
            );
        }

        let mut pending = evidence(EvidenceClass::Fact, None);
        pending.review = EvidenceReviewDisposition::Pending;
        assert_eq!(
            build_io_read_authorization(
                read_selector(),
                pending,
                IoAuthorizationBasis::PhysicalHardware,
                IoCommitRuntimeIdentity::new(1, 1).unwrap()
            ),
            Err(AuthorizationError::EvidenceNotAccepted)
        );
    }

    #[test]
    fn read_observation_requires_a_named_scenario() {
        assert_eq!(
            build_io_read_authorization(
                read_selector(),
                evidence(EvidenceClass::Observation, None),
                IoAuthorizationBasis::PhysicalHardware,
                IoCommitRuntimeIdentity::new(1, 1).unwrap()
            ),
            Err(AuthorizationError::EvidenceNotAccepted)
        );
    }

    fn field(value: &'static str) -> HardwareFieldValue {
        HardwareFieldValue::known(
            value,
            HardwareFieldEvidence::new(
                EvidenceClass::Fact,
                EvidenceReviewDisposition::Accepted,
                "test://service-manual",
                "fixture-rev-1",
                None,
            )
            .unwrap(),
        )
        .unwrap()
    }

    fn hardware_profile() -> SmsHardwareProfileIdentity {
        SmsHardwareProfileIdentity::new(
            field("171-5534"),
            field("VA1"),
            HardwareFieldValue::unknown(),
            field("315-5216"),
            field("315-5124"),
            HardwareFieldValue::unknown(),
            field("Export/PAL"),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
        )
    }

    #[test]
    fn observation_field_evidence_requires_nonempty_scenario() {
        assert!(
            HardwareFieldEvidence::new(
                EvidenceClass::Observation,
                EvidenceReviewDisposition::Accepted,
                "test://observation",
                "rev-1",
                None,
            )
            .is_none()
        );
        assert!(
            HardwareFieldEvidence::new(
                EvidenceClass::Observation,
                EvidenceReviewDisposition::Accepted,
                "test://observation",
                "rev-1",
                Some(""),
            )
            .is_none()
        );
        assert!(
            HardwareFieldEvidence::new(
                EvidenceClass::Observation,
                EvidenceReviewDisposition::Accepted,
                "test://observation",
                "rev-1",
                Some("n02-fixture"),
            )
            .is_some()
        );
    }

    #[test]
    fn operation_requirements_are_field_specific_and_unknown_fails_closed() {
        let requirements = HardwareIdentityRequirements::new([
            true, true, false, true, true, false, true, false, false,
        ]);
        assert!(requirements.is_satisfied_by(hardware_profile()));

        let incomplete = SmsHardwareProfileIdentity::new(
            field("171-5534"),
            field("VA1"),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            field("315-5124"),
            HardwareFieldValue::unknown(),
            field("Export/PAL"),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
        );
        assert!(!requirements.is_satisfied_by(incomplete));
    }

    #[test]
    fn production_sms_io_requires_all_nine_hardware_identity_dimensions() {
        let all_nine = HardwareIdentityRequirements::new([true; 9]);
        let proposed_seven = HardwareIdentityRequirements::new([
            true, true, true, true, true, true, true, false, false,
        ]);

        assert!(all_nine.requires_all_dimensions());
        assert!(!proposed_seven.requires_all_dimensions());
        assert_eq!(validate_production_hardware_requirements(all_nine), Ok(()));
        assert_eq!(
            validate_production_hardware_requirements(proposed_seven),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn part_numbers_and_board_revision_are_distinct_exact_values() {
        let profile = hardware_profile();
        assert_eq!(profile.board_part_number().value(), Some("171-5534"));
        assert_eq!(profile.board_revision().value(), Some("VA1"));
        assert_eq!(profile.io_asic_part_number().value(), Some("315-5216"));
        assert_eq!(profile.vdp_part_number().value(), Some("315-5124"));

        let alternate_asic = SmsHardwareProfileIdentity::new(
            field("171-5534"),
            field("VA1"),
            HardwareFieldValue::unknown(),
            field("315-5204"),
            field("315-5124"),
            HardwareFieldValue::unknown(),
            field("Export/PAL"),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
        );
        assert_ne!(profile, alternate_asic);
    }

    #[test]
    fn silicon_revision_is_independent_and_unknown_is_not_inferred() {
        let profile = hardware_profile();
        assert_eq!(profile.silicon_revision().value(), None);
        let requires_silicon = HardwareIdentityRequirements::new([
            false, false, true, false, false, false, false, false, false,
        ]);
        assert!(!requires_silicon.is_satisfied_by(profile));
    }

    #[test]
    fn hypothesis_unknown_or_unreviewed_field_evidence_cannot_satisfy_requirement() {
        let hypothesis = HardwareFieldValue::known(
            "315-5124",
            HardwareFieldEvidence::new(
                EvidenceClass::Hypothesis,
                EvidenceReviewDisposition::Accepted,
                "test://hypothesis",
                "rev-1",
                None,
            )
            .unwrap(),
        )
        .unwrap();
        let profile = SmsHardwareProfileIdentity::new(
            field("171-5534"),
            field("VA1"),
            HardwareFieldValue::unknown(),
            field("315-5216"),
            hypothesis,
            HardwareFieldValue::unknown(),
            field("Export/PAL"),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
        );
        let requirements = HardwareIdentityRequirements::new([
            false, false, false, false, true, false, false, false, false,
        ]);
        assert!(!requirements.is_satisfied_by(profile));
    }

    #[test]
    fn selector_without_structured_identity_remains_blocked() {
        assert_eq!(
            resolve_io_commit_authorization(
                selector(),
                IoCommitRuntimeIdentity::new(1, 1).unwrap()
            ),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn structured_identity_is_preserved_in_selector_but_empty_registry_still_blocks() {
        let request = selector().with_sms_hardware_profile(
            hardware_profile(),
            HardwareIdentityRequirements::new([
                true, true, false, true, true, false, true, false, false,
            ]),
        );
        assert_eq!(request.sms_hardware_profile(), Some(hardware_profile()));
        assert_eq!(
            resolve_io_commit_authorization(request, IoCommitRuntimeIdentity::new(1, 1).unwrap()),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn software_compatibility_vdp_write_authorization_keeps_physical_identity_unknown() {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.data-write").unwrap(),
            PortMatch::new(0x0080, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let authorization =
            resolve_software_compatibility_io_commit_authorization(selector, runtime).unwrap();

        assert_eq!(
            authorization.evidence_digest(),
            [
                18, 3, 243, 68, 53, 94, 174, 2, 137, 36, 127, 101, 242, 204, 72, 104, 133, 219,
                206, 67, 224, 235, 26, 75, 247, 163, 212, 103, 8, 178, 117, 43,
            ]
        );
        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(authorization.sms_hardware_profile(), None);
        assert_eq!(authorization.hardware_requirements(), None);
        assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
        assert!(authorization.authorizes_port_write(0x12BE));
        assert!(authorization.authorizes_port_write(0x1280));
        assert!(authorization.authorizes_port_write(0x12BC));
        assert!(!authorization.authorizes_port_write(0x12BF));
        assert_eq!(
            resolve_io_commit_authorization(selector, runtime).unwrap_err(),
            AuthorizationError::InvalidSelector
        );
    }

    #[test]
    fn software_compatibility_high_port_no_effect_write_is_exact_and_profile_scoped() {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.io.high-port-write-no-effect").unwrap(),
            PortMatch::new(0x00C0, 0x00E0).unwrap(),
            IoDirection::Write,
        );
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let authorization =
            resolve_software_compatibility_io_commit_authorization(selector, runtime).unwrap();

        assert_eq!(
            authorization.evidence_digest(),
            [
                81, 178, 191, 185, 39, 135, 109, 198, 64, 119, 209, 183, 118, 10, 214, 183, 136,
                102, 71, 227, 19, 172, 210, 236, 237, 87, 158, 119, 113, 31, 153, 100,
            ]
        );
        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(authorization.sms_hardware_profile(), None);
        assert_eq!(authorization.hardware_requirements(), None);
        assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
        assert!(authorization.authorizes_port_write(0x00C0));
        assert!(authorization.authorizes_port_write(0x12DF));
        assert!(!authorization.authorizes_port_write(0x00E0));
        assert!(!authorization.authorizes_port_write(0x00F0));
    }

    #[test]
    fn ym2413_software_io_is_admitted_for_all_seven_sms_profiles_only() {
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let profiles = [
            "sms1-ntsc-japan",
            "sms1-ntsc-export",
            "sms1-pal-europe",
            "sms1-pal-m-brazil",
            "sms2-ntsc-export",
            "sms2-pal-europe",
            "sms2-pal-m-brazil",
        ];
        let operations = [
            ("sms1.fm.ym2413-address-write", 0x00F0),
            ("sms1.fm.ym2413-data-write", 0x00F1),
            ("sms1.fm.audio-control-write", 0x00F2),
        ];

        for profile_id in profiles {
            let profile = ProfileIdentity::new(profile_id, 1, 1).unwrap();
            let model = SoftwareDeviceModelIdentity::new(profile_id, 1, 1).unwrap();
            let device =
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap();

            for (operation, port) in operations {
                let selector = IoCommitAuthorizationSelector::new(
                    profile,
                    model,
                    device,
                    IoOperationId::new(operation).unwrap(),
                    PortMatch::new(port, 0x00FF).unwrap(),
                    IoDirection::Write,
                );
                let authorization =
                    resolve_software_compatibility_io_commit_authorization(selector, runtime)
                        .unwrap();
                assert_eq!(authorization.profile(), profile);
                assert_eq!(authorization.software_model(), model);
                assert_eq!(
                    authorization.basis(),
                    IoAuthorizationBasis::SoftwareCompatibility
                );
                assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
                assert!(authorization.authorizes_port_write(port));
            }

            let read_selector = IoReadAuthorizationSelector::new(
                profile,
                model,
                device,
                IoOperationId::new("sms1.fm.audio-control-read").unwrap(),
                PortMatch::new(0x00F2, 0x00FF).unwrap(),
                IoReadOperationContract::new(
                    IoReadSampleBoundary::T3Inference,
                    IoReadEffectDisposition::NoStateMutation,
                    IoReadDriveDisposition::FullByteDriven,
                ),
            );
            let read = resolve_software_compatibility_io_read_authorization(read_selector, runtime)
                .unwrap();
            assert_eq!(read.profile(), profile);
            assert_eq!(read.software_model(), model);
            assert_eq!(read.basis(), IoAuthorizationBasis::SoftwareCompatibility);
            assert_eq!(read.device().revision(), DeviceRevision::Unknown);
            assert!(read.authorizes_port_read(0x00F2));
        }

        let unknown = ProfileIdentity::new("sms-unknown-region", 1, 1).unwrap();
        let unknown_model = SoftwareDeviceModelIdentity::new("sms-unknown-region", 1, 1).unwrap();
        let unknown_selector = IoCommitAuthorizationSelector::new(
            unknown,
            unknown_model,
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.fm.audio-control-write").unwrap(),
            PortMatch::new(0x00F2, 0x00FF).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(unknown_selector, runtime),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn ordinary_sms_io_is_admitted_for_all_seven_profiles_and_fail_closed_elsewhere() {
        let runtime = IoCommitRuntimeIdentity::new(23, 5).unwrap();
        let profiles = [
            "sms1-ntsc-japan",
            "sms1-ntsc-export",
            "sms1-pal-europe",
            "sms1-pal-m-brazil",
            "sms2-ntsc-export",
            "sms2-pal-europe",
            "sms2-pal-m-brazil",
        ];

        // (operation, port value, mask, evidence class check via resolution success)
        let writes: [(&str, u16, u16); 9] = [
            ("sms1.psg.data-write", 0x0040, 0x00C0),
            ("sms1.io.high-port-write-no-effect", 0x00C0, 0x00E0),
            ("sms1.vdp.data-write", 0x0080, 0x00C1),
            ("sms1.vdp.control-write", 0x0081, 0x00C1),
            ("sms1.memory-control.ram-and-io-enable", 0x0000, 0x00C1),
            ("sms1.controller.port-control-write", 0x0001, 0x00C1),
            (
                "sms1.fm.port-write-no-effect-without-ym2413",
                0x00F0,
                0x00FF,
            ),
            (
                "sms1.fm.port-write-no-effect-without-ym2413",
                0x00F1,
                0x00FF,
            ),
            (
                "sms1.fm.port-write-no-effect-without-ym2413",
                0x00F2,
                0x00FF,
            ),
        ];

        for profile_id in profiles {
            let profile = ProfileIdentity::new(profile_id, 1, 1).unwrap();
            let model = SoftwareDeviceModelIdentity::new(profile_id, 1, 1).unwrap();
            let device =
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap();

            for (operation, value, mask) in writes {
                let selector = IoCommitAuthorizationSelector::new(
                    profile,
                    model,
                    device,
                    IoOperationId::new(operation).unwrap(),
                    PortMatch::new(value, mask).unwrap(),
                    IoDirection::Write,
                );
                let authorization =
                    resolve_software_compatibility_io_commit_authorization(selector, runtime)
                        .unwrap_or_else(|error| {
                            panic!("{profile_id} write {operation} must be admitted: {error:?}")
                        });
                assert_eq!(authorization.profile(), profile);
                assert_eq!(authorization.software_model(), model);
                assert_eq!(
                    authorization.basis(),
                    IoAuthorizationBasis::SoftwareCompatibility
                );
            }

            // Mirrored ports must be authorized by the same decode windows.
            let vdp_data = IoCommitAuthorizationSelector::new(
                profile,
                model,
                device,
                IoOperationId::new("sms1.vdp.data-write").unwrap(),
                PortMatch::new(0x0080, 0x00C1).unwrap(),
                IoDirection::Write,
            );
            let auth =
                resolve_software_compatibility_io_commit_authorization(vdp_data, runtime).unwrap();
            assert!(auth.authorizes_port_write(0x50BF ^ 0x01)); // $BE mirror
            assert!(!auth.authorizes_port_write(0x50BF)); // $BF is control, not data

            // Reads: (operation, value, mask, stateful?)
            let reads: [(&str, u16, u16, bool); 6] = [
                ("sms1.vdp.status-read", 0x0081, 0x00C1, true),
                ("sms1.vdp.data-read", 0x0080, 0x00C1, true),
                ("sms1.vdp.v-counter-read", 0x0040, 0x00C1, false),
                ("sms1.vdp.h-counter-read", 0x0041, 0x00C1, false),
                ("sms1.controller.port-a-read", 0x00C0, 0x00C1, false),
                ("sms1.controller.port-b-read", 0x00C1, 0x00C1, false),
            ];
            for (operation, value, mask, stateful) in reads {
                let effect = if stateful {
                    IoReadEffectDisposition::StatefulSample {
                        effect: IoReadEffectId::new(operation).unwrap(),
                    }
                } else {
                    IoReadEffectDisposition::NoStateMutation
                };
                let drive = if operation == "sms1.vdp.status-read" {
                    IoReadDriveDisposition::SoftwareCompatibilityByte
                } else {
                    IoReadDriveDisposition::FullByteDriven
                };
                let selector = IoReadAuthorizationSelector::new(
                    profile,
                    model,
                    device,
                    IoOperationId::new(operation).unwrap(),
                    PortMatch::new(value, mask).unwrap(),
                    IoReadOperationContract::new(IoReadSampleBoundary::T3Inference, effect, drive),
                );
                let authorization =
                    resolve_software_compatibility_io_read_authorization(selector, runtime)
                        .unwrap_or_else(|error| {
                            panic!("{profile_id} read {operation} must be admitted: {error:?}")
                        });
                assert_eq!(authorization.profile(), profile);
                assert_eq!(authorization.software_model(), model);
            }

            // INTACK (IM1 ignored vector) for every admitted profile.
            let intack = InterruptAcknowledgeAuthorizationSelector::new(
                profile,
                model,
                device,
                IoOperationId::new("sms1.vdp.interrupt-acknowledge").unwrap(),
            );
            let token =
                resolve_software_compatibility_interrupt_acknowledge_authorization(intack, runtime)
                    .unwrap_or_else(|error| {
                        panic!("{profile_id} INTACK must be admitted: {error:?}")
                    });
            assert!(token.authorizes_mode(1));
        }

        // Fail-closed: unknown profile must be blocked for ordinary operations.
        let unknown = ProfileIdentity::new("sms-unknown-region", 1, 1).unwrap();
        let unknown_model = SoftwareDeviceModelIdentity::new("sms-unknown-region", 1, 1).unwrap();
        let device =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap();
        for (operation, value, mask) in writes {
            let selector = IoCommitAuthorizationSelector::new(
                unknown,
                unknown_model,
                device,
                IoOperationId::new(operation).unwrap(),
                PortMatch::new(value, mask).unwrap(),
                IoDirection::Write,
            );
            assert_eq!(
                resolve_software_compatibility_io_commit_authorization(selector, runtime),
                Err(AuthorizationError::Blocked),
                "unknown profile must fail closed for {operation}"
            );
        }
        // Cross-profile mismatch (profile of one region, model of another) fails closed.
        let mismatched = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-pal-europe", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            device,
            IoOperationId::new("sms1.vdp.data-write").unwrap(),
            PortMatch::new(0x0080, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(mismatched, runtime),
            Err(AuthorizationError::Blocked)
        );
        // Wrong port window fails closed.
        let wrong_port = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-pal-europe", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-pal-europe", 1, 1).unwrap(),
            device,
            IoOperationId::new("sms1.vdp.data-write").unwrap(),
            PortMatch::new(0x0081, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(wrong_port, runtime),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn sdsc_debug_console_writes_are_admitted_for_all_seven_profiles_and_fail_closed_elsewhere() {
        let runtime = IoCommitRuntimeIdentity::new(31, 7).unwrap();
        let profiles = [
            "sms1-ntsc-japan",
            "sms1-ntsc-export",
            "sms1-pal-europe",
            "sms1-pal-m-brazil",
            "sms2-ntsc-export",
            "sms2-pal-europe",
            "sms2-pal-m-brazil",
        ];
        let operations: [(&str, u16); 2] = [
            ("sms1.sdsc.control-write", 0x00FC),
            ("sms1.sdsc.data-write", 0x00FD),
        ];
        for profile_id in profiles {
            let profile = ProfileIdentity::new(profile_id, 1, 1).unwrap();
            let model = SoftwareDeviceModelIdentity::new(profile_id, 1, 1).unwrap();
            let device =
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap();
            for (operation, port) in operations {
                let selector = IoCommitAuthorizationSelector::new(
                    profile,
                    model,
                    device,
                    IoOperationId::new(operation).unwrap(),
                    PortMatch::new(port, 0x00FF).unwrap(),
                    IoDirection::Write,
                );
                let authorization =
                    resolve_software_compatibility_io_commit_authorization(selector, runtime)
                        .unwrap_or_else(|error| {
                            panic!("{profile_id} {operation} must be admitted: {error:?}")
                        });
                assert_eq!(authorization.profile(), profile);
                assert_eq!(authorization.software_model(), model);
                assert_eq!(
                    authorization.basis(),
                    IoAuthorizationBasis::SoftwareCompatibility
                );
                assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
                assert_eq!(
                    authorization.evidence_digest(),
                    SMS_SDSC_DEBUG_CONSOLE_EVIDENCE.digest
                );
                // Any high-byte mirror, including the reported $02FC.
                assert!(authorization.authorizes_port_write(port));
                assert!(authorization.authorizes_port_write(0x0200 | port));
                assert!(authorization.authorizes_port_write(0xAB00 | port));
                // Neighbouring ports and the sibling SDSC port stay closed.
                let sibling = if port == 0x00FC { 0x00FD } else { 0x00FC };
                assert!(!authorization.authorizes_port_write(sibling));
                assert!(!authorization.authorizes_port_write(0x00FB));
                assert!(!authorization.authorizes_port_write(0x00FE));
            }
            // SDSC ports are write-only: a read selector must fail closed.
            let read_selector = IoReadAuthorizationSelector::new(
                profile,
                model,
                device,
                IoOperationId::new("sms1.sdsc.data-write").unwrap(),
                PortMatch::new(0x00FD, 0x00FF).unwrap(),
                IoReadOperationContract::new(
                    IoReadSampleBoundary::T3Inference,
                    IoReadEffectDisposition::NoStateMutation,
                    IoReadDriveDisposition::FullByteDriven,
                ),
            );
            assert_eq!(
                resolve_software_compatibility_io_read_authorization(read_selector, runtime),
                Err(AuthorizationError::Blocked),
                "{profile_id}: SDSC read must fail closed"
            );
        }
        // Unknown profile and cross-profile mismatch fail closed.
        let unknown = ProfileIdentity::new("sms-unknown-region", 1, 1).unwrap();
        let unknown_model = SoftwareDeviceModelIdentity::new("sms-unknown-region", 1, 1).unwrap();
        let device =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap();
        for (operation, port) in operations {
            let selector = IoCommitAuthorizationSelector::new(
                unknown,
                unknown_model,
                device,
                IoOperationId::new(operation).unwrap(),
                PortMatch::new(port, 0x00FF).unwrap(),
                IoDirection::Write,
            );
            assert_eq!(
                resolve_software_compatibility_io_commit_authorization(selector, runtime),
                Err(AuthorizationError::Blocked),
                "unknown profile must fail closed for {operation}"
            );
        }
        let mismatched = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms2-pal-europe", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            device,
            IoOperationId::new("sms1.sdsc.control-write").unwrap(),
            PortMatch::new(0x00FC, 0x00FF).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(mismatched, runtime),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn low_port_read_window_is_admitted_per_console_model_and_fail_closed_elsewhere() {
        let runtime = IoCommitRuntimeIdentity::new(37, 7).unwrap();
        let device =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap();
        // (profile, admitted operation): SMS1 profiles sample the open-bus
        // byte, SMS2 profiles sample $FF. See SMS_IO_LOW_PORT_READ_EVIDENCE.
        let admitted: [(&str, &str, &str); 7] = [
            (
                "sms1-ntsc-japan",
                "sms1.io.low-port-read-open-bus",
                "sms1.io.low-port-read-ff",
            ),
            (
                "sms1-ntsc-export",
                "sms1.io.low-port-read-open-bus",
                "sms1.io.low-port-read-ff",
            ),
            (
                "sms1-pal-europe",
                "sms1.io.low-port-read-open-bus",
                "sms1.io.low-port-read-ff",
            ),
            (
                "sms1-pal-m-brazil",
                "sms1.io.low-port-read-open-bus",
                "sms1.io.low-port-read-ff",
            ),
            (
                "sms2-ntsc-export",
                "sms1.io.low-port-read-ff",
                "sms1.io.low-port-read-open-bus",
            ),
            (
                "sms2-pal-europe",
                "sms1.io.low-port-read-ff",
                "sms1.io.low-port-read-open-bus",
            ),
            (
                "sms2-pal-m-brazil",
                "sms1.io.low-port-read-ff",
                "sms1.io.low-port-read-open-bus",
            ),
        ];
        let selector_for = |profile_id: &'static str, operation: &'static str| {
            IoReadAuthorizationSelector::new(
                ProfileIdentity::new(profile_id, 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new(profile_id, 1, 1).unwrap(),
                device,
                IoOperationId::new(operation).unwrap(),
                PortMatch::new(0x0000, 0x00C0).unwrap(),
                IoReadOperationContract::new(
                    IoReadSampleBoundary::T3Inference,
                    IoReadEffectDisposition::NoStateMutation,
                    IoReadDriveDisposition::FullByteDriven,
                ),
            )
        };
        for (profile_id, admitted_op, sibling_op) in admitted {
            let authorization = resolve_software_compatibility_io_read_authorization(
                selector_for(profile_id, admitted_op),
                runtime,
            )
            .unwrap_or_else(|error| {
                panic!("{profile_id} {admitted_op} must be admitted: {error:?}")
            });
            assert_eq!(
                authorization.basis(),
                IoAuthorizationBasis::SoftwareCompatibility
            );
            assert_eq!(
                authorization.evidence_digest(),
                SMS_IO_LOW_PORT_READ_EVIDENCE.digest
            );
            // Any low-byte mirror in $00-$3F, any high byte.
            for port in [0x0000_u16, 0x0001, 0x002A, 0x003F, 0xAB00, 0xAB3F, 0xFF00] {
                assert!(
                    authorization.authorizes_port_read(port),
                    "{profile_id} {admitted_op} must authorize read {port:#06X}"
                );
            }
            // The neighbouring windows keep their own decodes.
            for port in [0x0040_u16, 0x0080, 0x00BF, 0x00C0, 0x00DC] {
                assert!(
                    !authorization.authorizes_port_read(port),
                    "{profile_id} {admitted_op} must not authorize read {port:#06X}"
                );
            }
            // The other console model's operation stays closed for this profile.
            assert_eq!(
                resolve_software_compatibility_io_read_authorization(
                    selector_for(profile_id, sibling_op),
                    runtime
                ),
                Err(AuthorizationError::Blocked),
                "{profile_id}: {sibling_op} must fail closed"
            );
        }
        // Unknown profile, profile/model mismatch and wrong port mask fail closed.
        assert_eq!(
            resolve_software_compatibility_io_read_authorization(
                selector_for("sms-unknown-region", "sms1.io.low-port-read-open-bus"),
                runtime
            ),
            Err(AuthorizationError::Blocked)
        );
        let mismatched = IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms2-pal-europe", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            device,
            IoOperationId::new("sms1.io.low-port-read-open-bus").unwrap(),
            PortMatch::new(0x0000, 0x00C0).unwrap(),
            IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                IoReadEffectDisposition::NoStateMutation,
                IoReadDriveDisposition::FullByteDriven,
            ),
        );
        assert_eq!(
            resolve_software_compatibility_io_read_authorization(mismatched, runtime),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn software_compatibility_fm_ports_are_admitted_only_as_no_effect_without_ym2413() {
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        for port in [0x00F0_u16, 0x00F1, 0x00F2] {
            let selector = IoCommitAuthorizationSelector::new(
                ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap(),
                IoOperationId::new("sms1.fm.port-write-no-effect-without-ym2413").unwrap(),
                PortMatch::new(port, 0x00FF).unwrap(),
                IoDirection::Write,
            );
            let authorization =
                resolve_software_compatibility_io_commit_authorization(selector, runtime).unwrap();
            assert!(authorization.authorizes_port_write(port));
            assert!(authorization.authorizes_port_write(0x1200 | port));
            assert_eq!(
                authorization.basis(),
                IoAuthorizationBasis::SoftwareCompatibility
            );
            assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
        }
        for port in [0x00EF_u16, 0x00F3] {
            let selector = IoCommitAuthorizationSelector::new(
                ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap(),
                IoOperationId::new("sms1.fm.port-write-no-effect-without-ym2413").unwrap(),
                PortMatch::new(port, 0x00FF).unwrap(),
                IoDirection::Write,
            );
            assert_eq!(
                resolve_software_compatibility_io_commit_authorization(selector, runtime),
                Err(AuthorizationError::Blocked)
            );
        }
    }

    #[test]
    fn software_compatibility_ram_and_io_control_covers_even_mirrors_and_keeps_identity_unknown() {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.memory-control.ram-and-io-enable").unwrap(),
            PortMatch::new(0x0000, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let authorization =
            resolve_software_compatibility_io_commit_authorization(selector, runtime).unwrap();

        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(authorization.sms_hardware_profile(), None);
        assert_eq!(authorization.hardware_requirements(), None);
        assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
        assert!(authorization.authorizes_port_write(0xA13E));
        assert!(authorization.authorizes_port_write(0xA100));
        assert!(!authorization.authorizes_port_write(0xA13F));

        let wrong_port = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.memory-control.ram-and-io-enable").unwrap(),
            PortMatch::new(0x0001, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(wrong_port, runtime),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn software_compatibility_controller_port_control_write_covers_odd_mirrors() {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.controller.port-control-write").unwrap(),
            PortMatch::new(0x0001, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let authorization =
            resolve_software_compatibility_io_commit_authorization(selector, runtime).unwrap();

        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert!(authorization.authorizes_port_write(0x003F));
        assert!(authorization.authorizes_port_write(0xA101));
        assert!(!authorization.authorizes_port_write(0x003E));
    }

    #[test]
    fn software_compatibility_psg_write_authorization_covers_only_a7_a6_window() {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.psg.data-write").unwrap(),
            PortMatch::new(0x0040, 0x00C0).unwrap(),
            IoDirection::Write,
        );
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let authorization =
            resolve_software_compatibility_io_commit_authorization(selector, runtime).unwrap();

        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(
            authorization.evidence_digest(),
            [
                32, 8, 133, 144, 216, 4, 174, 88, 209, 196, 155, 145, 205, 206, 237, 84, 135, 197,
                21, 179, 184, 64, 251, 120, 234, 204, 162, 230, 93, 132, 176, 223,
            ]
        );
        assert_eq!(authorization.sms_hardware_profile(), None);
        assert_eq!(authorization.hardware_requirements(), None);
        assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
        for port in [0x0040, 0x007E, 0x007F, 0x1240, 0xAB7F] {
            assert!(
                authorization.authorizes_port_write(port),
                "port={port:#06X}"
            );
        }
        for port in [0x003F, 0x0080, 0x00BE, 0x00BF, 0x00DC] {
            assert!(
                !authorization.authorizes_port_write(port),
                "port={port:#06X}"
            );
        }

        let wrong_window = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.psg.data-write").unwrap(),
            PortMatch::new(0x007F, 0x00FF).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(wrong_window, runtime),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn software_compatibility_registry_rejects_unadmitted_vdp_write_operations() {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.status-write").unwrap(),
            PortMatch::new(0x0081, 0x00C1).unwrap(),
            IoDirection::Write,
        );
        assert_eq!(
            resolve_software_compatibility_io_commit_authorization(
                selector,
                IoCommitRuntimeIdentity::new(17, 3).unwrap(),
            )
            .unwrap_err(),
            AuthorizationError::Blocked
        );
    }

    #[test]
    fn software_compatibility_vdp_data_read_is_full_byte_and_stateful() {
        let contract = IoReadOperationContract::new(
            IoReadSampleBoundary::T3Inference,
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("sms1.vdp.data-read").unwrap(),
            },
            IoReadDriveDisposition::FullByteDriven,
        );
        let selector = IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.data-read").unwrap(),
            PortMatch::new(0x0080, 0x00C1).unwrap(),
            contract,
        );
        let authorization = resolve_software_compatibility_io_read_authorization(
            selector,
            IoCommitRuntimeIdentity::new(17, 3).unwrap(),
        )
        .unwrap();

        assert_eq!(
            authorization.evidence_digest(),
            [
                18, 3, 243, 68, 53, 94, 174, 2, 137, 36, 127, 101, 242, 204, 72, 104, 133, 219,
                206, 67, 224, 235, 26, 75, 247, 163, 212, 103, 8, 178, 117, 43,
            ]
        );
        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(
            authorization.drive_disposition(),
            IoReadDriveDisposition::FullByteDriven
        );
        assert_eq!(
            authorization.effect_disposition(),
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("sms1.vdp.data-read").unwrap()
            }
        );
        assert!(authorization.authorizes_port_read(0xAABE));
        assert!(authorization.authorizes_port_read(0xA880));
        assert!(authorization.authorizes_port_read(0xA8BC));
        assert!(!authorization.authorizes_port_read(0xA8BF));
    }

    #[test]
    fn software_compatibility_v_counter_read_is_full_byte_and_mirror_decoded() {
        let contract = IoReadOperationContract::new(
            IoReadSampleBoundary::T3Inference,
            IoReadEffectDisposition::NoStateMutation,
            IoReadDriveDisposition::FullByteDriven,
        );
        let selector = IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.v-counter-read").unwrap(),
            PortMatch::new(0x0040, 0x00C1).unwrap(),
            contract,
        );
        let authorization = resolve_software_compatibility_io_read_authorization(
            selector,
            IoCommitRuntimeIdentity::new(17, 3).unwrap(),
        )
        .unwrap();

        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(
            authorization.sample_boundary(),
            IoReadSampleBoundary::T3Inference
        );
        assert_eq!(
            authorization.effect_disposition(),
            IoReadEffectDisposition::NoStateMutation
        );
        assert_eq!(
            authorization.drive_disposition(),
            IoReadDriveDisposition::FullByteDriven
        );
        for mirror in [0x0040, 0x007E, 0xA040, 0xA07E] {
            assert!(authorization.authorizes_port_read(mirror));
        }
        for not_vcounter in [0x0041, 0x007F, 0x0080, 0x00C0] {
            assert!(!authorization.authorizes_port_read(not_vcounter));
        }
    }

    #[test]
    fn software_compatibility_controller_reads_are_full_byte_and_non_mutating() {
        for (operation, port, mirror) in [
            ("sms1.controller.port-a-read", 0x00C0, 0x00FE),
            ("sms1.controller.port-b-read", 0x00C1, 0x00FF),
        ] {
            let contract = IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                IoReadEffectDisposition::NoStateMutation,
                IoReadDriveDisposition::FullByteDriven,
            );
            let selector = IoReadAuthorizationSelector::new(
                ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                    .unwrap(),
                IoOperationId::new(operation).unwrap(),
                PortMatch::new(port, 0x00C1).unwrap(),
                contract,
            );
            let authorization = resolve_software_compatibility_io_read_authorization(
                selector,
                IoCommitRuntimeIdentity::new(17, 3).unwrap(),
            )
            .unwrap();
            assert_eq!(
                authorization.basis(),
                IoAuthorizationBasis::SoftwareCompatibility
            );
            assert_eq!(
                authorization.effect_disposition(),
                IoReadEffectDisposition::NoStateMutation
            );
            assert_eq!(
                authorization.drive_disposition(),
                IoReadDriveDisposition::FullByteDriven
            );
            assert!(authorization.authorizes_port_read(mirror));
        }
    }

    #[test]
    fn software_compatibility_registry_does_not_admit_vdp_status_reads() {
        let contract = IoReadOperationContract::new(
            IoReadSampleBoundary::T3Inference,
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("sms1.vdp.status-read").unwrap(),
            },
            IoReadDriveDisposition::FullByteDriven,
        );
        let selector = IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.status-read").unwrap(),
            PortMatch::new(0x0081, 0x00C1).unwrap(),
            contract,
        );
        assert_eq!(
            resolve_software_compatibility_io_read_authorization(
                selector,
                IoCommitRuntimeIdentity::new(17, 3).unwrap(),
            )
            .unwrap_err(),
            AuthorizationError::Blocked
        );
    }
    #[test]
    fn software_compatibility_intack_is_im1_and_has_no_vdp_device_effect() {
        let selector = InterruptAcknowledgeAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.interrupt-acknowledge").unwrap(),
        );
        let runtime = IoCommitRuntimeIdentity::new(17, 3).unwrap();
        let authorization =
            resolve_software_compatibility_interrupt_acknowledge_authorization(selector, runtime)
                .unwrap();

        assert_eq!(
            authorization.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(
            authorization.vector_disposition(),
            InterruptAcknowledgeVectorDisposition::IgnoredByIm1
        );
        assert_eq!(
            authorization.effect_disposition(),
            InterruptAcknowledgeEffectDisposition::None
        );
        assert!(!authorization.requires_vector_sample());
        assert!(authorization.authorizes_mode(1));
        assert!(!authorization.authorizes_mode(0));
        assert!(!authorization.authorizes_mode(2));
        assert_eq!(authorization.owner_id(), 17);
        assert_eq!(authorization.generation(), 3);
        assert_eq!(authorization.device().revision(), DeviceRevision::Unknown);
        assert_eq!(authorization.evidence_class(), EvidenceClass::Observation);
        assert_eq!(
            authorization.evidence_review_disposition(),
            EvidenceReviewDisposition::Accepted
        );
        assert_eq!(
            authorization.evidence_digest(),
            [
                175, 224, 220, 210, 206, 145, 92, 12, 84, 213, 90, 146, 204, 46, 41, 71, 151, 72,
                228, 242, 145, 121, 146, 147, 114, 223, 158, 10, 157, 123, 202, 242,
            ]
        );

        let wrong_operation = InterruptAcknowledgeAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.status-read").unwrap(),
        );
        assert_eq!(
            resolve_software_compatibility_interrupt_acknowledge_authorization(
                wrong_operation,
                runtime
            ),
            Err(AuthorizationError::Blocked)
        );
    }
}
