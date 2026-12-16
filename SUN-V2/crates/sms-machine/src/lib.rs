#![forbid(unsafe_code)]

//! SMS machine composition root for SUN V2.
//!
//! This increment owns immutable machine identity and composes the existing
//! CHRONOS/Z80 bridge, memory, VDP, and PSG state cores. Its stepping API is
//! limited to M1 opcode fetches, memory reads, explicitly bounded system-RAM
//! writes, and the exact R4/N02 PSG volume-latch/DATA operation when an opaque
//! authorization is supplied. General I/O, VDP writes/reads, mapper writes,
//! VDP/PSG clock advancement, and executable/game-compatible runtime claims
//! remain blocked or deferred.

use core::convert::Infallible;
use core::fmt;

use sun_bus_core::{
    BusBoundary, CommitError, CommitPlan, EvidenceClass as BusEvidenceClass, TransactionError,
    WaitSource,
};
use sun_chronos_coordinator::{AdvanceConstraints, AdvancePlan};
use sun_chronos_time::{ClockDomain, MachineTime};
use sun_device_contracts::{
    CompatibilityBoundary, DeviceIdentity, EvidenceClass as DeviceEvidenceClass,
    EvidenceReviewDisposition, IoCommitAuthorization, IoCommitRendezvous, IoDirection,
    ProfileIdentity,
};
use sun_sms_memory::{BusRead, SYSTEM_RAM_MIRROR_END, SYSTEM_RAM_START, SmsMemory};
use sun_sms_psg::{PsgRegister, PsgWriteEffect, SmsPsg};
use sun_sms_vdp::SmsVdp;
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_chronos_bridge::{BridgeError, GrantDecision, Z80ChronosBridge};
use sun_z80_core::{
    IoCyclePhase, M1Phase, MemoryReadPhase, MemoryWritePhase, Z80, Z80Action, Z80Registers,
    Z80TStateInput,
};

/// Identity of the implemented software device model, not physical silicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceModelIdentity {
    id: &'static str,
    revision: u32,
    contract_revision: u32,
}

impl DeviceModelIdentity {
    pub const fn new(
        id: &'static str,
        revision: u32,
        contract_revision: u32,
    ) -> Result<Self, ContextError> {
        if id.is_empty() || revision == 0 || contract_revision == 0 {
            return Err(ContextError::InvalidDeviceModelIdentity);
        }
        Ok(Self {
            id,
            revision,
            contract_revision,
        })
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

/// Errors constructing an active machine context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextError {
    InvalidDeviceModelIdentity,
    ZeroZ80Owner,
    ZeroMachineGeneration,
    MissingActiveContext,
    IncompatibleContext,
    ObsoleteGeneration,
}

impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ContextError {}

/// Immutable identity selected by the SMS composition owner.
///
/// A new profile/device selection must create a new context and generation;
/// an existing bridge/adapter is never silently rebound to new identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SmsMachineContext {
    profile: ProfileIdentity,
    device_model: DeviceModelIdentity,
    hardware: DeviceIdentity,
    z80_owner: u64,
    generation: u64,
}

impl SmsMachineContext {
    pub const fn new(
        profile: ProfileIdentity,
        device_model: DeviceModelIdentity,
        hardware: DeviceIdentity,
        z80_owner: u64,
        generation: u64,
    ) -> Result<Self, ContextError> {
        if z80_owner == 0 {
            return Err(ContextError::ZeroZ80Owner);
        }
        if generation == 0 {
            return Err(ContextError::ZeroMachineGeneration);
        }
        Ok(Self {
            profile,
            device_model,
            hardware,
            z80_owner,
            generation,
        })
    }

    pub const fn profile(self) -> ProfileIdentity {
        self.profile
    }
    pub const fn device_model(self) -> DeviceModelIdentity {
        self.device_model
    }
    pub const fn hardware(self) -> DeviceIdentity {
        self.hardware
    }
    pub const fn z80_owner(self) -> u64 {
        self.z80_owner
    }
    pub const fn generation(self) -> u64 {
        self.generation
    }

    /// Validate that a candidate carries the exact active profile, model,
    /// hardware identity, owner, and generation. This is an identity fence,
    /// not a registry that proves compatibility between different profiles.
    pub fn validate_candidate(&self, candidate: Option<&Self>) -> Result<(), ContextError> {
        let Some(candidate) = candidate else {
            return Err(ContextError::MissingActiveContext);
        };

        if self.profile != candidate.profile
            || self.device_model != candidate.device_model
            || self.hardware != candidate.hardware
        {
            return Err(ContextError::IncompatibleContext);
        }

        if self.z80_owner != candidate.z80_owner || self.generation != candidate.generation {
            return Err(ContextError::ObsoleteGeneration);
        }

        Ok(())
    }
}

/// First composition root for the SMS vertical slice.
///
/// The supplied clock and all device initial states are explicit inputs. This
/// constructor does not select a clock ratio, reset profile, mapper, VDP state,
/// or PSG divider phase. The stepping API permits M1/memory reads and a narrow
/// system-RAM write window. The exact N02 PSG volume-latch/DATA operation is
/// available only through the explicit authorization API; all other device
/// I/O remains blocked.
#[derive(Debug)]
pub struct SmsMachine {
    context: SmsMachineContext,
    bridge: Z80ChronosBridge,
    memory: SmsMemory,
    vdp: SmsVdp,
    psg: SmsPsg,
    wait_sample_cursor: Option<WaitSampleCursor>,
    pending_psg_write: Option<PendingPsgWrite>,
}

impl SmsMachine {
    pub fn new(
        context: SmsMachineContext,
        clock: ClockDomain,
        registers: Z80Registers,
        memory: SmsMemory,
        vdp: SmsVdp,
        psg: SmsPsg,
    ) -> Self {
        let cpu = Z80::new_with_identity(registers, context.z80_owner, context.generation);
        let adapter = Z80BusAdapter::new(context.z80_owner, context.generation);
        let bridge = Z80ChronosBridge::new(clock, cpu, adapter);

        Self {
            context,
            bridge,
            memory,
            vdp,
            psg,
            wait_sample_cursor: None,
            pending_psg_write: None,
        }
    }

