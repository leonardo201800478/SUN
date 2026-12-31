#![forbid(unsafe_code)]

//! Transaction lifecycle and exactly-once marker ledger for SUN V2 buses.
//!
//! This crate owns no clock, scheduler, address map, or device implementation.
//! CHRONOS decides when a declared boundary is reached; the bus adapter records
//! the transaction observation or commit at that boundary.

use sun_device_contracts::{
    CompatibilityBoundary, EvidenceClass as DeviceEvidenceClass, InterruptAcknowledgeAuthorization,
    InterruptAcknowledgeEffectDisposition, IoCommitAuthorization, IoReadAuthorization,
    IoReadDriveDisposition, IoReadEffectDisposition, IoReadSampleBoundary,
};

pub const MAX_MARKERS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TransactionKey {
    pub owner: u64,
    pub id: u64,
    pub generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusOperation {
    OpcodeFetch,
    MemoryRead,
    MemoryWrite,
    IoRead,
    IoWrite,
    Refresh,
    InterruptAcknowledge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusBoundary {
    M1OpcodeT3,
    MemoryReadT3,
    MemoryWriteWrDeassert,
    IoReadT3Inference,
    InterruptSampleInstructionEnd,
    /// Inferred vector-byte capture window in the special INTACK M1 T3.
    InterruptVectorT3,
    /// Software-visible completion handoff for an authorized I/O write; not a physical edge.
    IoWriteOperationCompletion,
    /// Legacy operation-local boundary for non-I/O descriptors; never authorizes IoWrite.
    DeviceSpecific(u16),
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceClass {
    Fact,
    Observation,
    Inference,
    Unknown,
}

/// Effect stream to which a declared marker belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Sample,
    Commit,
}

/// Operation-specific cancellation policy for one marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectReversibility {
    Reversible,
    Irreversible,
    Unknown,
}

/// Reversibility declaration bound to a marker identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectPolicyPlan {
    pub kind: EffectKind,
    pub marker_id: u8,
    pub reversibility: EffectReversibility,
}

/// Identifies an effect whose external outcome may be ambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectIdentity {
    pub kind: EffectKind,
    pub marker_id: u8,
}

/// Parameters for a staged SAMPLE effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagedSample {
    pub marker_id: u8,
    pub boundary: BusBoundary,
    pub failure_code: u16,
}

impl StagedSample {
    pub const fn new(marker_id: u8, boundary: BusBoundary, failure_code: u16) -> Self {
        Self {
            marker_id,
            boundary,
            failure_code,
        }
    }
}

/// Parameters for a staged COMMIT effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagedCommit {
    pub marker_id: u8,
    pub boundary: BusBoundary,
    pub effect_id: u64,
    pub failure_code: u16,
}

impl StagedCommit {
    pub const fn new(
        marker_id: u8,
        boundary: BusBoundary,
        effect_id: u64,
        failure_code: u16,
    ) -> Self {
        Self {
            marker_id,
            boundary,
            effect_id,
            failure_code,
        }
    }
}

