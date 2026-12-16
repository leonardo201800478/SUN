#![forbid(unsafe_code)]

//! SMS machine composition root for SUN V2.
//!
//! This first increment owns immutable machine identity and composes the
//! existing CHRONOS/Z80 bridge, memory, VDP, and PSG state cores. It deliberately
//! does not route bus operations, decode SMS I/O, advance devices, or claim an
//! executable/game-compatible SMS runtime. Those behaviors remain separate
//! increments gated by their own evidence and operation contracts.

use core::fmt;

use sun_chronos_time::ClockDomain;
use sun_sms_memory::SmsMemory;
use sun_sms_psg::SmsPsg;
use sun_sms_vdp::SmsVdp;
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_chronos_bridge::Z80ChronosBridge;
use sun_z80_core::{Z80, Z80Registers};

/// Stable identity of the selected software compatibility profile.
///
/// These opaque identifiers are supplied by the caller. This crate does not
/// infer a region, clock ratio, reset state, or profile from a device name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MachineProfileIdentity {
    key: u64,
    revision: u32,
    contract_revision: u32,
}

impl MachineProfileIdentity {
    pub const fn new(
        key: u64,
        revision: u32,
        contract_revision: u32,
    ) -> Result<Self, ContextError> {
        if key == 0 || revision == 0 || contract_revision == 0 {
            return Err(ContextError::InvalidProfileIdentity);
        }
        Ok(Self {
            key,
            revision,
            contract_revision,
        })
    }

    pub const fn key(self) -> u64 {
        self.key
    }
    pub const fn revision(self) -> u32 {
        self.revision
    }
    pub const fn contract_revision(self) -> u32 {
        self.contract_revision
    }
}

/// Identity of the implemented software device model, not physical silicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceModelIdentity {
    key: u64,
    revision: u32,
    contract_revision: u32,
}

impl DeviceModelIdentity {
    pub const fn new(
        key: u64,
        revision: u32,
        contract_revision: u32,
    ) -> Result<Self, ContextError> {
        if key == 0 || revision == 0 || contract_revision == 0 {
            return Err(ContextError::InvalidDeviceModelIdentity);
        }
        Ok(Self {
            key,
            revision,
            contract_revision,
        })
    }

    pub const fn key(self) -> u64 {
        self.key
    }
    pub const fn revision(self) -> u32 {
        self.revision
    }
    pub const fn contract_revision(self) -> u32 {
        self.contract_revision
    }
}

/// Physical target evidence is kept distinct from the software model identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HardwareRevisionEvidence {
    /// No exact board/silicon revision has been established.
    Unknown,
    /// Opaque identifiers supplied from accepted project evidence.
    Known { family_key: u64, revision_key: u64 },
}

impl HardwareRevisionEvidence {
    pub const fn known(family_key: u64, revision_key: u64) -> Result<Self, ContextError> {
        if family_key == 0 || revision_key == 0 {
            return Err(ContextError::InvalidHardwareRevisionEvidence);
        }
        Ok(Self::Known {
            family_key,
            revision_key,
        })
    }
}

/// Errors constructing an active machine context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextError {
    InvalidProfileIdentity,
    InvalidDeviceModelIdentity,
    InvalidHardwareRevisionEvidence,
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
    profile: MachineProfileIdentity,
    device_model: DeviceModelIdentity,
    hardware_revision: HardwareRevisionEvidence,
    z80_owner: u64,
    generation: u64,
}

impl SmsMachineContext {
    pub const fn new(
        profile: MachineProfileIdentity,
        device_model: DeviceModelIdentity,
        hardware_revision: HardwareRevisionEvidence,
        z80_owner: u64,
        generation: u64,
    ) -> Result<Self, ContextError> {
        if let HardwareRevisionEvidence::Known {
            family_key,
            revision_key,
        } = hardware_revision
            && (family_key == 0 || revision_key == 0)
        {
            return Err(ContextError::InvalidHardwareRevisionEvidence);
        }
        if z80_owner == 0 {
            return Err(ContextError::ZeroZ80Owner);
        }
        if generation == 0 {
            return Err(ContextError::ZeroMachineGeneration);
        }
        Ok(Self {
            profile,
            device_model,
            hardware_revision,
            z80_owner,
            generation,
        })
    }

    pub const fn profile(self) -> MachineProfileIdentity {
        self.profile
    }
    pub const fn device_model(self) -> DeviceModelIdentity {
        self.device_model
    }
    pub const fn hardware_revision(self) -> HardwareRevisionEvidence {
        self.hardware_revision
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
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{CRAM_BYTES, REGISTER_COUNT, SmsVdpInitialState, VRAM_BYTES};

    fn context() -> SmsMachineContext {
        SmsMachineContext::new(
            MachineProfileIdentity::new(1, 1, 1).unwrap(),
            DeviceModelIdentity::new(2, 1, 1).unwrap(),
            HardwareRevisionEvidence::Unknown,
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
        assert_eq!(ctx.hardware_revision(), HardwareRevisionEvidence::Unknown);
        assert_eq!(ctx.z80_owner(), 7);
        assert_eq!(ctx.generation(), 3);
    }

    #[test]
    fn context_rejects_zero_hardware_revision_keys() {
        let profile = MachineProfileIdentity::new(1, 1, 1).unwrap();
        let device = DeviceModelIdentity::new(2, 1, 1).unwrap();
        assert_eq!(
            SmsMachineContext::new(
                profile,
                device,
                HardwareRevisionEvidence::Known {
                    family_key: 1,
                    revision_key: 0,
                },
                7,
                3,
            ),
            Err(ContextError::InvalidHardwareRevisionEvidence)
        );
    }

    #[test]
    fn context_rejects_zero_owner_and_generation() {
        let profile = MachineProfileIdentity::new(1, 1, 1).unwrap();
        let device = DeviceModelIdentity::new(2, 1, 1).unwrap();
        assert_eq!(
            SmsMachineContext::new(profile, device, HardwareRevisionEvidence::Unknown, 0, 1),
            Err(ContextError::ZeroZ80Owner)
        );
        assert_eq!(
            SmsMachineContext::new(profile, device, HardwareRevisionEvidence::Unknown, 1, 0),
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