    pub fn begin_instruction(&mut self) -> Result<u64, SmsMachineError> {
        self.bridge
            .begin_instruction()
            .map_err(SmsMachineError::Bridge)
    }

    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, SmsMachineError> {
        self.bridge
            .acknowledge_instruction_boundary()
            .map_err(SmsMachineError::Bridge)
    }

    /// Execute a supported Z80 T-state through the existing CHRONOS bridge.
    ///
    /// M1 opcode fetches and memory reads are sampled from SmsMemory. Writes are
    /// accepted only for enabled system RAM addresses C000-FFFB; mapper/cartridge
    /// writes and all I/O operations remain BlockUnresolved on this no-token
    /// entry point. The N02 PSG volume-latch/DATA path requires the separate
    /// explicit authorization method. The memory-write ledger keeps reversibility
    /// UNKNOWN; this API exposes no cancel/snapshot path. Every WAIT sample is
    /// explicit; VDP/PSG clocks are not advanced.
    pub fn step_tstate(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        self.step_tstate_internal(constraints, wait_input, true, None)
    }

    /// Execute a T-state with an opaque I/O-write authorization.
    ///
    /// The only currently accepted operation is the R4/N02 SMS1 Tone-0
    /// volume-latch/DATA sequence on ports 007E/007F. The token is checked
    /// against the immutable active profile, hardware identity, software
    /// model, owner, operation and exact port. The production registry remains
    /// empty; test fixtures are available only through a non-default dev feature.
    pub fn step_tstate_with_io_commit_authorization(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
        authorization: Option<IoCommitAuthorization>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        self.step_tstate_internal(constraints, wait_input, true, authorization)
    }

    /// Read-only variant retained for callers that must not commit memory or device writes.
    pub fn step_read_only_tstate(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        self.step_tstate_internal(constraints, wait_input, false, None)
    }

    fn step_tstate_internal(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
        allow_writes: bool,
        io_write_authorization: Option<IoCommitAuthorization>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        let action = self
            .bridge
            .cpu()
            .next_action()
            .map_err(|error| SmsMachineError::Bridge(BridgeError::Z80(error)))?;

        if self.pending_psg_write.is_some() && !matches!(action, Z80Action::IoWrite(_)) {
            return Ok(MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMismatch,
            });
        }

        if let Z80Action::InstructionBoundary { opcode } = action {
            if wait_input.is_some() {
                return Err(SmsMachineError::UnexpectedWaitInput);
            }
            return Ok(MachineStepOutcome::InstructionBoundary { opcode });
        }

