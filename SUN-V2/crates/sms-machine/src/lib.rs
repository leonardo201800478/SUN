#![forbid(unsafe_code)]

//! SMS machine composition root for SUN V2.
//!
//! This first increment owns immutable machine identity and composes the
//! existing CHRONOS/Z80 bridge, memory, VDP, and PSG state cores. It deliberately
//! does not route bus operations, decode SMS I/O, advance devices, or claim an
//! executable/game-compatible SMS runtime. Those behaviors remain separate
//! increments gated by their own evidence and operation contracts.

use core::fmt;

use sun_bus_core::WaitSource;
use sun_chronos_coordinator::{AdvanceConstraints, AdvancePlan};
use sun_chronos_time::{ClockDomain, MachineTime};
use sun_device_contracts::{DeviceIdentity, ProfileIdentity};
use sun_sms_memory::{BusRead, SmsMemory};
use sun_sms_psg::SmsPsg;
use sun_sms_vdp::SmsVdp;
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_chronos_bridge::{BridgeError, GrantDecision, Z80ChronosBridge};
use sun_z80_core::{M1Phase, MemoryReadPhase, Z80, Z80Action, Z80Registers, Z80TStateInput};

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
}

/// First composition root for the SMS vertical slice.
///
/// The supplied clock and all device initial states are explicit inputs. This
/// constructor does not select a clock ratio, reset profile, mapper, VDP state,
/// or PSG divider phase. Components are exposed read-only until a machine-level
/// bus/temporal integration API can preserve their contracts.
#[derive(Debug)]
pub struct SmsMachine {
    context: SmsMachineContext,
    bridge: Z80ChronosBridge,
    memory: SmsMemory,
    vdp: SmsVdp,
    psg: SmsPsg,
    wait_sample_cursor: Option<WaitSampleCursor>,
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
        }
    }

    pub fn begin_instruction(&mut self) -> Result<u64, SmsMachineError> {
        self.bridge.begin_instruction().map_err(SmsMachineError::Bridge)
    }

    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, SmsMachineError> {
        self.bridge
            .acknowledge_instruction_boundary()
            .map_err(SmsMachineError::Bridge)
    }

    /// Execute one read-only Z80 T-state through the existing CHRONOS bridge.
    ///
    /// M1 opcode fetches and memory reads are sampled from SmsMemory. Every
    /// WAIT sample must be supplied explicitly. Memory writes and all I/O
    /// operations remain BlockUnresolved until their effect/decode contracts
    /// and authorization evidence are available. No VDP/PSG clocks are advanced
    /// by this limited method.
    pub fn step_read_only_tstate(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        let action = self
            .bridge
            .cpu()
            .next_action()
            .map_err(|error| SmsMachineError::Bridge(BridgeError::Z80(error)))?;

        if let Z80Action::InstructionBoundary { opcode } = action {
            if wait_input.is_some() {
                return Err(SmsMachineError::UnexpectedWaitInput);
            }
            return Ok(MachineStepOutcome::InstructionBoundary { opcode });
        }

        let (transaction_id, wait_required, sample_value, transaction_complete) = match action {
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
                )
            }
            Z80Action::MemoryWrite(_) => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::MemoryWriteEffectUnresolved,
                });
            }
            Z80Action::IoRead(_) => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoReadDecodeUnresolved,
                });
            }
            Z80Action::IoWrite(_) => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                });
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
            .grant_next_tstate_with_constraints(constraints)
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
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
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
        self.bridge
            .complete_grant(grant, input)
            .map_err(SmsMachineError::Bridge)?;

        if transaction_complete {
            self.wait_sample_cursor = None;
        }

        Ok(MachineStepOutcome::TStateCompleted {
            action,
            at: grant.at(),
        })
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

/// Operations deliberately held unresolved by the first machine stepping API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineStepBlockReason {
    UnmappedMemory { address: u16 },
    WaitObservationMissing,
    WaitSourceChanged,
    AutomaticTwNotApplicable,
    MemoryWriteEffectUnresolved,
    IoReadDecodeUnresolved,
    IoWriteAuthorizationMissing,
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
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::DeviceRevision;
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

    fn synthetic_machine() -> SmsMachine {
        // 1:1 is an explicit synthetic test ratio, not an SMS hardware claim.
        let ratio = ClockRatio::new(1, 1).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let cartridge = Cartridge::new_linear(vec![0; 1]).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0),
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

        SmsMachine::new(context(), clock, Z80Registers::default(), memory, vdp, psg)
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
    fn composition_exposes_device_cores_read_only() {
        let machine = synthetic_machine();
        assert_eq!(machine.vdp().address(), 0);
        assert_eq!(machine.psg().input_divider_phase(), 0);
        assert_eq!(machine.memory().memory_control().port_value(), 0);
    }
}