/// Reserved failure code for effects whose external outcome is ambiguous.
pub const AMBIGUOUS_EFFECT_FAILURE_CODE: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplePlan {
    pub marker_id: u8,
    pub boundary: BusBoundary,
    pub evidence: EvidenceClass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitPlan {
    pub marker_id: u8,
    pub boundary: BusBoundary,
    pub evidence: EvidenceClass,
    /// Required for IoWrite; forbidden for all other bus operations.
    pub authorization: Option<IoCommitAuthorization>,
}

fn boundary_evidence_valid(boundary: BusBoundary, evidence: EvidenceClass) -> bool {
    match boundary {
        BusBoundary::M1OpcodeT3
        | BusBoundary::MemoryWriteWrDeassert
        | BusBoundary::InterruptSampleInstructionEnd => evidence == EvidenceClass::Fact,
        BusBoundary::MemoryReadT3
        | BusBoundary::IoReadT3Inference
        | BusBoundary::InterruptVectorT3 => evidence == EvidenceClass::Inference,
        BusBoundary::IoWriteOperationCompletion => {
            matches!(evidence, EvidenceClass::Fact | EvidenceClass::Observation)
        }
        BusBoundary::DeviceSpecific(_) => evidence != EvidenceClass::Unknown,
        BusBoundary::Unresolved => false,
    }
}

impl CommitPlan {
    /// Validate the opaque token against this transaction owner and I/O port.
    pub fn authorizes_io_write(self, key: TransactionKey, port_address: u16) -> bool {
        io_commit_plan_valid(key, port_address, self)
    }
}

fn io_commit_plan_valid(key: TransactionKey, port_address: u16, plan: CommitPlan) -> bool {
    let Some(authorization) = plan.authorization else {
        return false;
    };
    let evidence_matches = matches!(
        (plan.evidence, authorization.evidence_class()),
        (EvidenceClass::Fact, DeviceEvidenceClass::Fact)
            | (EvidenceClass::Observation, DeviceEvidenceClass::Observation)
    );

    plan.marker_id == 0
        && plan.boundary == BusBoundary::IoWriteOperationCompletion
        && authorization.owner_id() == key.owner
        && authorization.generation() == key.generation
        && authorization.authorizes_port_write(port_address)
        && authorization.compatibility_boundary()
            == CompatibilityBoundary::CompletedIoWriteOperation
        && evidence_matches
}

/// Validate the read capability against the transaction identity, complete port,
/// inferred software boundary, and full-byte electrical drive contract.
fn io_read_authorization_valid(
    key: TransactionKey,
    port_address: u16,
    authorization: IoReadAuthorization,
) -> bool {
    authorization.owner_id() == key.owner
        && authorization.generation() == key.generation
        && authorization.authorizes_port_read(port_address)
        && authorization.sample_boundary() == IoReadSampleBoundary::T3Inference
        && (authorization.drive_disposition() == IoReadDriveDisposition::FullByteDriven
            || (authorization.basis()
                == sun_device_contracts::IoAuthorizationBasis::SoftwareCompatibility
                && authorization.drive_disposition()
                    == IoReadDriveDisposition::SoftwareCompatibilityByte))
}

fn interrupt_ack_authorization_valid(
    key: TransactionKey,
    mode: u8,
    authorization: InterruptAcknowledgeAuthorization,
) -> bool {
    authorization.owner_id() == key.owner
        && authorization.generation() == key.generation
        && authorization.authorizes_mode(mode)
        && authorization.operation().as_str() == "sms1.vdp.interrupt-acknowledge"
        && authorization.basis()
            == sun_device_contracts::IoAuthorizationBasis::SoftwareCompatibility
        && authorization.effect_disposition() == InterruptAcknowledgeEffectDisposition::None
        && authorization.evidence_review_disposition()
            == sun_device_contracts::EvidenceReviewDisposition::Accepted
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionDescriptor {
    key: TransactionKey,
    operation: BusOperation,
    address: u16,
    write_data: Option<u8>,
    io_read_authorization: Option<IoReadAuthorization>,
    interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
    interrupt_ack_mode: Option<u8>,
    sample_plans: [Option<SamplePlan>; MAX_MARKERS],
    commit_plans: [Option<CommitPlan>; MAX_MARKERS],
    sample_count: u8,
    commit_count: u8,
    cancellable_after_sample: bool,
    sample_reversibility: [Option<EffectReversibility>; MAX_MARKERS],
    commit_reversibility: [Option<EffectReversibility>; MAX_MARKERS],
}

impl TransactionDescriptor {
    pub fn new(
        key: TransactionKey,
        operation: BusOperation,
        address: u16,
        write_data: Option<u8>,
        sample_plans: &[SamplePlan],
        commit_plans: &[CommitPlan],
        cancellable_after_sample: bool,
    ) -> Result<Self, TransactionError> {
        Self::new_with_io_read_authorization(
            key,
            operation,
            address,
            write_data,
            sample_plans,
            commit_plans,
            cancellable_after_sample,
            None,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn new_with_io_read_authorization(
        key: TransactionKey,
        operation: BusOperation,
        address: u16,
        write_data: Option<u8>,
        sample_plans: &[SamplePlan],
        commit_plans: &[CommitPlan],
        cancellable_after_sample: bool,
        io_read_authorization: Option<IoReadAuthorization>,
        interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
        interrupt_ack_mode: Option<u8>,
    ) -> Result<Self, TransactionError> {
        if sample_plans.len() > MAX_MARKERS || commit_plans.len() > MAX_MARKERS {
            return Err(TransactionError::TooManyMarkers);
        }
        let write_operation =
            matches!(operation, BusOperation::MemoryWrite | BusOperation::IoWrite);
        if write_operation != write_data.is_some() {
            return Err(TransactionError::InvalidDescriptor);
        }
        match (
            operation,
            io_read_authorization,
            interrupt_ack_authorization,
            interrupt_ack_mode,
        ) {
            (BusOperation::IoRead, Some(authorization), None, None) => {
                if !io_read_authorization_valid(key, address, authorization)
                    || sample_plans.len() != 1
                    || !commit_plans.is_empty()
                    || sample_plans[0].marker_id != 0
                    || sample_plans[0].boundary != BusBoundary::IoReadT3Inference
                    || sample_plans[0].evidence != EvidenceClass::Inference
                {
                    return Err(TransactionError::Blocked);
                }
            }
            (BusOperation::IoRead, None, _, _) => return Err(TransactionError::Blocked),
            (BusOperation::InterruptAcknowledge, None, Some(authorization), Some(mode)) => {
                if !interrupt_ack_authorization_valid(key, mode, authorization)
                    || !commit_plans.is_empty()
                    || sample_plans.len()
                        != (if authorization.requires_vector_sample() {
                            1
                        } else {
                            0
                        })
                    || (authorization.requires_vector_sample()
                        && (sample_plans[0].marker_id != 0
                            || sample_plans[0].boundary != BusBoundary::InterruptVectorT3
                            || sample_plans[0].evidence != EvidenceClass::Inference))
                {
                    return Err(TransactionError::Blocked);
                }
            }
            (BusOperation::InterruptAcknowledge, _, _, _) => {
                return Err(TransactionError::Blocked);
            }
            (_, Some(_), _, _) | (_, _, Some(_), _) | (_, _, _, Some(_)) => {
                return Err(TransactionError::InvalidDescriptor);
            }
            (_, None, None, None) => {}
        }
        if operation == BusOperation::IoWrite {
            if !sample_plans.is_empty()
                || commit_plans.len() != 1
                || !commit_plans[0].authorizes_io_write(key, address)
            {
                return Err(TransactionError::InvalidDescriptor);
            }
        } else if commit_plans.iter().any(|plan| {
            plan.authorization.is_some() || plan.boundary == BusBoundary::IoWriteOperationCompletion
        }) {
            return Err(TransactionError::InvalidDescriptor);
        }
        match operation {
            BusOperation::OpcodeFetch | BusOperation::MemoryRead | BusOperation::IoRead
                if sample_plans.is_empty() =>
            {
                return Err(TransactionError::InvalidDescriptor);
            }
            BusOperation::MemoryWrite | BusOperation::IoWrite if commit_plans.is_empty() => {
                return Err(TransactionError::InvalidDescriptor);
            }
            _ => {}
        }

        let mut samples = [None; MAX_MARKERS];
        for (index, plan) in sample_plans.iter().copied().enumerate() {
            if !boundary_evidence_valid(plan.boundary, plan.evidence)
                || plan.boundary == BusBoundary::IoWriteOperationCompletion
                || sample_plans[..index]
                    .iter()
                    .any(|previous| previous.marker_id == plan.marker_id)
            {
                return Err(TransactionError::InvalidDescriptor);
            }
            samples[index] = Some(plan);
        }

        let mut commits = [None; MAX_MARKERS];
        for (index, plan) in commit_plans.iter().copied().enumerate() {
            if !boundary_evidence_valid(plan.boundary, plan.evidence)
                || commit_plans[..index]
                    .iter()
                    .any(|previous| previous.marker_id == plan.marker_id)
            {
                return Err(TransactionError::InvalidDescriptor);
            }
            commits[index] = Some(plan);
        }

        Ok(Self {
            key,
            operation,
            address,
            write_data,
            io_read_authorization,
            interrupt_ack_authorization,
            interrupt_ack_mode,
            sample_plans: samples,
            commit_plans: commits,
            sample_count: sample_plans.len() as u8,
            commit_count: commit_plans.len() as u8,
            cancellable_after_sample,
            sample_reversibility: std::array::from_fn(|index| {
                (index < sample_plans.len()).then_some(if cancellable_after_sample {
                    EffectReversibility::Reversible
                } else {
                    EffectReversibility::Unknown
                })
            }),
            commit_reversibility: std::array::from_fn(|index| {
                (index < commit_plans.len()).then_some(EffectReversibility::Unknown)
            }),
        })
    }

    /// Attach a complete per-marker reversibility contract. Every declared
    /// SAMPLE and COMMIT marker must appear exactly once.
    pub fn with_effect_policies(
        mut self,
        policies: &[EffectPolicyPlan],
    ) -> Result<Self, TransactionError> {
        let expected = self.sample_count as usize + self.commit_count as usize;
        if policies.len() != expected {
            return Err(TransactionError::InvalidDescriptor);
        }
        let mut samples = [None; MAX_MARKERS];
        let mut commits = [None; MAX_MARKERS];
        for policy in policies {
            let target = match policy.kind {
                EffectKind::Sample => {
                    let Some((index, _)) = self.sample_plan(policy.marker_id) else {
                        return Err(TransactionError::InvalidDescriptor);
                    };
                    &mut samples[index]
                }
                EffectKind::Commit => {
                    let Some((index, _)) = self.commit_plan(policy.marker_id) else {
                        return Err(TransactionError::InvalidDescriptor);
                    };
                    &mut commits[index]
                }
            };
            if target.replace(policy.reversibility).is_some() {
                return Err(TransactionError::InvalidDescriptor);
            }
        }
        if samples[..self.sample_count as usize]
            .iter()
            .any(Option::is_none)
            || commits[..self.commit_count as usize]
                .iter()
                .any(Option::is_none)
        {
            return Err(TransactionError::InvalidDescriptor);
        }
        self.sample_reversibility = samples;
        self.commit_reversibility = commits;
        Ok(self)
    }

    pub fn effect_reversibility(
        &self,
        kind: EffectKind,
        marker_id: u8,
    ) -> Option<EffectReversibility> {
        match kind {
            EffectKind::Sample => self
                .sample_plan(marker_id)
                .and_then(|(index, _)| self.sample_reversibility[index]),
            EffectKind::Commit => self
                .commit_plan(marker_id)
                .and_then(|(index, _)| self.commit_reversibility[index]),
        }
    }

    pub const fn legacy_cancellable_after_sample(&self) -> bool {
        self.cancellable_after_sample
    }

    #[inline]
    pub fn opcode_fetch(key: TransactionKey, address: u16) -> Result<Self, TransactionError> {
        Ok(Self {
            key,
            operation: BusOperation::OpcodeFetch,
            address,
            write_data: None,
            io_read_authorization: None,
            interrupt_ack_authorization: None,
            interrupt_ack_mode: None,
            sample_plans: [
                Some(SamplePlan {
                    marker_id: 0,
                    boundary: BusBoundary::M1OpcodeT3,
                    evidence: EvidenceClass::Fact,
                }),
                None,
                None,
                None,
            ],
            commit_plans: [None; MAX_MARKERS],
            sample_count: 1,
            commit_count: 0,
            cancellable_after_sample: false,
            sample_reversibility: [Some(EffectReversibility::Unknown), None, None, None],
            commit_reversibility: [None; MAX_MARKERS],
        })
    }

    #[inline]
    pub fn memory_read(key: TransactionKey, address: u16) -> Result<Self, TransactionError> {
        Ok(Self {
            key,
            operation: BusOperation::MemoryRead,
            address,
            write_data: None,
            io_read_authorization: None,
            interrupt_ack_authorization: None,
            interrupt_ack_mode: None,
            sample_plans: [
                Some(SamplePlan {
                    marker_id: 0,
                    boundary: BusBoundary::MemoryReadT3,
                    evidence: EvidenceClass::Inference,
                }),
                None,
                None,
                None,
            ],
            commit_plans: [None; MAX_MARKERS],
            sample_count: 1,
            commit_count: 0,
            cancellable_after_sample: false,
            sample_reversibility: [Some(EffectReversibility::Unknown), None, None, None],
            commit_reversibility: [None; MAX_MARKERS],
        })
    }

    #[inline]
    pub fn memory_write(
        key: TransactionKey,
        address: u16,
        data: u8,
    ) -> Result<Self, TransactionError> {
        Ok(Self {
            key,
            operation: BusOperation::MemoryWrite,
            address,
            write_data: Some(data),
            io_read_authorization: None,
            interrupt_ack_authorization: None,
            interrupt_ack_mode: None,
            sample_plans: [None; MAX_MARKERS],
            commit_plans: [
                Some(CommitPlan {
                    marker_id: 0,
                    boundary: BusBoundary::MemoryWriteWrDeassert,
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                }),
                None,
                None,
                None,
            ],
            sample_count: 0,
            commit_count: 1,
            cancellable_after_sample: false,
            sample_reversibility: [None; MAX_MARKERS],
            commit_reversibility: [Some(EffectReversibility::Unknown), None, None, None],
        })
    }

    /// Legacy unauthenticated read constructor. It deliberately fails closed;
    /// use io_read_authorized with a registry-issued IoReadAuthorization.
    pub fn io_read(_key: TransactionKey, _port_address: u16) -> Result<Self, TransactionError> {
        Err(TransactionError::Blocked)
    }

    /// Build an I/O read descriptor bound to one opaque, operation-local capability.
    pub fn io_read_authorized(
        key: TransactionKey,
        port_address: u16,
        authorization: IoReadAuthorization,
    ) -> Result<Self, TransactionError> {
        Self::new_with_io_read_authorization(
            key,
            BusOperation::IoRead,
            port_address,
            None,
            &[SamplePlan {
                marker_id: 0,
                boundary: BusBoundary::IoReadT3Inference,
                evidence: EvidenceClass::Inference,
            }],
            &[],
            false,
            Some(authorization),
            None,
            None,
        )
    }

    /// Build an INTACK descriptor bound to the exact profile/device capability.
    /// IM1 has no vector SAMPLE; IM0/IM2 require one full-byte T3 SAMPLE.
    pub fn interrupt_acknowledge_authorized(
        key: TransactionKey,
        address: u16,
        mode: u8,
        authorization: InterruptAcknowledgeAuthorization,
    ) -> Result<Self, TransactionError> {
        let sample_plan = SamplePlan {
            marker_id: 0,
            boundary: BusBoundary::InterruptVectorT3,
            evidence: EvidenceClass::Inference,
        };
        let sample_plans = if authorization.requires_vector_sample() {
            core::slice::from_ref(&sample_plan)
        } else {
            &[]
        };
        Self::new_with_io_read_authorization(
            key,
            BusOperation::InterruptAcknowledge,
            address,
            None,
            sample_plans,
            &[],
            false,
            None,
            Some(authorization),
            Some(mode),
        )
    }

    pub fn io_write(
        key: TransactionKey,
        port_address: u16,
        data: u8,
        commit_plan: CommitPlan,
    ) -> Result<Self, TransactionError> {
        Self::new(
            key,
            BusOperation::IoWrite,
            port_address,
            Some(data),
            &[],
            &[commit_plan],
            false,
        )
    }

    pub const fn key(&self) -> TransactionKey {
        self.key
    }

    pub const fn operation(&self) -> BusOperation {
        self.operation
    }

    pub const fn address(&self) -> u16 {
        self.address
    }

    pub const fn write_data(&self) -> Option<u8> {
        self.write_data
    }

    pub const fn interrupt_ack_authorization(&self) -> Option<InterruptAcknowledgeAuthorization> {
        self.interrupt_ack_authorization
    }

    pub const fn io_read_authorization(&self) -> Option<IoReadAuthorization> {
        self.io_read_authorization
    }

    /// Validate an operation-local I/O read capability without constructing a
    /// full transaction descriptor. The adapter uses this before its pending
    /// transaction fast path so invalid capabilities retain the same failure
    /// classification as descriptor construction.
    pub fn validate_io_read_authorization(
        key: TransactionKey,
        port_address: u16,
        authorization: IoReadAuthorization,
    ) -> Result<(), TransactionError> {
        if io_read_authorization_valid(key, port_address, authorization) {
            Ok(())
        } else {
            Err(TransactionError::InvalidDescriptor)
        }
    }

    pub const fn interrupt_ack_mode(&self) -> Option<u8> {
        self.interrupt_ack_mode
    }

    pub const fn sample_count(&self) -> u8 {
        self.sample_count
    }

    pub const fn commit_count(&self) -> u8 {
        self.commit_count
    }

    fn sample_plan(&self, marker_id: u8) -> Option<(usize, SamplePlan)> {
        self.sample_plans
            .iter()
            .enumerate()
            .find_map(|(index, plan)| match plan {
                Some(plan) if plan.marker_id == marker_id => Some((index, *plan)),
                _ => None,
            })
    }

    fn commit_plan(&self, marker_id: u8) -> Option<(usize, CommitPlan)> {
        self.commit_plans
            .iter()
            .enumerate()
            .find_map(|(index, plan)| match plan {
                Some(plan) if plan.marker_id == marker_id => Some((index, *plan)),
                _ => None,
            })
    }

    #[inline]
    fn plans_valid(&self) -> bool {
        if self.io_read_authorization.is_none()
            && self.interrupt_ack_authorization.is_none()
            && self.interrupt_ack_mode.is_none()
        {
            match self.operation {
                BusOperation::OpcodeFetch | BusOperation::MemoryRead
                    if self.sample_count == 1
                        && self.commit_count == 0
                        && self.write_data.is_none()
                        && self.sample_plans[0].is_some_and(|p| {
                            p.boundary != BusBoundary::IoWriteOperationCompletion
                                && boundary_evidence_valid(p.boundary, p.evidence)
                        })
                        && self.sample_plans[1].is_none()
                        && self.sample_plans[2].is_none()
                        && self.sample_plans[3].is_none()
                        && self.commit_plans.iter().all(Option::is_none)
                        && self.sample_reversibility[0].is_some()
                        && self.sample_reversibility[1].is_none()
                        && self.sample_reversibility[2].is_none()
                        && self.sample_reversibility[3].is_none()
                        && self.commit_reversibility.iter().all(Option::is_none) =>
                {
                    return true;
                }
                BusOperation::MemoryWrite
                    if self.sample_count == 0
                        && self.commit_count == 1
                        && self.write_data.is_some()
                        && self.commit_plans[0].is_some_and(|p| {
                            p.authorization.is_none()
                                && p.boundary != BusBoundary::IoWriteOperationCompletion
                                && boundary_evidence_valid(p.boundary, p.evidence)
                        })
                        && self.commit_plans[1].is_none()
                        && self.commit_plans[2].is_none()
                        && self.commit_plans[3].is_none()
                        && self.sample_plans.iter().all(Option::is_none)
                        && self.commit_reversibility[0].is_some()
                        && self.commit_reversibility[1].is_none()
                        && self.commit_reversibility[2].is_none()
                        && self.commit_reversibility[3].is_none()
                        && self.sample_reversibility.iter().all(Option::is_none) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        if self.sample_count as usize > MAX_MARKERS || self.commit_count as usize > MAX_MARKERS {
            return false;
        }
        let write_operation = matches!(
            self.operation,
            BusOperation::MemoryWrite | BusOperation::IoWrite
        );
        if write_operation != self.write_data.is_some() {
            return false;
        }
        for index in 0..MAX_MARKERS {
            if index < self.sample_count as usize {
                let Some(plan) = self.sample_plans[index] else {
                    return false;
                };
                if !boundary_evidence_valid(plan.boundary, plan.evidence)
                    || plan.boundary == BusBoundary::IoWriteOperationCompletion
                    || self.sample_plans[..index]
                        .iter()
                        .flatten()
                        .any(|previous| previous.marker_id == plan.marker_id)
                {
                    return false;
                }
            } else if self.sample_plans[index].is_some() {
                return false;
            }

            if index < self.commit_count as usize {
                let Some(plan) = self.commit_plans[index] else {
                    return false;
                };
                if !boundary_evidence_valid(plan.boundary, plan.evidence)
                    || self.commit_plans[..index]
                        .iter()
                        .flatten()
                        .any(|previous| previous.marker_id == plan.marker_id)
                    || (self.operation == BusOperation::IoWrite
                        && !plan.authorizes_io_write(self.key, self.address))
                    || (self.operation != BusOperation::IoWrite
                        && (plan.authorization.is_some()
                            || plan.boundary == BusBoundary::IoWriteOperationCompletion))
                {
                    return false;
                }
            } else if self.commit_plans[index].is_some() {
                return false;
            }
            if (index < self.sample_count as usize) != self.sample_reversibility[index].is_some()
                || (index < self.commit_count as usize)
                    != self.commit_reversibility[index].is_some()
            {
                return false;
            }
        }

        match self.operation {
            BusOperation::IoRead => {
                let Some(authorization) = self.io_read_authorization else {
                    return false;
                };
                io_read_authorization_valid(self.key, self.address, authorization)
                    && self.sample_count == 1
                    && self.commit_count == 0
                    && self.sample_plans[0].is_some_and(|plan| {
                        plan.marker_id == 0
                            && plan.boundary == BusBoundary::IoReadT3Inference
                            && plan.evidence == EvidenceClass::Inference
                    })
            }
            BusOperation::IoWrite => {
                self.sample_count == 0
                    && self.commit_count == 1
                    && self.commit_plans[..self.commit_count as usize]
                        .iter()
                        .flatten()
                        .all(|plan| io_commit_plan_valid(self.key, self.address, *plan))
            }
            BusOperation::InterruptAcknowledge => {
                let (Some(authorization), Some(mode)) =
                    (self.interrupt_ack_authorization, self.interrupt_ack_mode)
                else {
                    return false;
                };
                interrupt_ack_authorization_valid(self.key, mode, authorization)
                    && self.commit_count == 0
                    && self.sample_count == u8::from(authorization.requires_vector_sample())
                    && (!authorization.requires_vector_sample()
                        || self.sample_plans[0].is_some_and(|plan| {
                            plan.marker_id == 0
                                && plan.boundary == BusBoundary::InterruptVectorT3
                                && plan.evidence == EvidenceClass::Inference
                        }))
            }
            _ => self.interrupt_ack_authorization.is_none() && self.interrupt_ack_mode.is_none(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionState {
    Created,
    InProgress,
    Waiting,
    Ready,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitSource {
    External,
    Fixture,
    AutomaticTw,
    /// Explicit software-compatibility profile policy (e.g., `sms1-ntsc-japan`).
    /// Physical SMS1 `/WAIT` timing remains `UNKNOWN`; this is not silicon evidence.
    SoftwareProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitBoundary {
    T2Falling,
    TwFalling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitSampleRecord {
    pub sample_id: u32,
    pub source: WaitSource,
    pub boundary: WaitBoundary,
    pub asserted: bool,
}

/// Immutable WAIT observation issued by the transaction ledger after validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitObservation {
    key: TransactionKey,
    sample_id: u32,
    source: WaitSource,
    boundary: WaitBoundary,
    asserted: bool,
}

impl WaitObservation {
    pub const fn key(self) -> TransactionKey {
        self.key
    }
    pub const fn sample_id(self) -> u32 {
        self.sample_id
    }
    pub const fn source(self) -> WaitSource {
        self.source
    }
    pub const fn boundary(self) -> WaitBoundary {
        self.boundary
    }
    pub const fn asserted(self) -> bool {
        self.asserted
    }
}

/// Immutable bus value issued after the declared sample marker is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusSample {
    key: TransactionKey,
    marker_id: u8,
    boundary: BusBoundary,
    value: u64,
}

impl BusSample {
    pub const fn key(self) -> TransactionKey {
        self.key
    }
    pub const fn marker_id(self) -> u8 {
        self.marker_id
    }
    pub const fn boundary(self) -> BusBoundary {
        self.boundary
    }
    pub const fn value(self) -> u64 {
        self.value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRecord {
    pub marker_id: u8,
    pub boundary: BusBoundary,
    pub value: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitRecord {
    pub marker_id: u8,
    pub boundary: BusBoundary,
    pub effect_id: u64,
}

/// Immutable proof that the ledger accepted a device effect at its declared edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitReceipt {
    key: TransactionKey,
    marker_id: u8,
    boundary: BusBoundary,
    effect_id: u64,
}

impl CommitReceipt {
    pub const fn key(self) -> TransactionKey {
        self.key
    }

    pub const fn marker_id(self) -> u8 {
        self.marker_id
    }

    pub const fn boundary(self) -> BusBoundary {
        self.boundary
    }

    pub const fn effect_id(self) -> u64 {
        self.effect_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct WaitState {
    sample_count: u32,
    last_sample: Option<WaitSampleRecord>,
    asserted: bool,
    t2_wait_asserted: bool,
    external_wait_pending: bool,
    automatic_tw_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusTransactionSnapshot {
    descriptor: TransactionDescriptor,
    state: TransactionState,
    wait: WaitState,
    samples: [Option<SampleRecord>; MAX_MARKERS],
    commits: [Option<CommitRecord>; MAX_MARKERS],
    failure_code: Option<u16>,
    last_failure_code: Option<u16>,
    ambiguous_effect: Option<EffectIdentity>,
}

impl BusTransactionSnapshot {
    pub const fn descriptor(&self) -> &TransactionDescriptor {
        &self.descriptor
    }

    pub const fn state(&self) -> TransactionState {
        self.state
    }

    pub fn sampled_value(&self, marker_id: u8) -> Option<u64> {
        self.descriptor
            .sample_plan(marker_id)
            .and_then(|(index, _)| self.samples[index].map(|record| record.value))
    }

    pub fn is_committed(&self, marker_id: u8) -> bool {
        self.descriptor
            .commit_plan(marker_id)
            .is_some_and(|(index, _)| self.commits[index].is_some())
    }

    pub fn commit_effect_id(&self, marker_id: u8) -> Option<u64> {
        self.descriptor
            .commit_plan(marker_id)
            .and_then(|(index, _)| self.commits[index].map(|record| record.effect_id))
    }

    pub const fn failure_code(&self) -> Option<u16> {
        self.failure_code
    }

    pub const fn key(&self) -> TransactionKey {
        self.descriptor.key
    }

    pub const fn operation(&self) -> BusOperation {
        self.descriptor.operation
    }

    pub const fn address(&self) -> u16 {
        self.descriptor.address
    }

    pub const fn write_data(&self) -> Option<u8> {
        self.descriptor.write_data
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingBusTransaction {
    descriptor: TransactionDescriptor,
    state: TransactionState,
    wait: WaitState,
    samples: [Option<SampleRecord>; MAX_MARKERS],
    commits: [Option<CommitRecord>; MAX_MARKERS],
    failure_code: Option<u16>,
    last_failure_code: Option<u16>,
    ambiguous_effect: Option<EffectIdentity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionError {
    InvalidDescriptor,
    TooManyMarkers,
    StaleTransaction,
    InvalidState,
    Blocked,
    UnknownSampleMarker,
    UnknownCommitMarker,
    WrongBoundary,
    ConflictingSample,
    OutOfOrderSampleMarker,
    ConflictingCommit,
    OutOfOrderCommitMarker,
    InvalidWaitSource,
    InvalidWaitBoundary,
    ConflictingWaitSample,
    StaleWaitSample,
    OutOfOrderWaitSample,
    WaitCounterOverflow,
    AutomaticTwOverflow,
    IncompleteTransaction,
    LateInput,
    OwnerMismatch,
    AmbiguousEffect,
    SnapshotIncompatible,
}

#[derive(Debug)]
pub enum CommitError<E> {
    Transaction(TransactionError),
    Effect(E),
}

impl PendingBusTransaction {
    #[inline]
    pub fn new(descriptor: TransactionDescriptor) -> Result<Self, TransactionError> {
        if !descriptor.plans_valid() {
            return Err(TransactionError::InvalidDescriptor);
        }
        Ok(Self {
            descriptor,
            state: TransactionState::Created,
            wait: WaitState::default(),
            samples: [None; MAX_MARKERS],
            commits: [None; MAX_MARKERS],
            failure_code: None,
            last_failure_code: None,
            ambiguous_effect: None,
        })
    }

    pub const fn descriptor(&self) -> &TransactionDescriptor {
        &self.descriptor
    }

    pub const fn state(&self) -> TransactionState {
        self.state
    }

    pub const fn wait_sample_count(&self) -> u32 {
        self.wait.sample_count
    }

    pub const fn automatic_tw_count(&self) -> u8 {
        self.wait.automatic_tw_count
    }

    pub const fn wait_asserted(&self) -> bool {
        self.wait.asserted
    }

    pub const fn external_wait_pending(&self) -> bool {
        self.wait.external_wait_pending
    }

    pub const fn last_wait_source(&self) -> Option<WaitSource> {
        match self.wait.last_sample {
            Some(sample) => Some(sample.source),
            None => None,
        }
    }

    pub fn sampled_value(&self, marker_id: u8) -> Option<u64> {
        self.descriptor
            .sample_plan(marker_id)
            .and_then(|(index, _)| self.samples[index].map(|record| record.value))
    }

    pub fn is_committed(&self, marker_id: u8) -> bool {
        self.descriptor
            .commit_plan(marker_id)
            .is_some_and(|(index, _)| self.commits[index].is_some())
    }

    #[inline]
    pub fn begin(&mut self) -> Result<(), TransactionError> {
        match self.state {
            TransactionState::Created => {
                self.state = TransactionState::InProgress;
                self.refresh_state();
                Ok(())
            }
            TransactionState::InProgress
            | TransactionState::Waiting
            | TransactionState::Ready
            | TransactionState::Completed => Ok(()),
            TransactionState::Cancelled | TransactionState::Failed => {
                Err(TransactionError::InvalidState)
            }
        }
    }

    #[inline]
    pub fn record_wait_sample(
        &mut self,
        key: TransactionKey,
        sample_id: u32,
        source: WaitSource,
        boundary: WaitBoundary,
        asserted: bool,
    ) -> Result<WaitObservation, TransactionError> {
        self.validate_key(key)?;
        if source == WaitSource::AutomaticTw {
            return Err(TransactionError::InvalidWaitSource);
        }

        let mut next_t2_wait_asserted = self.wait.t2_wait_asserted;
        let mut next_automatic_tw_count = self.wait.automatic_tw_count;
        let next_external_wait_pending;

        if let Some(previous) = self.wait.last_sample {
            if sample_id == previous.sample_id {
                if previous.source == source
                    && previous.boundary == boundary
                    && previous.asserted == asserted
                {
                    return Ok(WaitObservation {
                        key,
                        sample_id,
                        source,
                        boundary,
                        asserted,
                    });
                }
                return Err(TransactionError::ConflictingWaitSample);
            }
            if sample_id < previous.sample_id {
                return Err(TransactionError::StaleWaitSample);
            }
            let expected = previous
                .sample_id
                .checked_add(1)
                .ok_or(TransactionError::WaitCounterOverflow)?;
            if sample_id != expected || previous.source != source {
                return Err(TransactionError::OutOfOrderWaitSample);
            }
            if boundary != WaitBoundary::TwFalling {
                return Err(TransactionError::InvalidWaitBoundary);
            }

            let io_operation = matches!(
                self.descriptor.operation,
                BusOperation::IoRead | BusOperation::IoWrite
            );
            let intack_operation = self.descriptor.operation == BusOperation::InterruptAcknowledge;
            if io_operation && sample_id == 1 {
                // The mandatory automatic TW exists regardless of WAIT at T2.
                if self.wait.automatic_tw_count != 1 || previous.sample_id != 0 {
                    return Err(TransactionError::InvalidWaitBoundary);
                }
                next_external_wait_pending = asserted;
            } else if intack_operation && sample_id == 1 {
                if self.wait.automatic_tw_count != 0 || previous.sample_id != 0 {
                    return Err(TransactionError::InvalidWaitBoundary);
                }
                next_automatic_tw_count = 1;
                // The second mandatory INTACK TW still follows regardless of WAIT.
                next_external_wait_pending = false;
            } else if intack_operation && sample_id == 2 {
                if self.wait.automatic_tw_count != 1 || previous.sample_id != 1 {
                    return Err(TransactionError::InvalidWaitBoundary);
                }
                next_automatic_tw_count = 2;
                next_external_wait_pending = asserted;
            } else {
                // Every external TW must have been requested by the previous
                // WAIT sample. For I/O, the mandatory automatic TW satisfies a
                // T2 request; only WAIT still asserted at that TW requests another.
                if !self.wait.external_wait_pending
                    || (intack_operation && self.wait.automatic_tw_count != 2)
                {
                    return Err(TransactionError::InvalidWaitBoundary);
                }
                next_external_wait_pending = asserted;
            }
        } else {
            if sample_id != 0 || boundary != WaitBoundary::T2Falling {
                return Err(TransactionError::InvalidWaitBoundary);
            }
            let io_operation = matches!(
                self.descriptor.operation,
                BusOperation::IoRead | BusOperation::IoWrite
            );
            let intack_operation = self.descriptor.operation == BusOperation::InterruptAcknowledge;
            next_t2_wait_asserted = asserted;
            next_external_wait_pending = !io_operation && !intack_operation && asserted;
        }

        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Waiting | TransactionState::Ready
        ) {
            return Err(TransactionError::InvalidState);
        }

        self.wait.t2_wait_asserted = next_t2_wait_asserted;
        self.wait.automatic_tw_count = next_automatic_tw_count;
        self.wait.external_wait_pending = next_external_wait_pending;
        self.wait.sample_count = self
            .wait
            .sample_count
            .checked_add(1)
            .ok_or(TransactionError::WaitCounterOverflow)?;
        self.wait.last_sample = Some(WaitSampleRecord {
            sample_id,
            source,
            boundary,
            asserted,
        });
        self.wait.asserted = asserted;
        self.refresh_state();
        Ok(WaitObservation {
            key,
            sample_id,
            source,
            boundary,
            asserted,
        })
    }

    pub fn record_automatic_tw(
        &mut self,
        key: TransactionKey,
        tw_index: u8,
    ) -> Result<(), TransactionError> {
        self.validate_key(key)?;
        let maximum_automatic_tw = match self.descriptor.operation {
            BusOperation::IoRead | BusOperation::IoWrite => 1,
            _ => return Err(TransactionError::InvalidWaitBoundary),
        };
        if tw_index >= maximum_automatic_tw {
            return Err(TransactionError::AutomaticTwOverflow);
        }
        if tw_index < self.wait.automatic_tw_count {
            return if tw_index + 1 == self.wait.automatic_tw_count {
                Ok(())
            } else {
                Err(TransactionError::StaleWaitSample)
            };
        }
        let expected_sample_count = u32::from(tw_index) + 1;
        if tw_index != self.wait.automatic_tw_count
            || self.wait.sample_count != expected_sample_count
            || !matches!(
                self.wait.last_sample,
                Some(WaitSampleRecord { sample_id, boundary, .. })
                    if sample_id == u32::from(tw_index)
                        && boundary == if tw_index == 0 {
                            WaitBoundary::T2Falling
                        } else {
                            WaitBoundary::TwFalling
                        }
            )
        {
            return Err(TransactionError::OutOfOrderWaitSample);
        }
        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Waiting | TransactionState::Ready
        ) {
            return Err(TransactionError::InvalidState);
        }
        self.wait.automatic_tw_count = self
            .wait
            .automatic_tw_count
            .checked_add(1)
            .ok_or(TransactionError::AutomaticTwOverflow)?;
        Ok(())
    }

    #[inline]
    pub fn sample(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        value: u64,
    ) -> Result<BusSample, TransactionError> {
        self.validate_key(key)?;
        if self.descriptor.operation == BusOperation::IoRead
            && (!self
                .descriptor
                .io_read_authorization
                .is_some_and(|authorization| {
                    authorization.effect_disposition() == IoReadEffectDisposition::NoStateMutation
                })
                || value > u8::MAX as u64)
        {
            return Err(TransactionError::Blocked);
        }
        let (index, plan) = self
            .descriptor
            .sample_plan(marker_id)
            .ok_or(TransactionError::UnknownSampleMarker)?;
        if plan.boundary != boundary {
            return Err(TransactionError::WrongBoundary);
        }
        if let Some(previous) = self.samples[index] {
            if previous.boundary == boundary && previous.value == value {
                return Ok(BusSample {
                    key,
                    marker_id,
                    boundary,
                    value: previous.value,
                });
            }
            return Err(TransactionError::ConflictingSample);
        }
        if self.samples[..index].iter().any(Option::is_none) {
            return Err(TransactionError::OutOfOrderSampleMarker);
        }
        if self.wait.asserted || self.wait.external_wait_pending {
            return Err(TransactionError::Blocked);
        }
        if self.descriptor.operation == BusOperation::IoRead
            && (self.wait.automatic_tw_count != 1 || self.wait.sample_count < 2)
        {
            return Err(TransactionError::Blocked);
        }
        if self.descriptor.operation == BusOperation::InterruptAcknowledge
            && (self.wait.automatic_tw_count != 2
                || self.wait.sample_count < 3
                || self.wait.asserted
                || self.wait.external_wait_pending)
        {
            return Err(TransactionError::Blocked);
        }
        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Ready
        ) {
            return Err(TransactionError::InvalidState);
        }

        self.samples[index] = Some(SampleRecord {
            marker_id,
            boundary,
            value,
        });
        self.refresh_state();
        Ok(BusSample {
            key,
            marker_id,
            boundary,
            value,
        })
    }

    /// Capture a device value and its read-side effect exactly once.
    ///
    /// The closure is not invoked when this marker was already sampled; the
    /// recorded value is returned instead. It is also not invoked when the
    /// transaction, boundary, WAIT state, or automatic-TW prerequisites fail.
    /// The closure must be infallible and must apply the device's sample effect
    /// atomically with producing the value. The machine owner must include the
    /// device state and this ledger in the same composite snapshot cut.
    pub fn sample_with<F>(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        sample_device: F,
    ) -> Result<BusSample, TransactionError>
    where
        F: FnOnce() -> u64,
    {
        self.validate_key(key)?;
        // IoRead and INTACK must never use arbitrary closures: they may capture and mutate
        // external device state without an operation-local COMMIT capability.
        if matches!(
            self.descriptor.operation,
            BusOperation::IoRead | BusOperation::InterruptAcknowledge
        ) {
            return Err(TransactionError::Blocked);
        }
        let (index, plan) = self
            .descriptor
            .sample_plan(marker_id)
            .ok_or(TransactionError::UnknownSampleMarker)?;
        if plan.boundary != boundary {
            return Err(TransactionError::WrongBoundary);
        }
        if let Some(previous) = self.samples[index] {
            if previous.boundary == boundary {
                return Ok(BusSample {
                    key,
                    marker_id,
                    boundary,
                    value: previous.value,
                });
            }
            return Err(TransactionError::ConflictingSample);
        }
        if self.samples[..index].iter().any(Option::is_none) {
            return Err(TransactionError::OutOfOrderSampleMarker);
        }
        if self.wait.asserted || self.wait.external_wait_pending {
            return Err(TransactionError::Blocked);
        }
        if self.descriptor.operation == BusOperation::IoRead
            && (self.wait.automatic_tw_count != 1 || self.wait.sample_count < 2)
        {
            return Err(TransactionError::Blocked);
        }
        if self.descriptor.operation == BusOperation::InterruptAcknowledge
            && (self.wait.automatic_tw_count != 2 || self.wait.sample_count < 3)
        {
            return Err(TransactionError::Blocked);
        }
        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Ready
        ) {
            return Err(TransactionError::InvalidState);
        }

        let value = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(sample_device)) {
            Ok(value) => value,
            Err(payload) => {
                self.fail_ambiguous(
                    AMBIGUOUS_EFFECT_FAILURE_CODE,
                    EffectIdentity {
                        kind: EffectKind::Sample,
                        marker_id,
                    },
                );
                std::panic::resume_unwind(payload);
            }
        };
        self.samples[index] = Some(SampleRecord {
            marker_id,
            boundary,
            value,
        });
        self.refresh_state();
        Ok(BusSample {
            key,
            marker_id,
            boundary,
            value,
        })
    }

    /// Stage a read-side device transformation on a cloned state. The closure
    /// must not mutate captured/external state; it may mutate only the supplied
    /// clone. The original device state and SAMPLE marker publish only on success.
    pub fn sample_staged<S, E, F>(
        &mut self,
        key: TransactionKey,
        staged: StagedSample,
        device_state: &mut S,
        sample_device: F,
    ) -> Result<BusSample, CommitError<E>>
    where
        S: Clone,
        F: FnOnce(&mut S) -> Result<u64, E>,
    {
        let StagedSample {
            marker_id,
            boundary,
            failure_code,
        } = staged;
        self.validate_key(key).map_err(CommitError::Transaction)?;
        if self.descriptor.operation == BusOperation::InterruptAcknowledge
            || (self.descriptor.operation == BusOperation::IoRead
                && !self
                    .descriptor
                    .io_read_authorization
                    .is_some_and(|authorization| {
                        matches!(
                            authorization.effect_disposition(),
                            IoReadEffectDisposition::StatefulSample { .. }
                        )
                    }))
        {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        let (index, plan) =
            self.descriptor
                .sample_plan(marker_id)
                .ok_or(CommitError::Transaction(
                    TransactionError::UnknownSampleMarker,
                ))?;
        if plan.boundary != boundary {
            return Err(CommitError::Transaction(TransactionError::WrongBoundary));
        }
        if let Some(previous) = self.samples[index] {
            if previous.boundary == boundary {
                return Ok(BusSample {
                    key,
                    marker_id,
                    boundary,
                    value: previous.value,
                });
            }
            return Err(CommitError::Transaction(
                TransactionError::ConflictingSample,
            ));
        }
        if self.samples[..index].iter().any(Option::is_none) {
            return Err(CommitError::Transaction(
                TransactionError::OutOfOrderSampleMarker,
            ));
        }
        if self.wait.asserted || self.wait.external_wait_pending {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if self.descriptor.operation == BusOperation::IoRead
            && (self.wait.automatic_tw_count != 1 || self.wait.sample_count < 2)
        {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if self.descriptor.operation == BusOperation::InterruptAcknowledge
            && (self.wait.automatic_tw_count != 2 || self.wait.sample_count < 3)
        {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Ready
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }
        let mut staged = device_state.clone();
        let value = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            sample_device(&mut staged)
        })) {
            Ok(Ok(value)) => value,
            Ok(Err(error)) => {
                self.fail(failure_code).map_err(CommitError::Transaction)?;
                return Err(CommitError::Effect(error));
            }
            Err(payload) => {
                self.fail(failure_code).map_err(CommitError::Transaction)?;
                std::panic::resume_unwind(payload);
            }
        };
        if self.descriptor.operation == BusOperation::IoRead && value > u8::MAX as u64 {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        self.samples[index] = Some(SampleRecord {
            marker_id,
            boundary,
            value,
        });
        std::mem::swap(device_state, &mut staged);
        self.refresh_state();
        Ok(BusSample {
            key,
            marker_id,
            boundary,
            value,
        })
    }

    /// Legacy caller-owned effect path. The ledger cannot prove external
    /// atomicity: any Err or panic is recorded as an ambiguous Failed effect,
    /// and automatic retry/recovery is blocked. Prefer commit_staged for
    /// cloneable device state and pure staged transformations.
    pub fn commit_with<E, F>(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        effect_id: u64,
        apply: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        F: FnOnce() -> Result<(), E>,
    {
        self.validate_key(key).map_err(CommitError::Transaction)?;
        let (index, plan) =
            self.descriptor
                .commit_plan(marker_id)
                .ok_or(CommitError::Transaction(
                    TransactionError::UnknownCommitMarker,
                ))?;
        if plan.boundary != boundary {
            return Err(CommitError::Transaction(TransactionError::WrongBoundary));
        }
        if let Some(previous) = self.commits[index] {
            if previous.boundary == boundary && previous.effect_id == effect_id {
                return Ok(CommitReceipt {
                    key,
                    marker_id,
                    boundary,
                    effect_id,
                });
            }
            return Err(CommitError::Transaction(
                TransactionError::ConflictingCommit,
            ));
        }
        if self.commits[..index].iter().any(Option::is_none) {
            return Err(CommitError::Transaction(
                TransactionError::OutOfOrderCommitMarker,
            ));
        }
        if self.wait.asserted || self.wait.external_wait_pending {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if self.descriptor.operation == BusOperation::IoWrite
            && (self.wait.automatic_tw_count != 1 || self.wait.sample_count < 2)
        {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Ready
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }

        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(apply)) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                self.fail_ambiguous(
                    AMBIGUOUS_EFFECT_FAILURE_CODE,
                    EffectIdentity {
                        kind: EffectKind::Commit,
                        marker_id,
                    },
                );
                return Err(CommitError::Effect(error));
            }
            Err(payload) => {
                self.fail_ambiguous(
                    AMBIGUOUS_EFFECT_FAILURE_CODE,
                    EffectIdentity {
                        kind: EffectKind::Commit,
                        marker_id,
                    },
                );
                std::panic::resume_unwind(payload);
            }
        }
        self.commits[index] = Some(CommitRecord {
            marker_id,
            boundary,
            effect_id,
        });
        self.refresh_state();
        Ok(CommitReceipt {
            key,
            marker_id,
            boundary,
            effect_id,
        })
    }

    /// Record one infallible, indivisible device effect. Panics are still
    /// treated as ambiguous and block automatic retry/recovery.
    pub fn commit_infallible<F>(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        effect_id: u64,
        apply: F,
    ) -> Result<CommitReceipt, CommitError<core::convert::Infallible>>
    where
        F: FnOnce(),
    {
        self.commit_with(key, marker_id, boundary, effect_id, || {
            apply();
            Ok(())
        })
    }

    /// Stage a write against a cloned device state. The closure must not
    /// mutate captured/external state; it may mutate only the supplied clone.
    /// The original state and COMMIT marker publish only after every subeffect
    /// succeeds. An error leaves a known-no-effect Failed transaction requiring
    /// owner recovery.
    pub fn commit_staged<S, E, F>(
        &mut self,
        key: TransactionKey,
        staged: StagedCommit,
        device_state: &mut S,
        apply: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        S: Clone,
        F: FnOnce(&mut S) -> Result<(), E>,
    {
        let StagedCommit {
            marker_id,
            boundary,
            effect_id,
            failure_code,
        } = staged;
        self.validate_key(key).map_err(CommitError::Transaction)?;
        let (index, plan) =
            self.descriptor
                .commit_plan(marker_id)
                .ok_or(CommitError::Transaction(
                    TransactionError::UnknownCommitMarker,
                ))?;
        if plan.boundary != boundary {
            return Err(CommitError::Transaction(TransactionError::WrongBoundary));
        }
        if let Some(previous) = self.commits[index] {
            if previous.boundary == boundary && previous.effect_id == effect_id {
                return Ok(CommitReceipt {
                    key,
                    marker_id,
                    boundary,
                    effect_id,
                });
            }
            return Err(CommitError::Transaction(
                TransactionError::ConflictingCommit,
            ));
        }
        if self.commits[..index].iter().any(Option::is_none) {
            return Err(CommitError::Transaction(
                TransactionError::OutOfOrderCommitMarker,
            ));
        }
        if self.wait.asserted || self.wait.external_wait_pending {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if self.descriptor.operation == BusOperation::IoWrite
            && (self.wait.automatic_tw_count != 1 || self.wait.sample_count < 2)
        {
            return Err(CommitError::Transaction(TransactionError::Blocked));
        }
        if !matches!(
            self.state,
            TransactionState::InProgress | TransactionState::Ready
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }
        let mut staged = device_state.clone();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| apply(&mut staged))) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                self.fail(failure_code).map_err(CommitError::Transaction)?;
                return Err(CommitError::Effect(error));
            }
            Err(payload) => {
                self.fail(failure_code).map_err(CommitError::Transaction)?;
                std::panic::resume_unwind(payload);
            }
        }
        self.commits[index] = Some(CommitRecord {
            marker_id,
            boundary,
            effect_id,
        });
        std::mem::swap(device_state, &mut staged);
        self.refresh_state();
        Ok(CommitReceipt {
            key,
            marker_id,
            boundary,
            effect_id,
        })
    }

    pub fn complete(&mut self) -> Result<(), TransactionError> {
        match self.state {
            TransactionState::Completed => Ok(()),
            TransactionState::Ready => {
                self.state = TransactionState::Completed;
                Ok(())
            }
            TransactionState::Waiting => Err(TransactionError::Blocked),
            _ => Err(TransactionError::IncompleteTransaction),
        }
    }

    /// Local ledger cancellation policy only. Callers must obtain global A(E)
    /// admission from the machine coordinator before using this transition.
    pub fn cancel(&mut self) -> Result<(), TransactionError> {
        match self.state {
            TransactionState::Cancelled => return Ok(()),
            TransactionState::Completed | TransactionState::Failed => {
                return Err(TransactionError::InvalidState);
            }
            _ => {}
        }
        for index in 0..MAX_MARKERS {
            if self.samples[index].is_some() {
                match self.descriptor.sample_reversibility[index] {
                    Some(EffectReversibility::Reversible) => {}
                    Some(EffectReversibility::Irreversible) => {
                        return Err(TransactionError::LateInput);
                    }
                    Some(EffectReversibility::Unknown) | None => {
                        return Err(TransactionError::Blocked);
                    }
                }
            }
            if self.commits[index].is_some() {
                match self.descriptor.commit_reversibility[index] {
                    Some(EffectReversibility::Reversible) => {}
                    Some(EffectReversibility::Irreversible) => {
                        return Err(TransactionError::LateInput);
                    }
                    Some(EffectReversibility::Unknown) | None => {
                        return Err(TransactionError::Blocked);
                    }
                }
            }
        }
        self.state = TransactionState::Cancelled;
        Ok(())
    }

    /// Record a known failure that did not mutate externally owned device state.
    pub fn fail(&mut self, failure_code: u16) -> Result<(), TransactionError> {
        if self.state == TransactionState::Failed {
            return if self.failure_code == Some(failure_code) && self.ambiguous_effect.is_none() {
                Ok(())
            } else {
                Err(TransactionError::InvalidState)
            };
        }
        if matches!(
            self.state,
            TransactionState::Completed | TransactionState::Cancelled
        ) {
            return Err(TransactionError::InvalidState);
        }
        self.failure_code = Some(failure_code);
        self.ambiguous_effect = None;
        self.state = TransactionState::Failed;
        Ok(())
    }

    fn fail_ambiguous(&mut self, failure_code: u16, effect: EffectIdentity) {
        self.failure_code = Some(failure_code);
        self.ambiguous_effect = Some(effect);
        self.state = TransactionState::Failed;
    }

    /// Explicit owner recovery changes control state only. The owner must resume
    /// the first pending marker; the already-applied prefix is never replayed.
    pub fn recover(&mut self, owner: u64) -> Result<(), TransactionError> {
        if owner != self.descriptor.key.owner {
            return Err(TransactionError::OwnerMismatch);
        }
        if self.state != TransactionState::Failed {
            return Err(TransactionError::InvalidState);
        }
        if self.ambiguous_effect.is_some() {
            return Err(TransactionError::AmbiguousEffect);
        }
        self.last_failure_code = self.failure_code;
        self.failure_code = None;
        self.state = TransactionState::InProgress;
        self.refresh_state();
        Ok(())
    }

    pub const fn ambiguous_effect(&self) -> Option<EffectIdentity> {
        self.ambiguous_effect
    }

    pub const fn last_failure_code(&self) -> Option<u16> {
        self.last_failure_code
    }

    pub const fn failure_code(&self) -> Option<u16> {
        self.failure_code
    }

    pub const fn snapshot(&self) -> BusTransactionSnapshot {
        BusTransactionSnapshot {
            descriptor: self.descriptor,
            state: self.state,
            wait: self.wait,
            samples: self.samples,
            commits: self.commits,
            failure_code: self.failure_code,
            last_failure_code: self.last_failure_code,
            ambiguous_effect: self.ambiguous_effect,
        }
    }

    /// Construct a completed uninterrupted M1 opcode-fetch transaction directly
    /// without intermediate state transitions. Produces the exact same tokens
    /// and snapshot as `new -> begin -> record_wait_sample(false) -> sample -> complete`.
    #[inline]
    pub fn completed_uninterrupted_opcode_fetch(
        key: TransactionKey,
        address: u16,
        wait_source: WaitSource,
        opcode: u8,
    ) -> Result<(WaitObservation, BusSample, BusTransactionSnapshot), TransactionError> {
        if wait_source == WaitSource::AutomaticTw {
            return Err(TransactionError::InvalidWaitSource);
        }
        let descriptor = TransactionDescriptor::opcode_fetch(key, address)?;
        let wait_obs = WaitObservation {
            key,
            sample_id: 0,
            source: wait_source,
            boundary: WaitBoundary::T2Falling,
            asserted: false,
        };
        let value = u64::from(opcode);
        let sample = BusSample {
            key,
            marker_id: 0,
            boundary: BusBoundary::M1OpcodeT3,
            value,
        };
        let snapshot = BusTransactionSnapshot {
            descriptor,
            state: TransactionState::Completed,
            wait: WaitState {
                sample_count: 1,
                last_sample: Some(WaitSampleRecord {
                    sample_id: 0,
                    source: wait_source,
                    boundary: WaitBoundary::T2Falling,
                    asserted: false,
                }),
                asserted: false,
                t2_wait_asserted: false,
                external_wait_pending: false,
                automatic_tw_count: 0,
            },
            samples: [
                Some(SampleRecord {
                    marker_id: 0,
                    boundary: BusBoundary::M1OpcodeT3,
                    value,
                }),
                None,
                None,
                None,
            ],
            commits: [None; MAX_MARKERS],
            failure_code: None,
            last_failure_code: None,
            ambiguous_effect: None,
        };
        Ok((wait_obs, sample, snapshot))
    }

    /// Construct a completed uninterrupted MemoryRead transaction directly.
    #[inline]
    pub fn completed_uninterrupted_memory_read(
        key: TransactionKey,
        address: u16,
        wait_source: WaitSource,
        value: u8,
    ) -> Result<(WaitObservation, BusSample, BusTransactionSnapshot), TransactionError> {
        if wait_source == WaitSource::AutomaticTw {
            return Err(TransactionError::InvalidWaitSource);
        }
        let descriptor = TransactionDescriptor::memory_read(key, address)?;
        let wait_obs = WaitObservation {
            key,
            sample_id: 0,
            source: wait_source,
            boundary: WaitBoundary::T2Falling,
            asserted: false,
        };
        let value_u64 = u64::from(value);
        let sample = BusSample {
            key,
            marker_id: 0,
            boundary: BusBoundary::MemoryReadT3,
            value: value_u64,
        };
        let snapshot = BusTransactionSnapshot {
            descriptor,
            state: TransactionState::Completed,
            wait: WaitState {
                sample_count: 1,
                last_sample: Some(WaitSampleRecord {
                    sample_id: 0,
                    source: wait_source,
                    boundary: WaitBoundary::T2Falling,
                    asserted: false,
                }),
                asserted: false,
                t2_wait_asserted: false,
                external_wait_pending: false,
                automatic_tw_count: 0,
            },
            samples: [
                Some(SampleRecord {
                    marker_id: 0,
                    boundary: BusBoundary::MemoryReadT3,
                    value: value_u64,
                }),
                None,
                None,
                None,
            ],
            commits: [None; MAX_MARKERS],
            failure_code: None,
            last_failure_code: None,
            ambiguous_effect: None,
        };
        Ok((wait_obs, sample, snapshot))
    }

    /// Construct a completed uninterrupted infallible MemoryWrite transaction directly.
    #[inline]
    pub fn completed_uninterrupted_memory_write_infallible<F>(
        key: TransactionKey,
        address: u16,
        data: u8,
        effect_id: u64,
        wait_source: WaitSource,
        apply_effect: F,
    ) -> Result<(WaitObservation, CommitReceipt, BusTransactionSnapshot), TransactionError>
    where
        F: FnOnce(),
    {
        if wait_source == WaitSource::AutomaticTw {
            return Err(TransactionError::InvalidWaitSource);
        }
        let descriptor = TransactionDescriptor::memory_write(key, address, data)?;
        apply_effect();
        let wait_obs = WaitObservation {
            key,
            sample_id: 0,
            source: wait_source,
            boundary: WaitBoundary::T2Falling,
            asserted: false,
        };
        let receipt = CommitReceipt {
            key,
            marker_id: 0,
            boundary: BusBoundary::MemoryWriteWrDeassert,
            effect_id,
        };
        let snapshot = BusTransactionSnapshot {
            descriptor,
            state: TransactionState::Completed,
            wait: WaitState {
                sample_count: 1,
                last_sample: Some(WaitSampleRecord {
                    sample_id: 0,
                    source: wait_source,
                    boundary: WaitBoundary::T2Falling,
                    asserted: false,
                }),
                asserted: false,
                t2_wait_asserted: false,
                external_wait_pending: false,
                automatic_tw_count: 0,
            },
            samples: [None; MAX_MARKERS],
            commits: [
                Some(CommitRecord {
                    marker_id: 0,
                    boundary: BusBoundary::MemoryWriteWrDeassert,
                    effect_id,
                }),
                None,
                None,
                None,
            ],
            failure_code: None,
            last_failure_code: None,
            ambiguous_effect: None,
        };
        Ok((wait_obs, receipt, snapshot))
    }

    /// Construct a completed uninterrupted 4-T-state infallible IoWrite transaction directly
    /// (T1 -> T2[no WAIT] -> TwAutomatic[no WAIT] -> T3[commit at IoWriteOperationCompletion]).
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn completed_uninterrupted_io_write_infallible<F>(
        key: TransactionKey,
        port_address: u16,
        data: u8,
        effect_id: u64,
        commit_plan: CommitPlan,
        wait_source: WaitSource,
        apply_effect: F,
    ) -> Result<
        (
            WaitObservation,
            WaitObservation,
            CommitReceipt,
            BusTransactionSnapshot,
        ),
        TransactionError,
    >
    where
        F: FnOnce(),
    {
        if wait_source == WaitSource::AutomaticTw {
            return Err(TransactionError::InvalidWaitSource);
        }
        if commit_plan.marker_id != 0
            || commit_plan.boundary != BusBoundary::IoWriteOperationCompletion
        {
            return Err(TransactionError::WrongBoundary);
        }
        let descriptor = TransactionDescriptor::io_write(key, port_address, data, commit_plan)?;
        apply_effect();
        let wait_obs_t2 = WaitObservation {
            key,
            sample_id: 0,
            source: wait_source,
            boundary: WaitBoundary::T2Falling,
            asserted: false,
        };
        let wait_obs_tw = WaitObservation {
            key,
            sample_id: 1,
            source: wait_source,
            boundary: WaitBoundary::TwFalling,
            asserted: false,
        };
        let receipt = CommitReceipt {
            key,
            marker_id: 0,
            boundary: BusBoundary::IoWriteOperationCompletion,
            effect_id,
        };
        let snapshot = BusTransactionSnapshot {
            descriptor,
            state: TransactionState::Completed,
            wait: WaitState {
                sample_count: 2,
                last_sample: Some(WaitSampleRecord {
                    sample_id: 1,
                    source: wait_source,
                    boundary: WaitBoundary::TwFalling,
                    asserted: false,
                }),
                asserted: false,
                t2_wait_asserted: false,
                external_wait_pending: false,
                automatic_tw_count: 1,
            },
            samples: [None; MAX_MARKERS],
            commits: [
                Some(CommitRecord {
                    marker_id: 0,
                    boundary: BusBoundary::IoWriteOperationCompletion,
                    effect_id,
                }),
                None,
                None,
                None,
            ],
            failure_code: None,
            last_failure_code: None,
            ambiguous_effect: None,
        };
        Ok((wait_obs_t2, wait_obs_tw, receipt, snapshot))
    }

    pub fn restore(snapshot: BusTransactionSnapshot) -> Result<Self, TransactionError> {
        if !snapshot_is_valid(&snapshot) {
            return Err(TransactionError::SnapshotIncompatible);
        }
        Ok(Self {
            descriptor: snapshot.descriptor,
            state: snapshot.state,
            wait: snapshot.wait,
            samples: snapshot.samples,
            commits: snapshot.commits,
            failure_code: snapshot.failure_code,
            last_failure_code: snapshot.last_failure_code,
            ambiguous_effect: snapshot.ambiguous_effect,
        })
    }

    fn validate_key(&self, key: TransactionKey) -> Result<(), TransactionError> {
        if key == self.descriptor.key {
            Ok(())
        } else {
            Err(TransactionError::StaleTransaction)
        }
    }

    fn refresh_state(&mut self) {
        if matches!(
            self.state,
            TransactionState::Completed | TransactionState::Cancelled | TransactionState::Failed
        ) {
            return;
        }
        let io_automatic_tw_pending = matches!(
            self.descriptor.operation,
            BusOperation::IoRead | BusOperation::IoWrite
        ) && (self.wait.automatic_tw_count == 0
            || self.wait.sample_count < 2);
        let intack_automatic_tw_pending = self.descriptor.operation
            == BusOperation::InterruptAcknowledge
            && (self.wait.automatic_tw_count < 2 || self.wait.sample_count < 3);
        if self.wait.asserted
            || self.wait.external_wait_pending
            || io_automatic_tw_pending
            || intack_automatic_tw_pending
        {
            self.state = TransactionState::Waiting;
        } else if self.all_markers_complete() {
            self.state = TransactionState::Ready;
        } else {
            self.state = TransactionState::InProgress;
        }
    }

    fn all_markers_complete(&self) -> bool {
        self.samples
            .iter()
            .filter(|record| record.is_some())
            .count()
            == self.descriptor.sample_count as usize
            && self
                .commits
                .iter()
                .filter(|record| record.is_some())
                .count()
                == self.descriptor.commit_count as usize
    }
}

fn snapshot_is_valid(snapshot: &BusTransactionSnapshot) -> bool {
    if !snapshot.descriptor.plans_valid() {
        return false;
    }
    if let Some(effect) = snapshot.ambiguous_effect {
        if snapshot.failure_code != Some(AMBIGUOUS_EFFECT_FAILURE_CODE) {
            return false;
        }
        let pending_marker_exists = match effect.kind {
            EffectKind::Sample => snapshot
                .descriptor
                .sample_plan(effect.marker_id)
                .is_some_and(|(index, _)| {
                    snapshot.samples[index].is_none()
                        && snapshot.samples[..index].iter().all(Option::is_some)
                }),
            EffectKind::Commit => snapshot
                .descriptor
                .commit_plan(effect.marker_id)
                .is_some_and(|(index, _)| {
                    snapshot.commits[index].is_none()
                        && snapshot.commits[..index].iter().all(Option::is_some)
                }),
        };
        if !pending_marker_exists {
            return false;
        }
    }

    let io_operation = matches!(
        snapshot.descriptor.operation,
        BusOperation::IoRead | BusOperation::IoWrite
    );
    let intack_operation = snapshot.descriptor.operation == BusOperation::InterruptAcknowledge;
    if (io_operation && snapshot.wait.automatic_tw_count > 1)
        || (intack_operation && snapshot.wait.automatic_tw_count > 2)
        || (!io_operation && !intack_operation && snapshot.wait.automatic_tw_count != 0)
        || (snapshot.wait.automatic_tw_count > 0
            && snapshot.wait.sample_count < u32::from(snapshot.wait.automatic_tw_count) + 1)
        || (io_operation && snapshot.wait.sample_count > 1 && snapshot.wait.automatic_tw_count != 1)
        || (intack_operation
            && snapshot.wait.sample_count > 2
            && snapshot.wait.automatic_tw_count != 2)
    {
        return false;
    }

    if snapshot.wait.sample_count == 0 {
        if snapshot.wait.last_sample.is_some()
            || snapshot.wait.asserted
            || snapshot.wait.t2_wait_asserted
            || snapshot.wait.external_wait_pending
        {
            return false;
        }
    } else {
        let Some(last) = snapshot.wait.last_sample else {
            return false;
        };
        if last.sample_id.checked_add(1) != Some(snapshot.wait.sample_count)
            || last.asserted != snapshot.wait.asserted
            || last.source == WaitSource::AutomaticTw
            || (last.sample_id == 0 && last.boundary != WaitBoundary::T2Falling)
            || (last.sample_id > 0 && last.boundary != WaitBoundary::TwFalling)
        {
            return false;
        }
        if last.sample_id == 0 {
            if snapshot.wait.t2_wait_asserted != last.asserted
                || snapshot.wait.external_wait_pending
                    != (!io_operation && !intack_operation && last.asserted)
            {
                return false;
            }
        } else if io_operation && last.sample_id == 1 {
            if snapshot.wait.automatic_tw_count != 1
                || snapshot.wait.external_wait_pending != last.asserted
            {
                return false;
            }
        } else if intack_operation && last.sample_id == 1 {
            if snapshot.wait.automatic_tw_count != 1 || snapshot.wait.external_wait_pending {
                return false;
            }
        } else if intack_operation && last.sample_id == 2 {
            if snapshot.wait.automatic_tw_count != 2
                || snapshot.wait.external_wait_pending != last.asserted
            {
                return false;
            }
        } else if snapshot.wait.external_wait_pending != last.asserted {
            return false;
        }
    }

    let mut sample_gap = false;
    let mut commit_gap = false;
    for index in 0..MAX_MARKERS {
        if snapshot.samples[index].is_none() {
            sample_gap = true;
        } else if sample_gap {
            return false;
        }
        if snapshot.commits[index].is_none() {
            commit_gap = true;
        } else if commit_gap {
            return false;
        }
        match (
            snapshot.descriptor.sample_plans[index],
            snapshot.samples[index],
        ) {
            (Some(plan), Some(record))
                if plan.marker_id == record.marker_id && plan.boundary == record.boundary => {}
            (Some(_), None) | (None, None) => {}
            _ => return false,
        }
        match (
            snapshot.descriptor.commit_plans[index],
            snapshot.commits[index],
        ) {
            (Some(plan), Some(record))
                if plan.marker_id == record.marker_id && plan.boundary == record.boundary => {}
            (Some(_), None) | (None, None) => {}
            _ => return false,
        }
    }

    let samples_complete = snapshot
        .samples
        .iter()
        .filter(|record| record.is_some())
        .count()
        == snapshot.descriptor.sample_count as usize;
    let commits_complete = snapshot
        .commits
        .iter()
        .filter(|record| record.is_some())
        .count()
        == snapshot.descriptor.commit_count as usize;
    let all_complete = samples_complete && commits_complete;
    let io_automatic_tw_pending =
        io_operation && (snapshot.wait.automatic_tw_count == 0 || snapshot.wait.sample_count < 2);
    let intack_automatic_tw_pending = intack_operation
        && (snapshot.wait.automatic_tw_count < 2 || snapshot.wait.sample_count < 3);
    let waiting = snapshot.wait.asserted
        || snapshot.wait.external_wait_pending
        || io_automatic_tw_pending
        || intack_automatic_tw_pending;
    let has_effects = snapshot.samples.iter().any(Option::is_some)
        || snapshot.commits.iter().any(Option::is_some);
    if io_operation
        && has_effects
        && (snapshot.wait.automatic_tw_count != 1 || snapshot.wait.sample_count < 2)
    {
        return false;
    }

    match snapshot.state {
        TransactionState::Created => {
            snapshot.wait.sample_count == 0
                && snapshot.wait.automatic_tw_count == 0
                && !waiting
                && !snapshot.samples.iter().any(Option::is_some)
                && !snapshot.commits.iter().any(Option::is_some)
                && snapshot.failure_code.is_none()
                && snapshot.last_failure_code.is_none()
                && snapshot.ambiguous_effect.is_none()
        }
        TransactionState::InProgress => {
            !waiting
                && !all_complete
                && snapshot.failure_code.is_none()
                && snapshot.ambiguous_effect.is_none()
        }
        TransactionState::Waiting => {
            waiting && snapshot.failure_code.is_none() && snapshot.ambiguous_effect.is_none()
        }
        TransactionState::Ready => {
            !waiting
                && all_complete
                && snapshot.failure_code.is_none()
                && snapshot.ambiguous_effect.is_none()
        }
        TransactionState::Completed => {
            !waiting
                && all_complete
                && snapshot.failure_code.is_none()
                && snapshot.ambiguous_effect.is_none()
        }
        TransactionState::Cancelled => {
            !waiting
                && snapshot.failure_code.is_none()
                && snapshot.ambiguous_effect.is_none()
                && (0..MAX_MARKERS).all(|index| {
                    (snapshot.samples[index].is_none()
                        || snapshot.descriptor.sample_reversibility[index]
                            == Some(EffectReversibility::Reversible))
                        && (snapshot.commits[index].is_none()
                            || snapshot.descriptor.commit_reversibility[index]
                                == Some(EffectReversibility::Reversible))
                })
        }
        TransactionState::Failed => snapshot.failure_code.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BusBoundary, BusOperation, CommitError, CommitPlan, EffectIdentity, EffectKind,
        EffectPolicyPlan, EffectReversibility, EvidenceClass, PendingBusTransaction, SamplePlan,
        StagedCommit, StagedSample, TransactionDescriptor, TransactionError, TransactionKey,
        TransactionState, WaitBoundary, WaitSource,
    };
    use std::cell::Cell;
    use sun_device_contracts::{
        DeviceIdentity, DeviceRevision, EvidenceClass as DeviceEvidenceClass,
        IoCommitAuthorization, IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection,
        IoOperationId, IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
        IoReadEffectDisposition, IoReadEffectId, IoReadOperationContract, IoReadSampleBoundary,
        PortMatch, ProfileIdentity, SoftwareDeviceModelIdentity, TestEvidence,
    };

    fn key(generation: u64) -> TransactionKey {
        TransactionKey {
            owner: 7,
            id: 42,
            generation,
        }
    }

    fn io_authorization(generation: u64) -> IoCommitAuthorization {
        let selector = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-test-profile", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-test-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms1-test-hardware", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        );
        IoCommitAuthorization::test_fixture(
            selector,
            TestEvidence {
                digest: [0xA5; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://bus-core/bus-a07",
                source_revision: "fixture-v1",
                observation_scenario: Some("exact-port-write"),
            },
            IoCommitRuntimeIdentity::new(7, generation).unwrap(),
        )
        .unwrap()
    }

    fn io_read_authorization(
        generation: u64,
        port_address: u16,
        effect: IoReadEffectDisposition,
    ) -> IoReadAuthorization {
        let selector = IoReadAuthorizationSelector::new(
            ProfileIdentity::new("sms1-read-test-profile", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-read-test-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms-vdp-read-test", DeviceRevision::Exact(1)).unwrap(),
            IoOperationId::new("sms1.vdp.read-data-test").unwrap(),
            PortMatch::new(port_address, u16::MAX).unwrap(),
            IoReadOperationContract::new(
                IoReadSampleBoundary::T3Inference,
                effect,
                IoReadDriveDisposition::FullByteDriven,
            ),
        );
        IoReadAuthorization::test_fixture(
            selector,
            TestEvidence {
                digest: [0x6B; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://bus-core/io-read",
                source_revision: "fixture-read-v1",
                observation_scenario: Some("exact-port-read"),
            },
            IoCommitRuntimeIdentity::new(7, generation).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn io_write_authorization_is_bound_to_owner_and_generation() {
        let plan = CommitPlan {
            marker_id: 0,
            boundary: BusBoundary::IoWriteOperationCompletion,
            evidence: EvidenceClass::Observation,
            authorization: Some(io_authorization(3)),
        };
        assert!(plan.authorizes_io_write(key(3), 0x9F7F));
        assert!(!plan.authorizes_io_write(key(4), 0x9F7F));
        assert!(!plan.authorizes_io_write(
            TransactionKey {
                owner: 8,
                id: 42,
                generation: 3
            },
            0x9F7F,
        ));
        assert!(!plan.authorizes_io_write(key(3), 0x9F7E));
    }

    #[test]
    fn read_sample_is_exactly_once_and_keyed_by_generation() {
        let transaction_key = key(3);
        let descriptor = TransactionDescriptor::memory_read(transaction_key, 0xC000).unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();

        assert_eq!(
            transaction.sample(key(4), 0, BusBoundary::MemoryReadT3, 0x5A),
            Err(TransactionError::StaleTransaction)
        );
        assert_eq!(
            transaction.sample(transaction_key, 0, BusBoundary::M1OpcodeT3, 0x5A),
            Err(TransactionError::WrongBoundary)
        );
        assert_eq!(
            transaction
                .sample(transaction_key, 0, BusBoundary::MemoryReadT3, 0x5A)
                .unwrap()
                .value(),
            0x5A
        );
        assert_eq!(
            transaction
                .sample(transaction_key, 0, BusBoundary::MemoryReadT3, 0x5A)
                .unwrap()
                .value(),
            0x5A
        );
        assert_eq!(
            transaction.sample(transaction_key, 0, BusBoundary::MemoryReadT3, 0xA5),
            Err(TransactionError::ConflictingSample)
        );
        assert_eq!(transaction.sampled_value(0), Some(0x5A));
        assert_eq!(transaction.state(), TransactionState::Ready);
        transaction.complete().unwrap();
        assert_eq!(transaction.state(), TransactionState::Completed);
        assert_eq!(
            transaction
                .sample(transaction_key, 0, BusBoundary::MemoryReadT3, 0x5A)
                .unwrap()
                .value(),
            0x5A
        );
    }

    #[test]
    fn io_read_sample_with_is_rejected_without_invoking_closure() {
        let transaction_key = key(8);
        let descriptor = TransactionDescriptor::io_read_authorized(
            transaction_key,
            0xA5BE,
            io_read_authorization(8, 0xA5BE, IoReadEffectDisposition::NoStateMutation),
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        transaction.record_automatic_tw(transaction_key, 0).unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();

        let effects = Cell::new(0_u8);
        let before = transaction.snapshot();
        assert_eq!(
            transaction.sample_with(transaction_key, 0, BusBoundary::IoReadT3Inference, || {
                effects.set(effects.get() + 1);
                0x5A
            }),
            Err(TransactionError::Blocked)
        );
        assert_eq!(
            transaction.sample_with(transaction_key, 0, BusBoundary::IoReadT3Inference, || {
                effects.set(effects.get() + 1);
                0xEE
            }),
            Err(TransactionError::Blocked)
        );
        assert_eq!(effects.get(), 0);
        assert_eq!(transaction.snapshot(), before);
        assert_eq!(
            transaction.sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0x100),
            Err(TransactionError::Blocked)
        );
        assert_eq!(transaction.snapshot(), before);

        assert_eq!(
            transaction
                .sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0x5A)
                .unwrap()
                .value(),
            0x5A
        );
        assert_eq!(
            transaction.sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0xEE),
            Err(TransactionError::ConflictingSample)
        );
        assert_eq!(
            transaction
                .sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0x5A)
                .unwrap()
                .value(),
            0x5A
        );
    }

    #[test]
    fn io_read_descriptor_requires_matching_owner_generation_and_port() {
        let transaction_key = key(3);
        assert_eq!(
            TransactionDescriptor::io_read(transaction_key, 0x00BE),
            Err(TransactionError::Blocked)
        );
        assert_eq!(
            TransactionDescriptor::io_read_authorized(
                transaction_key,
                0x00BE,
                io_read_authorization(4, 0x00BE, IoReadEffectDisposition::NoStateMutation),
            ),
            Err(TransactionError::Blocked)
        );
        assert_eq!(
            TransactionDescriptor::io_read_authorized(
                transaction_key,
                0x00BF,
                io_read_authorization(3, 0x00BE, IoReadEffectDisposition::NoStateMutation),
            ),
            Err(TransactionError::Blocked)
        );
        let wrong_owner_token = IoReadAuthorization::test_fixture(
            IoReadAuthorizationSelector::new(
                ProfileIdentity::new("sms1-read-test-profile", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-read-test-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-read-test", DeviceRevision::Exact(1)).unwrap(),
                IoOperationId::new("sms1.vdp.read-data-test").unwrap(),
                PortMatch::new(0x00BE, u16::MAX).unwrap(),
                IoReadOperationContract::new(
                    IoReadSampleBoundary::T3Inference,
                    IoReadEffectDisposition::NoStateMutation,
                    IoReadDriveDisposition::FullByteDriven,
                ),
            ),
            TestEvidence {
                digest: [0x6B; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://bus-core/io-read",
                source_revision: "fixture-read-v1",
                observation_scenario: Some("exact-port-read"),
            },
            IoCommitRuntimeIdentity::new(8, 3).unwrap(),
        )
        .unwrap();
        assert_eq!(
            TransactionDescriptor::io_read_authorized(transaction_key, 0x00BE, wrong_owner_token),
            Err(TransactionError::Blocked)
        );
    }

    #[test]
    fn io_read_stateful_effect_requires_staged_sampling_and_retries_once() {
        let transaction_key = key(9);
        let port = 0x00BF;
        let authorization = io_read_authorization(
            9,
            port,
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("vdp-read-status-ack").unwrap(),
            },
        );
        let descriptor =
            TransactionDescriptor::io_read_authorized(transaction_key, port, authorization)
                .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        transaction.record_automatic_tw(transaction_key, 0).unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();

        assert_eq!(
            transaction.sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0xE0),
            Err(TransactionError::Blocked)
        );
        let mut device_state = 0_u8;
        assert!(matches!(
            transaction.sample_staged(
                transaction_key,
                StagedSample::new(0, BusBoundary::IoReadT3Inference, 0x3001),
                &mut device_state,
                |staged| {
                    *staged += 1;
                    Ok::<u64, ()>(0x100)
                },
            ),
            Err(CommitError::Transaction(TransactionError::Blocked))
        ));
        assert_eq!(device_state, 0);
        assert_eq!(transaction.sampled_value(0), None);

        let first = transaction
            .sample_staged(
                transaction_key,
                StagedSample::new(0, BusBoundary::IoReadT3Inference, 0x3001),
                &mut device_state,
                |staged| {
                    *staged += 1;
                    Ok::<u64, ()>(0xE0)
                },
            )
            .unwrap();
        let retry = transaction
            .sample_staged(
                transaction_key,
                StagedSample::new(0, BusBoundary::IoReadT3Inference, 0x3001),
                &mut device_state,
                |staged| {
                    *staged += 1;
                    Ok::<u64, ()>(0x00)
                },
            )
            .unwrap();

        assert_eq!(first, retry);
        assert_eq!(first.value(), 0xE0);
        assert_eq!(device_state, 1);
        assert_eq!(transaction.sampled_value(0), Some(0xE0));
    }

    #[test]
    fn io_read_stateless_contract_rejects_staged_sample_without_mutation() {
        let transaction_key = key(10);
        let port = 0x00BE;
        let descriptor = TransactionDescriptor::io_read_authorized(
            transaction_key,
            port,
            io_read_authorization(10, port, IoReadEffectDisposition::NoStateMutation),
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        transaction.record_automatic_tw(transaction_key, 0).unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();

        let mut device_state = 7_u8;
        let result = transaction.sample_staged(
            transaction_key,
            StagedSample::new(0, BusBoundary::IoReadT3Inference, 0x3002),
            &mut device_state,
            |staged| {
                *staged += 1;
                Ok::<u64, ()>(0x55)
            },
        );
        assert!(matches!(
            result,
            Err(CommitError::Transaction(TransactionError::Blocked))
        ));
        assert_eq!(device_state, 7);
        assert_eq!(transaction.sampled_value(0), None);
    }

    #[test]
    fn terminal_transactions_reject_wait_samples_without_mutation() {
        let cancelled_key = key(81);
        let cancelled_descriptor = TransactionDescriptor::io_read_authorized(
            cancelled_key,
            0x00BE,
            io_read_authorization(81, 0x00BE, IoReadEffectDisposition::NoStateMutation),
        )
        .unwrap();
        let mut cancelled = PendingBusTransaction::new(cancelled_descriptor).unwrap();
        cancelled.begin().unwrap();
        cancelled.cancel().unwrap();
        let cancelled_before = cancelled.snapshot();
        assert_eq!(
            cancelled.record_wait_sample(
                cancelled_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                true,
            ),
            Err(TransactionError::InvalidState)
        );
        assert_eq!(cancelled.snapshot(), cancelled_before);

        let failed_key = key(82);
        let failed_descriptor = TransactionDescriptor::io_read_authorized(
            failed_key,
            0x00BE,
            io_read_authorization(82, 0x00BE, IoReadEffectDisposition::NoStateMutation),
        )
        .unwrap();
        let mut failed = PendingBusTransaction::new(failed_descriptor).unwrap();
        failed.begin().unwrap();
        failed.fail(0x1001).unwrap();
        let failed_before = failed.snapshot();
        assert_eq!(
            failed.record_wait_sample(
                failed_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                true,
            ),
            Err(TransactionError::InvalidState)
        );
        assert_eq!(failed.snapshot(), failed_before);
    }

    #[test]
    fn memory_write_commit_applies_effect_once() {
        let transaction_key = key(1);
        let descriptor =
            TransactionDescriptor::memory_write(transaction_key, 0xC100, 0x77).unwrap();
        assert_eq!(descriptor.operation(), BusOperation::MemoryWrite);
        assert_eq!(descriptor.write_data(), Some(0x77));
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let effects = Cell::new(0_u8);

        let first_receipt = transaction
            .commit_infallible(
                transaction_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                900,
                || effects.set(effects.get() + 1),
            )
            .unwrap();
        let retry_receipt = transaction
            .commit_infallible(
                transaction_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                900,
                || effects.set(effects.get() + 1),
            )
            .unwrap();
        assert_eq!(first_receipt, retry_receipt);
        assert_eq!(first_receipt.key(), transaction_key);
        assert_eq!(first_receipt.marker_id(), 0);
        assert_eq!(first_receipt.boundary(), BusBoundary::MemoryWriteWrDeassert);
        assert_eq!(first_receipt.effect_id(), 900);

        assert_eq!(effects.get(), 1);
        assert!(transaction.is_committed(0));
        assert_eq!(transaction.state(), TransactionState::Ready);
        transaction.complete().unwrap();
        transaction
            .commit_with(
                transaction_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                900,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        assert_eq!(effects.get(), 1);
    }

    #[test]
    fn ambiguous_commit_failure_is_failed_and_cannot_be_retried_or_recovered() {
        let transaction_key = key(2);
        let descriptor =
            TransactionDescriptor::memory_write(transaction_key, 0xC200, 0x33).unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let effects = Cell::new(0_u8);

        let failed = transaction.commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            901,
            || {
                effects.set(effects.get() + 1);
                Err("device outcome unknown")
            },
        );
        assert!(matches!(
            failed,
            Err(CommitError::Effect("device outcome unknown"))
        ));
        assert_eq!(transaction.state(), TransactionState::Failed);
        assert_eq!(
            transaction.ambiguous_effect(),
            Some(EffectIdentity {
                kind: EffectKind::Commit,
                marker_id: 0
            })
        );
        assert_eq!(
            transaction.failure_code(),
            Some(super::AMBIGUOUS_EFFECT_FAILURE_CODE)
        );

        let mut restored = PendingBusTransaction::restore(transaction.snapshot()).unwrap();
        let retry = restored.commit_with(
            transaction_key,
            0,
            BusBoundary::MemoryWriteWrDeassert,
            901,
            || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            },
        );
        assert!(matches!(
            retry,
            Err(CommitError::Transaction(TransactionError::InvalidState))
        ));
        assert_eq!(effects.get(), 1);
        assert_eq!(
            restored.recover(transaction_key.owner),
            Err(TransactionError::AmbiguousEffect)
        );
    }

    #[test]
    fn staged_commit_failure_preserves_state_and_owner_recovery_resumes_suffix() {
        let transaction_key = key(20);
        let descriptor = TransactionDescriptor::new(
            transaction_key,
            BusOperation::MemoryWrite,
            0xC200,
            Some(0x33),
            &[],
            &[
                CommitPlan {
                    marker_id: 4,
                    boundary: BusBoundary::DeviceSpecific(4),
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                },
                CommitPlan {
                    marker_id: 9,
                    boundary: BusBoundary::DeviceSpecific(9),
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                },
            ],
            false,
        )
        .unwrap()
        .with_effect_policies(&[
            EffectPolicyPlan {
                kind: EffectKind::Commit,
                marker_id: 4,
                reversibility: EffectReversibility::Reversible,
            },
            EffectPolicyPlan {
                kind: EffectKind::Commit,
                marker_id: 9,
                reversibility: EffectReversibility::Irreversible,
            },
        ])
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let mut device_state = vec![0_u8];

        transaction
            .commit_staged(
                transaction_key,
                StagedCommit::new(4, BusBoundary::DeviceSpecific(4), 400, 0x42),
                &mut device_state,
                |state| {
                    state.push(1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        let failed = transaction.commit_staged(
            transaction_key,
            StagedCommit::new(9, BusBoundary::DeviceSpecific(9), 900, 0x43),
            &mut device_state,
            |state| {
                state.push(2);
                Err("staged device failure")
            },
        );
        assert!(matches!(
            failed,
            Err(CommitError::Effect("staged device failure"))
        ));
        assert_eq!(device_state, vec![0, 1]);
        assert!(transaction.is_committed(4));
        assert!(!transaction.is_committed(9));
        assert_eq!(transaction.state(), TransactionState::Failed);

        let snapshot = transaction.snapshot();
        let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
        assert_eq!(
            restored.recover(transaction_key.owner + 1),
            Err(TransactionError::OwnerMismatch)
        );
        restored.recover(transaction_key.owner).unwrap();
        restored
            .commit_staged(
                transaction_key,
                StagedCommit::new(9, BusBoundary::DeviceSpecific(9), 900, 0x43),
                &mut device_state,
                |state| {
                    state.push(2);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        assert_eq!(device_state, vec![0, 1, 2]);
        assert!(restored.is_committed(4));
        assert!(restored.is_committed(9));
        restored.complete().unwrap();
    }

    #[test]
    fn staged_sample_failure_is_atomic_and_requires_owner_recovery() {
        let transaction_key = key(21);
        let descriptor = TransactionDescriptor::memory_read(transaction_key, 0xC210).unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let mut device_state = vec![10_u8];

        let failed = transaction.sample_staged(
            transaction_key,
            StagedSample::new(0, BusBoundary::MemoryReadT3, 0x51),
            &mut device_state,
            |state| {
                state.push(99);
                Err::<u64, _>("read-side transform failed")
            },
        );
        assert!(matches!(
            failed,
            Err(CommitError::Effect("read-side transform failed"))
        ));
        assert_eq!(device_state, vec![10]);
        assert_eq!(transaction.state(), TransactionState::Failed);
        let mut restored = PendingBusTransaction::restore(transaction.snapshot()).unwrap();
        restored.recover(transaction_key.owner).unwrap();
        let sample = restored
            .sample_staged(
                transaction_key,
                StagedSample::new(0, BusBoundary::MemoryReadT3, 0x51),
                &mut device_state,
                |state| {
                    state.push(11);
                    Ok::<u64, ()>(0x5A)
                },
            )
            .unwrap();
        assert_eq!(sample.value(), 0x5A);
        assert_eq!(device_state, vec![10, 11]);
        assert_eq!(restored.sampled_value(0), Some(0x5A));
    }

    #[test]
    fn cancellation_uses_each_effect_reversibility_not_commit_presence() {
        let reversible_key = key(22);
        let reversible = TransactionDescriptor::new(
            reversible_key,
            BusOperation::MemoryWrite,
            0xC220,
            Some(0x44),
            &[],
            &[CommitPlan {
                marker_id: 3,
                boundary: BusBoundary::DeviceSpecific(3),
                evidence: EvidenceClass::Fact,
                authorization: None,
            }],
            false,
        )
        .unwrap()
        .with_effect_policies(&[EffectPolicyPlan {
            kind: EffectKind::Commit,
            marker_id: 3,
            reversibility: EffectReversibility::Reversible,
        }])
        .unwrap();
        let mut reversible_tx = PendingBusTransaction::new(reversible).unwrap();
        reversible_tx.begin().unwrap();
        reversible_tx
            .commit_with(
                reversible_key,
                3,
                BusBoundary::DeviceSpecific(3),
                300,
                || Ok::<(), ()>(()),
            )
            .unwrap();
        assert_eq!(reversible_tx.cancel(), Ok(()));

        let irreversible_key = key(23);
        let irreversible = TransactionDescriptor::new(
            irreversible_key,
            BusOperation::MemoryWrite,
            0xC230,
            Some(0x55),
            &[],
            &[CommitPlan {
                marker_id: 8,
                boundary: BusBoundary::DeviceSpecific(8),
                evidence: EvidenceClass::Fact,
                authorization: None,
            }],
            false,
        )
        .unwrap()
        .with_effect_policies(&[EffectPolicyPlan {
            kind: EffectKind::Commit,
            marker_id: 8,
            reversibility: EffectReversibility::Irreversible,
        }])
        .unwrap();
        let mut irreversible_tx = PendingBusTransaction::new(irreversible).unwrap();
        irreversible_tx.begin().unwrap();
        irreversible_tx
            .commit_with(
                irreversible_key,
                8,
                BusBoundary::DeviceSpecific(8),
                800,
                || Ok::<(), ()>(()),
            )
            .unwrap();
        assert_eq!(irreversible_tx.cancel(), Err(TransactionError::LateInput));

        let unknown_key = key(24);
        let unknown = TransactionDescriptor::memory_write(unknown_key, 0xC240, 0x66).unwrap();
        let mut unknown_tx = PendingBusTransaction::new(unknown).unwrap();
        unknown_tx.begin().unwrap();
        unknown_tx
            .commit_with(
                unknown_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                900,
                || Ok::<(), ()>(()),
            )
            .unwrap();
        assert_eq!(unknown_tx.cancel(), Err(TransactionError::Blocked));
    }

    #[test]
    fn external_fixture_wait_and_automatic_tw_remain_distinct() {
        let transaction_key = key(1);
        let descriptor = TransactionDescriptor::io_read_authorized(
            transaction_key,
            0x00BE,
            io_read_authorization(
                transaction_key.generation,
                0x00BE,
                IoReadEffectDisposition::NoStateMutation,
            ),
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();

        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::External,
                WaitBoundary::T2Falling,
                true,
            )
            .unwrap();
        assert_eq!(transaction.state(), TransactionState::Waiting);
        assert_eq!(
            transaction.sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0x11),
            Err(TransactionError::Blocked)
        );

        transaction.record_automatic_tw(transaction_key, 0).unwrap();
        assert_eq!(transaction.automatic_tw_count(), 1);
        transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::External,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        // The mandatory automatic TW satisfies the T2 wait request when
        // WAIT is released by the automatic-TW sample.
        assert_eq!(transaction.state(), TransactionState::InProgress);
        let sample = transaction
            .sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0x11)
            .unwrap();
        assert_eq!(sample.value(), 0x11);
        assert_eq!(transaction.wait_sample_count(), 2);
        assert_eq!(transaction.last_wait_source(), Some(WaitSource::External));

        assert_eq!(
            transaction.record_wait_sample(
                transaction_key,
                2,
                WaitSource::AutomaticTw,
                WaitBoundary::TwFalling,
                false
            ),
            Err(TransactionError::InvalidWaitSource)
        );

        let fixture_key = key(2);
        let fixture_descriptor = TransactionDescriptor::memory_read(fixture_key, 0x8001).unwrap();
        let mut fixture_transaction = PendingBusTransaction::new(fixture_descriptor).unwrap();
        fixture_transaction.begin().unwrap();
        fixture_transaction
            .record_wait_sample(
                fixture_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        assert_eq!(
            fixture_transaction.last_wait_source(),
            Some(WaitSource::Fixture)
        );
    }

    #[test]
    fn wait_asserted_during_automatic_io_tw_requests_external_tw() {
        let transaction_key = key(4);
        let descriptor = TransactionDescriptor::io_read_authorized(
            transaction_key,
            0x00BE,
            io_read_authorization(
                transaction_key.generation,
                0x00BE,
                IoReadEffectDisposition::NoStateMutation,
            ),
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::External,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        transaction.record_automatic_tw(transaction_key, 0).unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::External,
                WaitBoundary::TwFalling,
                true,
            )
            .unwrap();
        assert_eq!(transaction.state(), TransactionState::Waiting);
        assert!(transaction.external_wait_pending());

        transaction
            .record_wait_sample(
                transaction_key,
                2,
                WaitSource::External,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        assert_eq!(transaction.state(), TransactionState::InProgress);
        assert!(!transaction.external_wait_pending());
        assert!(
            transaction
                .sample(transaction_key, 0, BusBoundary::IoReadT3Inference, 0x22)
                .is_ok()
        );
    }

    #[test]
    fn wait_snapshot_restores_pending_transaction_without_resampling() {
        let transaction_key = key(5);
        let descriptor = TransactionDescriptor::memory_read(transaction_key, 0x9000).unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::External,
                WaitBoundary::T2Falling,
                true,
            )
            .unwrap();

        let restored = PendingBusTransaction::restore(transaction.snapshot()).unwrap();
        assert_eq!(restored.state(), TransactionState::Waiting);
        assert_eq!(restored.wait_sample_count(), 1);

        let mut restored = restored;
        restored
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::External,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        restored
            .sample(transaction_key, 0, BusBoundary::MemoryReadT3, 0xC3)
            .unwrap();
        restored.complete().unwrap();
        assert_eq!(restored.state(), TransactionState::Completed);
    }

    #[test]
    fn cancellation_after_irreversible_sample_is_rejected() {
        let transaction_key = key(1);
        let descriptor = TransactionDescriptor::memory_read(transaction_key, 0xA000)
            .unwrap()
            .with_effect_policies(&[EffectPolicyPlan {
                kind: EffectKind::Sample,
                marker_id: 0,
                reversibility: EffectReversibility::Irreversible,
            }])
            .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .sample(transaction_key, 0, BusBoundary::MemoryReadT3, 0x19)
            .unwrap();
        assert_eq!(transaction.cancel(), Err(TransactionError::LateInput));
    }

    #[test]
    fn descriptor_rejects_unresolved_boundaries_and_duplicate_markers() {
        let unresolved = TransactionDescriptor::new(
            key(1),
            BusOperation::MemoryRead,
            0x8000,
            None,
            &[SamplePlan {
                marker_id: 0,
                boundary: BusBoundary::Unresolved,
                evidence: EvidenceClass::Unknown,
            }],
            &[],
            false,
        );
        assert_eq!(unresolved, Err(TransactionError::InvalidDescriptor));

        let duplicate = TransactionDescriptor::new(
            key(1),
            BusOperation::MemoryRead,
            0x8000,
            None,
            &[
                SamplePlan {
                    marker_id: 0,
                    boundary: BusBoundary::MemoryReadT3,
                    evidence: EvidenceClass::Inference,
                },
                SamplePlan {
                    marker_id: 0,
                    boundary: BusBoundary::DeviceSpecific(1),
                    evidence: EvidenceClass::Fact,
                },
            ],
            &[],
            false,
        );
        assert_eq!(duplicate, Err(TransactionError::InvalidDescriptor));
    }

    #[test]
    fn snapshot_rejects_control_state_that_disagrees_with_markers() {
        let transaction_key = key(1);
        let descriptor = TransactionDescriptor::memory_read(transaction_key, 0x8000).unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let mut snapshot = transaction.snapshot();
        snapshot.state = TransactionState::Ready;
        assert_eq!(
            PendingBusTransaction::restore(snapshot),
            Err(TransactionError::SnapshotIncompatible)
        );
    }

    #[test]
    fn interrupt_acknowledge_requires_registered_authorization_not_an_arbitrary_sample_plan() {
        let unresolved = TransactionDescriptor::new(
            key(1),
            BusOperation::InterruptAcknowledge,
            0xFFFF,
            None,
            &[],
            &[],
            false,
        );
        assert_eq!(unresolved, Err(TransactionError::Blocked));

        let fabricated_device_boundary = TransactionDescriptor::new(
            key(1),
            BusOperation::InterruptAcknowledge,
            0xFFFF,
            None,
            &[SamplePlan {
                marker_id: 0,
                boundary: BusBoundary::DeviceSpecific(17),
                evidence: EvidenceClass::Fact,
            }],
            &[],
            false,
        );
        assert_eq!(fabricated_device_boundary, Err(TransactionError::Blocked));

        let inferred_vector_boundary = TransactionDescriptor::new(
            key(1),
            BusOperation::InterruptAcknowledge,
            0xFFFF,
            None,
            &[SamplePlan {
                marker_id: 0,
                boundary: BusBoundary::InterruptVectorT3,
                evidence: EvidenceClass::Inference,
            }],
            &[],
            false,
        );
        assert_eq!(inferred_vector_boundary, Err(TransactionError::Blocked));
    }

    #[test]
    fn failure_state_is_preserved_and_same_failure_is_idempotent() {
        let descriptor = TransactionDescriptor::memory_read(key(1), 0x8000).unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction.fail(0x21).unwrap();
        transaction.fail(0x21).unwrap();
        assert_eq!(transaction.failure_code(), Some(0x21));
        assert_eq!(transaction.state(), TransactionState::Failed);
        assert_eq!(transaction.fail(0x22), Err(TransactionError::InvalidState));
        let restored = PendingBusTransaction::restore(transaction.snapshot()).unwrap();
        assert_eq!(restored.failure_code(), Some(0x21));
    }

    #[test]
    fn commit_plan_is_not_confused_with_sample_plan() {
        let transaction_key = key(1);
        let descriptor = TransactionDescriptor::new(
            transaction_key,
            BusOperation::MemoryWrite,
            0xC000,
            Some(0x42),
            &[],
            &[CommitPlan {
                marker_id: 3,
                boundary: BusBoundary::MemoryWriteWrDeassert,
                evidence: EvidenceClass::Fact,
                authorization: None,
            }],
            false,
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        assert_eq!(
            transaction.sample(transaction_key, 3, BusBoundary::MemoryWriteWrDeassert, 0),
            Err(TransactionError::UnknownSampleMarker)
        );
    }

    #[test]
    fn sample_markers_accept_only_ordered_prefix_and_retry_without_effect() {
        let transaction_key = key(91);
        let descriptor = TransactionDescriptor::new(
            transaction_key,
            BusOperation::MemoryRead,
            0x8000,
            None,
            &[
                SamplePlan {
                    marker_id: 7,
                    boundary: BusBoundary::DeviceSpecific(1),
                    evidence: EvidenceClass::Fact,
                },
                SamplePlan {
                    marker_id: 3,
                    boundary: BusBoundary::DeviceSpecific(2),
                    evidence: EvidenceClass::Fact,
                },
            ],
            &[],
            false,
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let effects = Cell::new(0_u8);

        assert_eq!(
            transaction.sample_with(transaction_key, 3, BusBoundary::DeviceSpecific(2), || {
                effects.set(effects.get() + 1);
                0x22
            },),
            Err(TransactionError::OutOfOrderSampleMarker)
        );
        assert_eq!(effects.get(), 0);

        let first = transaction
            .sample_with(transaction_key, 7, BusBoundary::DeviceSpecific(1), || {
                effects.set(effects.get() + 1);
                0x11
            })
            .unwrap();
        let retry = transaction
            .sample_with(transaction_key, 7, BusBoundary::DeviceSpecific(1), || {
                effects.set(effects.get() + 1);
                0xFF
            })
            .unwrap();
        assert_eq!(first, retry);
        assert_eq!(effects.get(), 1);

        let snapshot = transaction.snapshot();
        let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
        let second = restored
            .sample_with(transaction_key, 3, BusBoundary::DeviceSpecific(2), || {
                effects.set(effects.get() + 1);
                0x22
            })
            .unwrap();
        assert_eq!(second.value(), 0x22);
        assert_eq!(effects.get(), 2);
    }

    #[test]
    fn commit_markers_accept_only_ordered_prefix_before_effect() {
        let transaction_key = key(92);
        let descriptor = TransactionDescriptor::new(
            transaction_key,
            BusOperation::MemoryWrite,
            0x8000,
            Some(0xAA),
            &[],
            &[
                CommitPlan {
                    marker_id: 4,
                    boundary: BusBoundary::DeviceSpecific(3),
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                },
                CommitPlan {
                    marker_id: 9,
                    boundary: BusBoundary::DeviceSpecific(4),
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                },
            ],
            false,
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let effects = Cell::new(0_u8);

        assert!(matches!(
            transaction.commit_with(
                transaction_key,
                9,
                BusBoundary::DeviceSpecific(4),
                900,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            ),
            Err(CommitError::Transaction(
                TransactionError::OutOfOrderCommitMarker
            ))
        ));
        assert_eq!(effects.get(), 0);

        let first = transaction
            .commit_with(
                transaction_key,
                4,
                BusBoundary::DeviceSpecific(3),
                400,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        let retry = transaction
            .commit_with(
                transaction_key,
                4,
                BusBoundary::DeviceSpecific(3),
                400,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        assert_eq!(first, retry);
        assert_eq!(effects.get(), 1);

        let snapshot = transaction.snapshot();
        let mut restored = PendingBusTransaction::restore(snapshot).unwrap();
        restored
            .commit_with(
                transaction_key,
                9,
                BusBoundary::DeviceSpecific(4),
                900,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        assert_eq!(effects.get(), 2);
    }

    #[test]
    fn snapshot_rejects_sample_or_commit_ledger_with_a_gap() {
        let transaction_key = key(93);
        let descriptor = TransactionDescriptor::new(
            transaction_key,
            BusOperation::MemoryRead,
            0x8000,
            None,
            &[
                SamplePlan {
                    marker_id: 1,
                    boundary: BusBoundary::DeviceSpecific(1),
                    evidence: EvidenceClass::Fact,
                },
                SamplePlan {
                    marker_id: 2,
                    boundary: BusBoundary::DeviceSpecific(2),
                    evidence: EvidenceClass::Fact,
                },
            ],
            &[],
            false,
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .sample(transaction_key, 1, BusBoundary::DeviceSpecific(1), 0x11)
            .unwrap();

        let mut snapshot = transaction.snapshot();
        snapshot.samples[0] = None;
        snapshot.samples[1] = Some(super::SampleRecord {
            marker_id: 2,
            boundary: BusBoundary::DeviceSpecific(2),
            value: 0x22,
        });
        assert_eq!(
            PendingBusTransaction::restore(snapshot),
            Err(TransactionError::SnapshotIncompatible)
        );

        let commit_key = key(94);
        let commit_descriptor = TransactionDescriptor::new(
            commit_key,
            BusOperation::MemoryWrite,
            0x8001,
            Some(0x33),
            &[],
            &[
                CommitPlan {
                    marker_id: 5,
                    boundary: BusBoundary::DeviceSpecific(5),
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                },
                CommitPlan {
                    marker_id: 6,
                    boundary: BusBoundary::DeviceSpecific(6),
                    evidence: EvidenceClass::Fact,
                    authorization: None,
                },
            ],
            false,
        )
        .unwrap();
        let mut commit_transaction = PendingBusTransaction::new(commit_descriptor).unwrap();
        commit_transaction.begin().unwrap();
        commit_transaction
            .commit_with(commit_key, 5, BusBoundary::DeviceSpecific(5), 500, || {
                Ok::<(), ()>(())
            })
            .unwrap();
        let mut commit_snapshot = commit_transaction.snapshot();
        commit_snapshot.commits[0] = None;
        commit_snapshot.commits[1] = Some(super::CommitRecord {
            marker_id: 6,
            boundary: BusBoundary::DeviceSpecific(6),
            effect_id: 600,
        });
        assert_eq!(
            PendingBusTransaction::restore(commit_snapshot),
            Err(TransactionError::SnapshotIncompatible)
        );
    }
    fn sms1_intack_authorization(
        transaction_key: TransactionKey,
    ) -> sun_device_contracts::InterruptAcknowledgeAuthorization {
        let selector = sun_device_contracts::InterruptAcknowledgeAuthorizationSelector::new(
            sun_device_contracts::ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            sun_device_contracts::SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1)
                .unwrap(),
            sun_device_contracts::DeviceIdentity::new(
                "sms-physical-identity-unresolved",
                sun_device_contracts::DeviceRevision::Unknown,
            )
            .unwrap(),
            sun_device_contracts::IoOperationId::new("sms1.vdp.interrupt-acknowledge").unwrap(),
        );
        let runtime = sun_device_contracts::IoCommitRuntimeIdentity::new(
            transaction_key.owner,
            transaction_key.generation,
        )
        .unwrap();
        sun_device_contracts::resolve_software_compatibility_interrupt_acknowledge_authorization(
            selector, runtime,
        )
        .unwrap()
    }

    #[test]
    fn sms1_im1_intack_requires_two_automatic_tw_and_three_wait_observations() {
        let transaction_key = key(120);
        let authorization = sms1_intack_authorization(transaction_key);
        let descriptor = TransactionDescriptor::interrupt_acknowledge_authorized(
            transaction_key,
            0x1234,
            1,
            authorization,
        )
        .unwrap();
        assert_eq!(descriptor.operation(), BusOperation::InterruptAcknowledge);
        assert_eq!(descriptor.sample_count(), 0);
        assert_eq!(descriptor.commit_count(), 0);

        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        let t2 = transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::SoftwareProfile,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        assert_eq!(t2.sample_id(), 0);
        assert_eq!(transaction.automatic_tw_count(), 0);
        PendingBusTransaction::restore(transaction.snapshot()).unwrap();

        let tw1 = transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::SoftwareProfile,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        assert_eq!(tw1.sample_id(), 1);
        assert_eq!(transaction.automatic_tw_count(), 1);
        PendingBusTransaction::restore(transaction.snapshot()).unwrap();

        let tw2 = transaction
            .record_wait_sample(
                transaction_key,
                2,
                WaitSource::SoftwareProfile,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        assert_eq!(tw2.sample_id(), 2);
        assert_eq!(transaction.automatic_tw_count(), 2);
        assert_eq!(transaction.wait_sample_count(), 3);
        assert_eq!(transaction.state(), TransactionState::Ready);
        transaction.complete().unwrap();
        assert_eq!(
            PendingBusTransaction::restore(transaction.snapshot())
                .unwrap()
                .state(),
            TransactionState::Completed
        );
    }

    #[test]
    fn sms1_intack_wait_asserted_at_tw2_extends_until_a_released_sample() {
        let transaction_key = key(121);
        let descriptor = TransactionDescriptor::interrupt_acknowledge_authorized(
            transaction_key,
            0x4567,
            1,
            sms1_intack_authorization(transaction_key),
        )
        .unwrap();
        let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
        transaction.begin().unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::External,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::External,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        transaction
            .record_wait_sample(
                transaction_key,
                2,
                WaitSource::External,
                WaitBoundary::TwFalling,
                true,
            )
            .unwrap();
        assert_eq!(transaction.state(), TransactionState::Waiting);
        assert!(transaction.external_wait_pending());

        transaction
            .record_wait_sample(
                transaction_key,
                3,
                WaitSource::External,
                WaitBoundary::TwFalling,
                true,
            )
            .unwrap();
        assert_eq!(transaction.state(), TransactionState::Waiting);
        transaction
            .record_wait_sample(
                transaction_key,
                4,
                WaitSource::External,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        assert_eq!(transaction.state(), TransactionState::Ready);
        assert_eq!(transaction.automatic_tw_count(), 2);
        assert_eq!(transaction.wait_sample_count(), 5);
    }

    #[test]
    fn intack_without_profile_authorization_or_with_im0_is_blocked() {
        let transaction_key = key(122);
        assert_eq!(
            TransactionDescriptor::new(
                transaction_key,
                BusOperation::InterruptAcknowledge,
                0x0000,
                None,
                &[],
                &[],
                false,
            ),
            Err(TransactionError::Blocked)
        );
        assert_eq!(
            TransactionDescriptor::interrupt_acknowledge_authorized(
                transaction_key,
                0x0000,
                0,
                sms1_intack_authorization(transaction_key),
            ),
            Err(TransactionError::Blocked)
        );
    }

    #[test]
    fn intack_wait_seen_at_t2_or_tw1_is_satisfied_by_mandatory_tw_states() {
        for (t2_asserted, tw1_asserted) in [(true, false), (false, true)] {
            let transaction_key = key(if t2_asserted { 123 } else { 124 });
            let descriptor = TransactionDescriptor::interrupt_acknowledge_authorized(
                transaction_key,
                0x2345,
                1,
                sms1_intack_authorization(transaction_key),
            )
            .unwrap();
            let mut transaction = PendingBusTransaction::new(descriptor).unwrap();
            transaction.begin().unwrap();
            transaction
                .record_wait_sample(
                    transaction_key,
                    0,
                    WaitSource::External,
                    WaitBoundary::T2Falling,
                    t2_asserted,
                )
                .unwrap();
            PendingBusTransaction::restore(transaction.snapshot()).unwrap();
            transaction
                .record_wait_sample(
                    transaction_key,
                    1,
                    WaitSource::External,
                    WaitBoundary::TwFalling,
                    tw1_asserted,
                )
                .unwrap();
            PendingBusTransaction::restore(transaction.snapshot()).unwrap();
            transaction
                .record_wait_sample(
                    transaction_key,
                    2,
                    WaitSource::External,
                    WaitBoundary::TwFalling,
                    false,
                )
                .unwrap();
            assert_eq!(transaction.state(), TransactionState::Ready);
            assert!(!transaction.external_wait_pending());
            assert_eq!(transaction.automatic_tw_count(), 2);
        }
    }

    #[test]
    fn uninterrupted_constructors_match_stepped_lifecycle_bit_for_bit() {
        let key = TransactionKey {
            owner: 9,
            id: 42,
            generation: 3,
        };

        // 1. Opcode fetch (M1)
        let mut stepped_m1 =
            PendingBusTransaction::new(TransactionDescriptor::opcode_fetch(key, 0x1234).unwrap())
                .unwrap();
        stepped_m1.begin().unwrap();
        let stepped_m1_wait = stepped_m1
            .record_wait_sample(key, 0, WaitSource::External, WaitBoundary::T2Falling, false)
            .unwrap();
        let stepped_m1_sample = stepped_m1
            .sample(key, 0, BusBoundary::M1OpcodeT3, 0xED)
            .unwrap();
        stepped_m1.complete().unwrap();

        let (fast_m1_wait, fast_m1_sample, fast_m1_snapshot) =
            PendingBusTransaction::completed_uninterrupted_opcode_fetch(
                key,
                0x1234,
                WaitSource::External,
                0xED,
            )
            .unwrap();
        assert_eq!(fast_m1_wait, stepped_m1_wait);
        assert_eq!(fast_m1_sample, stepped_m1_sample);
        assert_eq!(fast_m1_snapshot, stepped_m1.snapshot());
        assert_eq!(
            PendingBusTransaction::restore(fast_m1_snapshot)
                .unwrap()
                .snapshot(),
            stepped_m1.snapshot()
        );
        assert_eq!(
            PendingBusTransaction::completed_uninterrupted_opcode_fetch(
                key,
                0x1234,
                WaitSource::AutomaticTw,
                0xED,
            ),
            Err(TransactionError::InvalidWaitSource)
        );

        // 2. Memory read
        let mut stepped_rd =
            PendingBusTransaction::new(TransactionDescriptor::memory_read(key, 0xC001).unwrap())
                .unwrap();
        stepped_rd.begin().unwrap();
        let stepped_rd_wait = stepped_rd
            .record_wait_sample(key, 0, WaitSource::Fixture, WaitBoundary::T2Falling, false)
            .unwrap();
        let stepped_rd_sample = stepped_rd
            .sample(key, 0, BusBoundary::MemoryReadT3, 0x5A)
            .unwrap();
        stepped_rd.complete().unwrap();

        let (fast_rd_wait, fast_rd_sample, fast_rd_snapshot) =
            PendingBusTransaction::completed_uninterrupted_memory_read(
                key,
                0xC001,
                WaitSource::Fixture,
                0x5A,
            )
            .unwrap();
        assert_eq!(fast_rd_wait, stepped_rd_wait);
        assert_eq!(fast_rd_sample, stepped_rd_sample);
        assert_eq!(fast_rd_snapshot, stepped_rd.snapshot());
        assert_eq!(
            PendingBusTransaction::restore(fast_rd_snapshot)
                .unwrap()
                .snapshot(),
            stepped_rd.snapshot()
        );
        assert_eq!(
            PendingBusTransaction::completed_uninterrupted_memory_read(
                key,
                0xC001,
                WaitSource::AutomaticTw,
                0x5A,
            ),
            Err(TransactionError::InvalidWaitSource)
        );

        // 3. Memory write (infallible)
        let mut stepped_wr_applied = 0u32;
        let mut stepped_wr = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(key, 0xD002, 0xA5).unwrap(),
        )
        .unwrap();
        stepped_wr.begin().unwrap();
        let stepped_wr_wait = stepped_wr
            .record_wait_sample(key, 0, WaitSource::External, WaitBoundary::T2Falling, false)
            .unwrap();
        let stepped_wr_receipt = stepped_wr
            .commit_infallible(key, 0, BusBoundary::MemoryWriteWrDeassert, 777, || {
                stepped_wr_applied += 1;
            })
            .unwrap();
        stepped_wr.complete().unwrap();

        let mut fast_wr_applied = 0u32;
        let (fast_wr_wait, fast_wr_receipt, fast_wr_snapshot) =
            PendingBusTransaction::completed_uninterrupted_memory_write_infallible(
                key,
                0xD002,
                0xA5,
                777,
                WaitSource::External,
                || {
                    fast_wr_applied += 1;
                },
            )
            .unwrap();
        assert_eq!(stepped_wr_applied, 1);
        assert_eq!(fast_wr_applied, 1);
        assert_eq!(fast_wr_wait, stepped_wr_wait);
        assert_eq!(fast_wr_receipt, stepped_wr_receipt);
        assert_eq!(fast_wr_snapshot, stepped_wr.snapshot());
        assert_eq!(
            PendingBusTransaction::restore(fast_wr_snapshot)
                .unwrap()
                .snapshot(),
            stepped_wr.snapshot()
        );

        // AutomaticTw must fail before invoking apply_effect.
        let mut rejected_applied = 0u32;
        assert_eq!(
            PendingBusTransaction::completed_uninterrupted_memory_write_infallible(
                key,
                0xD002,
                0xA5,
                777,
                WaitSource::AutomaticTw,
                || {
                    rejected_applied += 1;
                },
            ),
            Err(TransactionError::InvalidWaitSource)
        );
        assert_eq!(rejected_applied, 0);
    }
}