        let (
            transaction_id,
            wait_required,
            sample_value,
            transaction_complete,
            memory_write,
            psg_write,
            io_write_commit_plan,
        ) =
            match action {
                Z80Action::M1(pins) => {
                    let sample_value = if pins.phase == M1Phase::T4 {
                        None
                    } else {
                        match self.memory.read(pins.address) {
                            BusRead::Driven(value) => pins.opcode_sample.then_some(value),
                            BusRead::Unmapped => {
                                return Ok(MachineStepOutcome::BlockUnresolved {
                                    reason: MachineStepBlockReason::UnmappedMemory {
                                        address: pins.address,
                                    },
                                });
                            }
                        }
                    };
                    (
                        pins.transaction_id,
                        pins.wait_sample,
                        sample_value.map(|value| (true, value)),
                        pins.phase == M1Phase::T4,
                        None,
                        None,
                        None,
                    )
                }
                Z80Action::MemoryRead(pins) => {
                    let sample_value = match self.memory.read(pins.address) {
                        BusRead::Driven(value) => pins.data_sample.then_some(value),
                        BusRead::Unmapped => {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::UnmappedMemory {
                                    address: pins.address,
                                },
                            });
                        }
                    };
                    (
                        pins.transaction_id,
                        pins.wait_sample,
                        sample_value.map(|value| (false, value)),
                        pins.phase == MemoryReadPhase::T3 && pins.data_sample,
                        None,
                        None,
                        None,
                    )
                }
                Z80Action::MemoryWrite(pins) => {
                    if !allow_writes {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::MemoryWriteEffectUnresolved,
                        });
                    }
                    if pins.address < SYSTEM_RAM_START
                        || pins.address > SYSTEM_RAM_MIRROR_END
                        || !self.memory.memory_control().system_ram_enabled()
                    {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
                        });
                    }
                    if pins.phase == MemoryWritePhase::T3 && !pins.commit_boundary {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
                        });
                    }
                    let Some(effect_id) = pins.transaction_id.checked_add(1) else {
                        return Err(SmsMachineError::MemoryEffectIdExhausted);
                    };
                    (
                        pins.transaction_id,
                        pins.wait_sample,
                        None,
                        pins.phase == MemoryWritePhase::T3 && pins.commit_boundary,
                        Some((pins.address, pins.data, effect_id)),
                        None,
                        None,
                    )
                }
                Z80Action::IoRead(_) => {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoReadDecodeUnresolved,
                    });
                }
                Z80Action::IoWrite(pins) => {
                    if !allow_writes {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                        });
                    }
                    let pending = match self.pending_psg_write {
                        Some(pending) => {
                            let token_matches = io_write_authorization
                                .is_none_or(|authorization| authorization == pending.authorization);
                            if pending.transaction_id != pins.transaction_id
                                || pending.port_address != pins.port_address
                                || pending.data != pins.data
                                || pending.generation != self.context.generation
                                || !token_matches
                            {
                                return Ok(MachineStepOutcome::BlockUnresolved {
                                    reason: MachineStepBlockReason::IoWriteAuthorizationMismatch,
                                });
                            }
                            pending
                        }
                        None => {
                            if pins.phase != IoCyclePhase::T1 {
                                return Ok(MachineStepOutcome::BlockUnresolved {
                                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                                });
                            }
                            let Some(authorization) = io_write_authorization else {
                                return Ok(MachineStepOutcome::BlockUnresolved {
                                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                                });
                            };
                            let (staged_psg, effect) =
                                match self.stage_n02_psg_write(authorization, pins.port_address, pins.data) {
                                    Ok(staged) => staged,
                                    Err(reason) => {
                                        return Ok(MachineStepOutcome::BlockUnresolved { reason });
                                    }
                                };
                            let Some(effect_id) = pins.transaction_id.checked_add(1) else {
                                return Err(SmsMachineError::IoEffectIdExhausted);
                            };
                            let pending = PendingPsgWrite {
                                transaction_id: pins.transaction_id,
                                port_address: pins.port_address,
                                data: pins.data,
                                effect_id,
                                generation: self.context.generation,
                                authorization,
                                staged_psg,
                                effect,
                            };
                            self.pending_psg_write = Some(pending);
                            pending
                        }
                    };

                    if pending.effect.register != PsgRegister::Volume0
                        || pending.effect.new_value > 0x0f
                        || (pins.phase == IoCyclePhase::T3 && !pins.device_commit_pending)
                    {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::IoWriteAuthorizationMismatch,
                        });
                    }

                    let commit_plan = if pins.phase == IoCyclePhase::T1 {
                        Some(CommitPlan {
                            marker_id: 0,
                            boundary: BusBoundary::IoWriteOperationCompletion,
                            evidence: BusEvidenceClass::Observation,
                            authorization: Some(pending.authorization),
                        })
                    } else {
                        None
                    };

                    (
                        pins.transaction_id,
                        pins.wait_sample,
                        None,
                        pins.phase == IoCyclePhase::T3 && pins.device_commit_pending,
                        None,
                        Some(pending),
                        commit_plan,
                    )
                }
                Z80Action::InstructionBoundary { .. } => unreachable!("handled above"),
            };

        let wait_sample = if wait_required {
            let Some(input) = wait_input else {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::WaitObservationMissing,
                });
            };
            if input.source == WaitSource::AutomaticTw {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::AutomaticTwNotApplicable,
                });
            }
            let (sample_id, next_sample_id) = match self.wait_sample_cursor {
                Some(cursor) if cursor.transaction_id == transaction_id => {
                    if cursor.source != input.source {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::WaitSourceChanged,
                        });
                    }
                    (cursor.next_sample_id, cursor.next_sample_id.checked_add(1))
                }
                _ => (0, Some(1)),
            };
            let Some(next_sample_id) = next_sample_id else {
                return Err(SmsMachineError::WaitSampleCounterOverflow);
            };
            Some((sample_id, next_sample_id, input))
        } else {
            if wait_input.is_some() {
                return Err(SmsMachineError::UnexpectedWaitInput);
            }
            None
        };

        let grant = match self
            .bridge
            .grant_next_tstate_with_io_write_commit_plan(constraints, io_write_commit_plan)
            .map_err(SmsMachineError::Bridge)?
        {
            GrantDecision::Granted(grant) => grant,
            GrantDecision::StoppedAtHorizon { at } => {
                return Ok(MachineStepOutcome::StoppedAtHorizon { at });
            }
            GrantDecision::StoppedAtBoundary { at, plan } => {
                return Ok(MachineStepOutcome::StoppedAtBoundary { at, plan });
            }
            GrantDecision::StoppedAtEndpoint { at, plan } => {
                return Ok(MachineStepOutcome::StoppedAtEndpoint { at, plan });
            }
            GrantDecision::BlockedIoWriteBoundary { .. } => {
                self.pending_psg_write = None;
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMismatch,
                });
            }
        };

        let mut input = Z80TStateInput::default();
        if let Some((sample_id, next_sample_id, wait)) = wait_sample {
            let observation = self
                .bridge
                .record_wait_sample(grant, sample_id, wait.source, wait.asserted)
                .map_err(SmsMachineError::Bridge)?;
            input.wait_observation = Some(observation);
            self.wait_sample_cursor = Some(WaitSampleCursor {
                transaction_id,
                next_sample_id,
                source: wait.source,
            });
        }
        if let Some((opcode_sample, value)) = sample_value {
            let sample = self
                .bridge
                .sample_read(grant, value)
                .map_err(SmsMachineError::Bridge)?;
            if opcode_sample {
                input.opcode_sample = Some(sample);
            } else {
                input.memory_sample = Some(sample);
            }
        }
        if let Some((address, value, effect_id)) = memory_write
            && matches!(action, Z80Action::MemoryWrite(pins) if pins.commit_boundary)
        {
            // Existing software transaction-completion boundary; no physical
            // WR edge or sub-T-state timing is inferred here.
            let (bridge, memory) = (&mut self.bridge, &mut self.memory);
            let receipt = bridge
                .commit_write_infallible(grant, effect_id, || {
                    let _ = memory.write(address, value);
                })
                .map_err(|error| match error {
                    CommitError::Transaction(error) => SmsMachineError::MemoryCommit(error),
                    CommitError::Effect(never) => match never {},
                })?;
            input.memory_commit = Some(receipt);
        }
        if let Some(pending) = psg_write
            && matches!(
                action,
                Z80Action::IoWrite(pins)
                    if pins.phase == IoCyclePhase::T3 && pins.device_commit_pending
            )
        {
            let (bridge, psg) = (&mut self.bridge, &mut self.psg);
            let receipt = bridge
                .commit_io_write(
                    grant,
                    BusBoundary::IoWriteOperationCompletion,
                    pending.effect_id,
                    || {
                        *psg = pending.staged_psg;
                        Ok::<(), Infallible>(())
                    },
                )
                .map_err(|error| match error {
                    CommitError::Transaction(error) => SmsMachineError::IoCommit(error),
                    CommitError::Effect(never) => match never {},
                })?;
            input.io_commit = Some(receipt);
        }

        self.bridge
            .complete_grant(grant, input)
            .map_err(SmsMachineError::Bridge)?;

        if transaction_complete {
            self.wait_sample_cursor = None;
            if matches!(action, Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::T3) {
                self.pending_psg_write = None;
            }
        }

        Ok(MachineStepOutcome::TStateCompleted {
            action,
            at: grant.at(),
        })
    }

    fn stage_n02_psg_write(
        &self,
        authorization: IoCommitAuthorization,
        port_address: u16,
        data: u8,
    ) -> Result<(SmsPsg, PsgWriteEffect), MachineStepBlockReason> {
        let model = self.context.device_model();
        let profile = self.context.profile();
        let port = authorization.port();
        let authorization_matches = profile.id() == "sms1-japan"
            && profile.revision() == 1
            && profile.contract_revision() == 1
            && model.id() == "sms1-device-model"
            && model.revision() == 1
            && model.contract_revision() == 1
            && authorization.profile() == self.context.profile()
            && authorization.device() == self.context.hardware()
            && authorization.owner_id() == self.context.z80_owner()
            && authorization.operation().as_str() == "sms1.psg.volume-latch-data.n02"
            && authorization.direction() == IoDirection::Write
            && authorization.evidence_class() == DeviceEvidenceClass::Observation
            && authorization.evidence_review_disposition() == EvidenceReviewDisposition::Accepted
            && authorization.compatibility_boundary()
                == CompatibilityBoundary::CompletedIoWriteOperation
            && authorization.rendezvous() == IoCommitRendezvous::CpuBridgeCompletion
            && port.value() == port_address
            && port.mask() == u16::MAX
            && authorization.authorizes_port_write(port_address)
            && matches!(port_address, 0x007e | 0x007f);

        if !authorization_matches {
            return Err(MachineStepBlockReason::IoWriteAuthorizationMismatch);
        }
        if !matches!(data, 0x9f | 0x00 | 0x05 | 0x0a) {
            return Err(MachineStepBlockReason::PsgWriteOutsideN02);
        }

        let mut staged = self.psg;
        let effect = staged
            .write_data(data)
            .map_err(|_| MachineStepBlockReason::PsgWriteOutsideN02)?;
        if effect.register != PsgRegister::Volume0 || effect.new_value > 0x0f {
            return Err(MachineStepBlockReason::PsgWriteOutsideN02);
        }

        Ok((staged, effect))
    }

    pub const fn context(&self) -> SmsMachineContext {
        self.context
    }
    pub const fn current_time(&self) -> sun_chronos_time::MachineTime {
        self.bridge.current_time()
    }
    pub const fn bridge(&self) -> &Z80ChronosBridge {
        &self.bridge
    }
    pub const fn memory(&self) -> &SmsMemory {
        &self.memory
    }
    pub const fn vdp(&self) -> &SmsVdp {
        &self.vdp
    }
    pub const fn psg(&self) -> &SmsPsg {
        &self.psg
    }
}

/// Explicit WAIT input for a Z80 T-state that samples the WAIT line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitSampleInput {
    pub source: WaitSource,
    pub asserted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WaitSampleCursor {
    transaction_id: u64,
    next_sample_id: u32,
    source: WaitSource,
}

/// Prepared PSG state for one exact N02 volume-latch/DATA I/O write.
///
/// The copy is staged before T1 and installed only after the authorized
/// completed-I/O-operation receipt is created at the CPU/bridge rendezvous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingPsgWrite {
    transaction_id: u64,
    port_address: u16,
    data: u8,
    effect_id: u64,
    generation: u64,
    authorization: IoCommitAuthorization,
    staged_psg: SmsPsg,
    effect: PsgWriteEffect,
}

/// Operations deliberately held unresolved by the first machine stepping API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineStepBlockReason {
    UnmappedMemory { address: u16 },
    WaitObservationMissing,
    WaitSourceChanged,
    AutomaticTwNotApplicable,
    MemoryWriteEffectUnresolved,
    MemoryWriteTargetUnresolved,
    IoReadDecodeUnresolved,
    IoWriteAuthorizationMissing,
    IoWriteAuthorizationMismatch,
    PsgWriteOutsideN02,
}

/// A machine-level result. Stopped temporal plans are distinct from
/// BlockUnresolved: CHRONOS may have reached a safe boundary without granting
/// the pending CPU T-state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineStepOutcome {
    TStateCompleted { action: Z80Action, at: MachineTime },
    InstructionBoundary { opcode: u8 },
    StoppedAtHorizon { at: MachineTime },
    StoppedAtBoundary { at: MachineTime, plan: AdvancePlan },
    StoppedAtEndpoint { at: MachineTime, plan: AdvancePlan },
    BlockUnresolved { reason: MachineStepBlockReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsMachineError {
    Bridge(BridgeError),
    MemoryCommit(TransactionError),
    IoCommit(TransactionError),
    MemoryEffectIdExhausted,
    IoEffectIdExhausted,
    UnexpectedWaitInput,
    WaitSampleCounterOverflow,
}

impl From<BridgeError> for SmsMachineError {
    fn from(value: BridgeError) -> Self {
        Self::Bridge(value)
    }
}

impl fmt::Display for SmsMachineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsMachineError {}

#[cfg(test)]
mod tests {
    use super::*;
    use sun_bus_core::{EffectKind, EffectReversibility};
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{
        DeviceRevision, EvidenceClass as FixtureEvidenceClass, IoCommitAuthorizationSelector,
        IoDirection, IoOperationId, PortMatch, TestEvidence,
    };
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{CRAM_BYTES, REGISTER_COUNT, SmsVdpInitialState, VRAM_BYTES};

    fn hardware() -> DeviceIdentity {
        DeviceIdentity::new("sms1", DeviceRevision::Unknown).unwrap()
    }

    fn context() -> SmsMachineContext {
        SmsMachineContext::new(
            ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
            hardware(),
            7,
            3,
        )
        .unwrap()
    }

    fn psg_fixture_context() -> SmsMachineContext {
        SmsMachineContext::new(
            ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms1-psg-fixture-device", DeviceRevision::Exact(1)).unwrap(),
            7,
            3,
        )
        .unwrap()
    }

    fn psg_fixture_authorization(
        port_address: u16,
        owner_id: u64,
        profile_id: &'static str,
        device_family: &'static str,
        operation_id: &'static str,
    ) -> IoCommitAuthorization {
        let profile = ProfileIdentity::new(profile_id, 1, 1).unwrap();
        let device =
            DeviceIdentity::new(device_family, DeviceRevision::Exact(1)).unwrap();
        let selector = IoCommitAuthorizationSelector::new(
            profile,
            device,
            IoOperationId::new(operation_id).unwrap(),
            PortMatch::new(port_address, u16::MAX).unwrap(),
            IoDirection::Write,
        );
        let evidence = TestEvidence {
            digest: [
                0x6c, 0x7d, 0x2c, 0x6f, 0xac, 0xd0, 0xbc, 0xe9, 0xc0, 0xc7, 0x77, 0xca, 0xab,
                0xd5, 0x88, 0x57, 0xf7, 0xd3, 0xad, 0x7f, 0x64, 0xc3, 0x0f, 0xfb, 0x90, 0x41,
                0x31, 0xf9, 0xc7, 0xa3, 0x9d, 0x66,
            ],
            source_locator:
                "SUN-V2/docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md",
            source_revision: "R4-N02-PSG-12T",
            observation_scenario: Some("sms1-tone0-volume-latch-data-12t"),
            owner_id,
            class: FixtureEvidenceClass::Observation,
            review: EvidenceReviewDisposition::Accepted,
        };
        IoCommitAuthorization::test_fixture(selector, evidence).unwrap()
    }

    fn synthetic_machine_with(
        rom: Vec<u8>,
        memory_control: u8,
        registers: Z80Registers,
    ) -> SmsMachine {
        synthetic_machine_with_context(rom, memory_control, registers, context())
    }

    fn synthetic_machine_with_context(
        rom: Vec<u8>,
        memory_control: u8,
        registers: Z80Registers,
        active_context: SmsMachineContext,
    ) -> SmsMachine {
        // 1:1 is an explicit synthetic test ratio, not an SMS hardware claim.
        let ratio = ClockRatio::new(1, 1).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let cartridge = Cartridge::new_linear(rom).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(memory_control),
            [0; SYSTEM_RAM_BYTES],
        );
        let vdp = SmsVdp::new(SmsVdpInitialState {
            registers: [0; REGISTER_COUNT],
            vram: Box::new([0; VRAM_BYTES]),
            cram: [0; CRAM_BYTES],
            address: 0,
            code: 0,
            read_buffer: 0,
            control_pending: false,
            first_control_byte: 0,
            frame_interrupt_pending: false,
            line_interrupt_pending: false,
            sprite_overflow: false,
            sprite_collision: false,
            line_counter: 0,
        })
        .unwrap();
        let psg = SmsPsg::new(SmsPsgSnapshotV1 {
            tone_periods: [1; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [1; 3],
            tone_outputs: [false; 3],
            noise_counter: 1,
            noise_counter_output: false,
            lfsr: 0x8000,
            noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
        })
        .unwrap();

        SmsMachine::new(active_context, clock, registers, memory, vdp, psg)
    }

    fn synthetic_machine() -> SmsMachine {
        synthetic_machine_with(vec![0x00], 0, Z80Registers::default())
    }

    fn fixture_step(machine: &mut SmsMachine) -> MachineStepOutcome {
        let action = machine.bridge().cpu().next_action().unwrap();
        let wait_input = match action {
            Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };
        machine
            .step_read_only_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                wait_input,
            )
            .unwrap()
    }

    fn fixture_step_supported(machine: &mut SmsMachine) -> MachineStepOutcome {
        let action = machine.bridge().cpu().next_action().unwrap();
        let wait_input = match action {
            Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::MemoryWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };
        machine
            .step_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                wait_input,
            )
            .unwrap()
    }

    fn fixture_step_with_io_authorization(
        machine: &mut SmsMachine,
        authorization: IoCommitAuthorization,
    ) -> MachineStepOutcome {
        let action = machine.bridge().cpu().next_action().unwrap();
        let wait_input = match action {
            Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::MemoryWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::IoWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };
        machine
            .step_tstate_with_io_commit_authorization(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                wait_input,
                Some(authorization),
            )
            .unwrap()
    }

    fn advance_to_io_write_t1(machine: &mut SmsMachine) {
        machine.begin_instruction().unwrap();
        loop {
            if matches!(
                machine.bridge().cpu().next_action().unwrap(),
                Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::T1
            ) {
                return;
            }
            assert!(matches!(
                fixture_step_supported(machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
    }

    fn run_next_io_instruction_with_authorization(
        machine: &mut SmsMachine,
        authorization: IoCommitAuthorization,
    ) -> (MachineTime, u64) {
        machine.begin_instruction().unwrap();
        let mut io_start = None;
        let mut transaction_id = None;
        loop {
            let action = machine.bridge().cpu().next_action().unwrap();
            if let Z80Action::IoWrite(pins) = action {
                if pins.phase == IoCyclePhase::T1 {
                    io_start = Some(machine.current_time());
                    transaction_id = Some(pins.transaction_id);
                }
            }
            match fixture_step_with_io_authorization(machine, authorization) {
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    machine.acknowledge_instruction_boundary().unwrap();
                    let _ = opcode;
                    return (io_start.unwrap(), transaction_id.unwrap());
                }
                MachineStepOutcome::BlockUnresolved { reason } => {
                    panic!("N02 PSG fixture write blocked: {reason:?}");
                }
                MachineStepOutcome::TStateCompleted { .. } => {}
                other => panic!("unexpected N02 PSG step outcome: {other:?}"),
            }
        }
    }

    #[test]
    fn context_keeps_physical_revision_unknown_without_inference() {
        let ctx = context();
        assert_eq!(ctx.hardware(), hardware());
        assert_eq!(ctx.z80_owner(), 7);
        assert_eq!(ctx.generation(), 3);
    }

    #[test]
    fn hardware_identity_contract_rejects_empty_family() {
        assert_eq!(DeviceIdentity::new("", DeviceRevision::Unknown), None);
    }

    #[test]
    fn missing_active_context_is_rejected() {
        assert_eq!(
            context().validate_candidate(None),
            Err(ContextError::MissingActiveContext)
        );
    }

    #[test]
    fn incompatible_profile_or_device_context_is_rejected() {
        let active = context();
        let candidate = SmsMachineContext::new(
            ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("different-device-model", 1, 1).unwrap(),
            hardware(),
            7,
            3,
        )
        .unwrap();

        assert_eq!(
            active.validate_candidate(Some(&candidate)),
            Err(ContextError::IncompatibleContext)
        );
    }

    #[test]
    fn obsolete_machine_generation_is_rejected() {
        let active = context();
        let candidate = SmsMachineContext::new(
            ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
            hardware(),
            7,
            4,
        )
        .unwrap();

        assert_eq!(
            active.validate_candidate(Some(&candidate)),
            Err(ContextError::ObsoleteGeneration)
        );
    }

    #[test]
    fn context_rejects_zero_owner_and_generation() {
        let profile = ProfileIdentity::new("sms1-japan", 1, 1).unwrap();
        let device = DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap();
        assert_eq!(
            SmsMachineContext::new(profile, device, hardware(), 0, 1),
            Err(ContextError::ZeroZ80Owner)
        );
        assert_eq!(
            SmsMachineContext::new(profile, device, hardware(), 1, 0),
            Err(ContextError::ZeroMachineGeneration)
        );
    }

    #[test]
    fn composition_binds_cpu_and_adapter_to_the_active_generation() {
        let machine = synthetic_machine();
        let context = machine.context();
        let cpu = machine.bridge().cpu().snapshot();
        let adapter = machine.bridge().adapter().snapshot();

        assert_eq!(cpu.owner, context.z80_owner());
        assert_eq!(cpu.generation, context.generation());
        assert_eq!(adapter.owner, context.z80_owner());
        assert_eq!(adapter.generation, context.generation());
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn nop_opcode_fetch_runs_through_explicit_chronos_tstates() {
        let mut machine = synthetic_machine();
        machine.begin_instruction().unwrap();

        for _ in 0..4 {
            assert!(matches!(
                fixture_step(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(
            fixture_step(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0x00 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x00));
        assert_eq!(machine.bridge().cpu().registers().pc, 1);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(4));
    }

    #[test]
    fn immediate_memory_read_samples_the_supplied_sms_memory_value() {
        let mut machine = synthetic_machine_with(vec![0x3E, 0x42], 0, Z80Registers::default());
        machine.begin_instruction().unwrap();

        for _ in 0..7 {
            assert!(matches!(
                fixture_step(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(
            fixture_step(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0x3E }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x3E));
        assert_eq!(machine.bridge().cpu().registers().a, 0x42);
        assert_eq!(machine.bridge().cpu().registers().pc, 2);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(7));
    }

    #[test]
    fn missing_wait_observation_blocks_before_the_tstate_advances() {
        let mut machine = synthetic_machine();
        machine.begin_instruction().unwrap();
        assert!(matches!(
            fixture_step(&mut machine),
            MachineStepOutcome::TStateCompleted { .. }
        ));

        assert_eq!(
            machine
                .step_read_only_tstate(AdvanceConstraints::new(MachineTime::from_ticks(100)), None)
                .unwrap(),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::WaitObservationMissing,
            }
        );
        assert_eq!(machine.current_time(), MachineTime::from_ticks(1));
    }

    #[test]
    fn repeated_wait_samples_keep_source_and_transaction_identity() {
        let mut machine = synthetic_machine();
        machine.begin_instruction().unwrap();
        assert!(matches!(
            fixture_step(&mut machine),
            MachineStepOutcome::TStateCompleted { .. }
        ));
        assert!(matches!(
            machine
                .step_read_only_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: true,
                    }),
                )
                .unwrap(),
            MachineStepOutcome::TStateCompleted { .. }
        ));
        assert!(matches!(
            machine
                .step_read_only_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                )
                .unwrap(),
            MachineStepOutcome::TStateCompleted { .. }
        ));

        for _ in 0..2 {
            assert!(matches!(
                fixture_step(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(
            fixture_step(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0x00 }
        );
        assert_eq!(machine.current_time(), MachineTime::from_ticks(5));
    }

    #[test]
    fn changed_wait_source_blocks_without_advancing_time() {
        let mut machine = synthetic_machine();
        machine.begin_instruction().unwrap();
        fixture_step(&mut machine);
        machine
            .step_read_only_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: true,
                }),
            )
            .unwrap();
        let before = machine.current_time();

        assert_eq!(
            machine
                .step_read_only_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    Some(WaitSampleInput {
                        source: WaitSource::External,
                        asserted: false,
                    }),
                )
                .unwrap(),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::WaitSourceChanged,
            }
        );
        assert_eq!(machine.current_time(), before);
    }

    #[test]
    fn unmapped_opcode_fetch_blocks_before_any_time_advance() {
        let mut machine = synthetic_machine_with(vec![0x00], 0x40, Z80Registers::default());
        machine.begin_instruction().unwrap();

        assert_eq!(
            fixture_step(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::UnmappedMemory { address: 0 },
            }
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn memory_writes_remain_blocked_before_the_write_cycle_advances() {
        let registers = Z80Registers {
            a: 0x5A,
            hl: 0xC000,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0x77], 0, registers);
        machine.begin_instruction().unwrap();
        for _ in 0..4 {
            assert!(matches!(
                fixture_step(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before = machine.current_time();

        assert_eq!(
            fixture_step(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::MemoryWriteEffectUnresolved,
            }
        );
        assert_eq!(machine.current_time(), before);
    }

    #[test]
    fn system_ram_write_commits_only_at_the_memory_write_boundary() {
        let registers = Z80Registers {
            a: 0x5A,
            hl: 0xC000,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0x77], 0, registers);
        machine.begin_instruction().unwrap();

        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let transaction_id = match machine.bridge().cpu().next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins.transaction_id,
            other => panic!("expected memory write, got {other:?}"),
        };

        assert!(matches!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::TStateCompleted { .. }
        ));
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0));

        assert!(matches!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::TStateCompleted { .. }
        ));
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0));

        assert!(matches!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::TStateCompleted { .. }
        ));
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0x77 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x77));
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x5A));
        assert_eq!(machine.current_time(), MachineTime::from_ticks(7));

        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert_eq!(terminal.commit_effect_id(0), Some(transaction_id + 1));
        assert_eq!(
            terminal
                .descriptor()
                .effect_reversibility(EffectKind::Commit, 0),
            Some(EffectReversibility::Unknown)
        );
    }

    #[test]
    fn mapper_register_write_is_blocked_before_time_advance() {
        let registers = Z80Registers {
            a: 0x5A,
            hl: 0xFFFC,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0x77], 0, registers);
        machine.begin_instruction().unwrap();
        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before = machine.current_time();

        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
            }
        );
        assert_eq!(machine.current_time(), before);
    }

    #[test]
    fn disabled_system_ram_write_is_blocked_before_time_advance() {
        let registers = Z80Registers {
            a: 0x5A,
            hl: 0xC000,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0x77], 0x10, registers);
        machine.begin_instruction().unwrap();
        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before = machine.current_time();

        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
            }
        );
        assert_eq!(machine.current_time(), before);
    }

    #[test]
    fn io_writes_remain_blocked_before_the_io_cycle_advances() {
        let registers = Z80Registers {
            a: 0x66,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0xD3, 0xBE], 0, registers);
        machine.begin_instruction().unwrap();
        for _ in 0..7 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before = machine.current_time();

        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before);
    }

    #[test]
    fn io_reads_remain_blocked_before_the_io_cycle_advances() {
        let registers = Z80Registers {
            a: 0x66,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0xDB, 0xBE], 0, registers);
        machine.begin_instruction().unwrap();
        for _ in 0..7 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before = machine.current_time();

        assert_eq!(
            fixture_step(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoReadDecodeUnresolved,
            }
        );
        assert_eq!(machine.current_time(), before);
    }

    #[test]
    fn temporal_horizon_stops_before_granting_the_next_tstate() {
        let mut machine = synthetic_machine();
        machine.begin_instruction().unwrap();

        assert_eq!(
            machine
                .step_read_only_tstate(AdvanceConstraints::new(MachineTime::ZERO), None)
                .unwrap(),
            MachineStepOutcome::StoppedAtHorizon {
                at: MachineTime::ZERO,
            }
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn identical_machine_context_and_inputs_produce_identical_results() {
        fn run(machine: &mut SmsMachine) -> (Vec<MachineStepOutcome>, u8, u16, MachineTime) {
            machine.begin_instruction().unwrap();
            let mut outcomes = Vec::new();
            for _ in 0..4 {
                outcomes.push(fixture_step(machine));
            }
            outcomes.push(fixture_step(machine));
            let opcode = machine.acknowledge_instruction_boundary().unwrap();
            (
                outcomes,
                opcode,
                machine.bridge().cpu().registers().pc,
                machine.current_time(),
            )
        }

        let mut left = synthetic_machine();
        let mut right = synthetic_machine();
        assert_eq!(run(&mut left), run(&mut right));
    }

    #[test]
    fn composition_exposes_device_cores_read_only() {
        let machine = synthetic_machine();
        assert_eq!(machine.vdp().address(), 0);
        assert_eq!(machine.psg().input_divider_phase(), 0);
        assert_eq!(machine.memory().memory_control().port_value(), 0);
    }

    #[test]
    fn n02_psg_write_without_authorization_blocks_before_t1_without_mutation() {
        let mut registers = Z80Registers::default();
        registers.a = 0x9f;
        registers.c = 0x7f;
        let mut machine = synthetic_machine_with_context(
            vec![0xed, 0x79],
            0,
            registers,
            psg_fixture_context(),
        );
        advance_to_io_write_t1(&mut machine);
        let before_time = machine.current_time();
        let before_psg = machine.psg.snapshot();

        assert_eq!(
            machine
                .step_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    None,
                )
                .unwrap(),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.psg.snapshot(), before_psg);
    }

    #[test]
    fn n02_psg_write_rejects_profile_device_owner_port_and_operation_mismatch() {
        let cases = [
            (0x007e, 7, "sms1-japan", "sms1-psg-fixture-device", "sms1.psg.volume-latch-data.n02"),
            (0x007f, 8, "sms1-japan", "sms1-psg-fixture-device", "sms1.psg.volume-latch-data.n02"),
            (0x007f, 7, "sms1-export", "sms1-psg-fixture-device", "sms1.psg.volume-latch-data.n02"),
            (0x007f, 7, "sms1-japan", "sms1-other-fixture-device", "sms1.psg.volume-latch-data.n02"),
            (0x007f, 7, "sms1-japan", "sms1-psg-fixture-device", "sms1.psg.general-write"),
        ];

        for (token_port, owner, profile, device, operation) in cases {
            let mut registers = Z80Registers::default();
            registers.a = 0x9f;
            registers.c = 0x7f;
            let context = psg_fixture_context();
            let mut machine = synthetic_machine_with_context(
                vec![0xed, 0x79],
                0,
                registers,
                context,
            );
            let authorization = psg_fixture_authorization(
                token_port,
                owner,
                profile,
                device,
                operation,
            );
            advance_to_io_write_t1(&mut machine);
            let before_time = machine.current_time();
            let before_psg = machine.psg.snapshot();

            assert_eq!(
                machine
                    .step_tstate_with_io_commit_authorization(
                        AdvanceConstraints::new(MachineTime::from_ticks(100)),
                        None,
                        Some(authorization),
                    )
                    .unwrap(),
                MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMismatch,
                },
                "mismatch case: {token_port:04X}/{owner}/{profile}/{device}/{operation}"
            );
            assert_eq!(machine.current_time(), before_time);
            assert_eq!(machine.psg.snapshot(), before_psg);
        }
    }

    #[test]
    fn n02_psg_write_rejects_bytes_outside_the_volume_fixture() {
        let mut registers = Z80Registers::default();
        registers.a = 0x8f;
        registers.c = 0x7f;
        let context = psg_fixture_context();
        let authorization = psg_fixture_authorization(
            0x007f,
            7,
            "sms1-japan",
            "sms1-psg-fixture-device",
            "sms1.psg.volume-latch-data.n02",
        );
        let mut machine = synthetic_machine_with_context(
            vec![0xed, 0x79],
            0,
            registers,
            context,
        );
        advance_to_io_write_t1(&mut machine);
        let before_time = machine.current_time();
        let before_psg = machine.psg.snapshot();

        assert_eq!(
            machine
                .step_tstate_with_io_commit_authorization(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    None,
                    Some(authorization),
                )
                .unwrap(),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::PsgWriteOutsideN02,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.psg.snapshot(), before_psg);
    }

    #[test]
    fn n02_psg_state_changes_only_at_completed_io_write_operation() {
        let mut registers = Z80Registers::default();
        registers.a = 0x9f;
        registers.c = 0x7f;
        let context = psg_fixture_context();
        let authorization = psg_fixture_authorization(
            0x007f,
            7,
            "sms1-japan",
            "sms1-psg-fixture-device",
            "sms1.psg.volume-latch-data.n02",
        );
        let mut machine = synthetic_machine_with_context(
            vec![0xed, 0x79],
            0,
            registers,
            context,
        );
        machine.begin_instruction().unwrap();
        let before_psg = machine.psg.snapshot();

        // OUT (C),A: ED and opcode M1 cycles precede the I/O write.
        for _ in 0..8 {
            assert!(matches!(
                fixture_step_with_io_authorization(&mut machine, authorization),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::T1
        ));

        assert!(matches!(
            fixture_step_with_io_authorization(&mut machine, authorization),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(pins),
                ..
            } if pins.phase == IoCyclePhase::T1
        ));
        assert_eq!(machine.psg.snapshot(), before_psg);

        assert!(matches!(
            fixture_step_with_io_authorization(&mut machine, authorization),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(pins),
                ..
            } if pins.phase == IoCyclePhase::T2
        ));
        assert_eq!(machine.psg.snapshot(), before_psg);

        assert!(matches!(
            fixture_step_with_io_authorization(&mut machine, authorization),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(pins),
                ..
            } if pins.phase == IoCyclePhase::T3 && pins.device_commit_pending
        ));
        assert_eq!(machine.psg.snapshot().latched_register, 1);
        assert_eq!(machine.psg.attenuation()[0], 15);
        assert_eq!(machine.psg.input_divider_phase(), 0);
    }

    #[test]
    fn n02_psg_volume_latch_data_sequence_commits_once_with_twelve_tstate_spacing() {
        let program = vec![
            0xed, 0x79, // OUT (C),A = 9F
            0xed, 0x41, // OUT (C),B = 00
            0xed, 0x51, // OUT (C),D = 9F
            0xed, 0x59, // OUT (C),E = 05
            0xed, 0x61, // OUT (C),H = 9F
            0xed, 0x69, // OUT (C),L = 0A
        ];
        let mut registers = Z80Registers::default();
        registers.a = 0x9f;
        registers.b = 0x00;
        registers.c = 0x7f;
        registers.d = 0x9f;
        registers.e = 0x05;
        registers.h = 0x9f;
        registers.l = 0x0a;
        let context = psg_fixture_context();
        let authorization = psg_fixture_authorization(
            0x007f,
            7,
            "sms1-japan",
            "sms1-psg-fixture-device",
            "sms1.psg.volume-latch-data.n02",
        );
        let mut machine =
            synthetic_machine_with_context(program, 0, registers, context);
        let expected_attenuation = [15, 0, 15, 5, 15, 10];

        for (index, expected) in expected_attenuation.into_iter().enumerate() {
            let (io_start, transaction_id) =
                run_next_io_instruction_with_authorization(&mut machine, authorization);
            assert_eq!(
                io_start,
                MachineTime::from_ticks(8 + 12 * index as u128),
                "OUT (C),r start {index}"
            );
            assert_eq!(machine.current_time(), MachineTime::from_ticks(12 * (index + 1) as u128));
            assert_eq!(machine.psg.attenuation()[0], expected);
            assert_eq!(machine.psg.input_divider_phase(), 0);

            let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
            assert!(terminal.is_committed(0));
            assert_eq!(terminal.commit_effect_id(0), Some(transaction_id + 1));
            assert_eq!(
                terminal
                    .descriptor()
                    .effect_reversibility(EffectKind::Commit, 0),
                Some(EffectReversibility::Unknown)
            );
        }
    }
}
