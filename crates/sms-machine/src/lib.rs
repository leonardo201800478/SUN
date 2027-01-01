#![forbid(unsafe_code)]

//! SMS machine composition root for SUN V2.
//!
//! This increment owns immutable machine identity and composes the existing
//! CHRONOS/Z80 bridge, memory, VDP, and PSG state cores. Its stepping API covers
//! M1 opcode fetches, memory reads/writes, CPU-local internal T-states, and
//! operation-scoped software compatibility I/O. CHRONOS-owned VDP line-boundary
//! dispatch, the software-modeled SMS1 raster driver, VDP-to-Z80 INT propagation,
//! and the partial PSG input-clock path are integrated. Raster cadence, Standard
//! Sega mapper writes, and canonical VDP ports are software compatibility models,
//! not physical timing or silicon evidence. Unsupported mapper controls and VDP
//! status reads remain fail-closed.

mod io_decode;
mod software_profile;
use io_decode::{SmsIoReadTarget, SmsIoWriteTarget, decode_sms_io_read, decode_sms_io_write};
pub use software_profile::{
    SMS1_NTSC_EXPORT, SMS1_NTSC_JAPAN, SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_NTSC_EXPORT,
    SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL, SmsConsoleModel, SmsMarket, SmsSoftwareProfile,
};

mod raster_dispatch;
mod snapshot;
use raster_dispatch::SmsSoftwareRasterDriver;
pub use raster_dispatch::{
    SmsVdpBoundaryCaptureRunError, SmsVdpBoundaryCaptureRunOutcome, SmsVdpBoundaryRunError,
    SmsVdpBoundaryRunOutcome, SmsVdpLineBoundary, SmsVdpRasterCursor, VdpRasterDispatchError,
};
pub use snapshot::{
    SMS_MACHINE_CONTEXT_AUTHORITY_SNAPSHOT_VERSION, SMS_MACHINE_SNAPSHOT_VERSION,
    SmsMachineContextAuthoritySnapshot, SmsMachineSnapshotError, SmsMachineSnapshotV3,
};

use core::{convert::Infallible, fmt};

use sun_bus_core::{
    BusBoundary, CommitError, CommitPlan, EvidenceClass as BusEvidenceClass, TransactionError,
    WaitSource,
};
use sun_chronos_coordinator::{AdvanceConstraints, AdvancePlan};
use sun_chronos_time::{ClockDomain, MachineTime};
use sun_device_contracts::{
    AuthorizationError, DeviceIdentity, HardwareIdentityRequirements,
    InterruptAcknowledgeAuthorization, InterruptAcknowledgeAuthorizationSelector,
    IoAuthorizationBasis, IoCommitAuthorization, IoCommitAuthorizationSelector,
    IoCommitRuntimeIdentity, IoDirection, IoOperationId, IoReadAuthorization,
    IoReadAuthorizationSelector, IoReadDriveDisposition, IoReadEffectDisposition, IoReadEffectId,
    IoReadOperationContract, IoReadSampleBoundary, PortMatch, ProfileIdentity,
    SmsHardwareProfileIdentity, SoftwareDeviceModelIdentity, resolve_io_commit_authorization,
    resolve_io_read_authorization,
    resolve_software_compatibility_interrupt_acknowledge_authorization,
    resolve_software_compatibility_io_commit_authorization,
    resolve_software_compatibility_io_read_authorization,
};
use sun_device_contracts::{
    CompatibilityBoundary, EvidenceClass as DeviceEvidenceClass, IoCommitRendezvous,
};
use sun_performance::ProfileRecorder;
pub use sun_performance::{ProfileMetric, ProfileMode, ProfileSnapshot};
use sun_sms_memory::{
    BusRead, CARTRIDGE_ADDRESS_END, SYSTEM_RAM_MIRROR_END, SYSTEM_RAM_START,
    SegaMapperWriteAuthorization, SegaMapperWriteError, SegaMapperWriteReceipt, SmsMemory,
};
use sun_sms_psg::{INPUT_CLOCK_DIVIDER, PsgDigitalOutput, SmsPsg};
use sun_sms_vdp::{SmsVdp, VdpRenderError, VdpRgbStaticFrame};
pub use sun_sms_ym2413::{SmsYm2413, SmsYm2413SnapshotV1, Ym2413DigitalOutput};
use sun_z80_bus_adapter::Z80BusAdapter;
use sun_z80_chronos_bridge::{BridgeError, GrantDecision, Z80BridgeResetReceipt, Z80ChronosBridge};
use sun_z80_core::{
    InterruptAcknowledgePhase, M1Phase, MemoryWritePhase, Z80, Z80Action, Z80ArchitecturalState,
    Z80InterruptMode, Z80Registers, Z80TStateInput,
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

    fn contract_identity(self) -> Option<SoftwareDeviceModelIdentity> {
        SoftwareDeviceModelIdentity::new(self.id, self.revision, self.contract_revision)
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
    GenerationExhausted,
    ResetAuthorityOwnerMismatch,
    ResetAuthorityGenerationMismatch,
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
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct SmsMachineContext {
    profile: ProfileIdentity,
    device_model: DeviceModelIdentity,
    hardware: DeviceIdentity,
    sms_hardware_profile: Option<SmsHardwareProfileIdentity>,
    z80_owner: u64,
    generation: u64,
}

impl SmsMachineContext {
    pub(crate) const fn new(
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
            sms_hardware_profile: None,
            z80_owner,
            generation,
        })
    }
}

/// Stateful generation allocator owned by one SMS composition lineage.
/// A replacement context always receives a strictly newer generation; the
/// allocator never wraps. The caller must allocate a distinct owner ID for a
/// new lineage (including a fresh process lifetime if old tokens may survive).
#[derive(Debug)]
pub struct SmsMachineContextAuthority {
    z80_owner: u64,
    next_generation: Option<u64>,
}

impl SmsMachineContextAuthority {
    pub fn new(z80_owner: u64) -> Result<Self, ContextError> {
        if z80_owner == 0 {
            return Err(ContextError::ZeroZ80Owner);
        }
        Ok(Self {
            z80_owner,
            next_generation: Some(1),
        })
    }

    pub const fn z80_owner(&self) -> u64 {
        self.z80_owner
    }

    /// Allocate a context with an explicit structured physical SMS identity.
    /// The legacy DeviceIdentity remains a coarse family/revision fence; it is
    /// not used as a substitute for any structured field.
    pub fn next_context_with_sms_hardware_profile(
        &mut self,
        profile: ProfileIdentity,
        device_model: DeviceModelIdentity,
        hardware: DeviceIdentity,
        sms_hardware_profile: SmsHardwareProfileIdentity,
    ) -> Result<SmsMachineContext, ContextError> {
        let generation = self
            .next_generation
            .ok_or(ContextError::GenerationExhausted)?;
        let mut context =
            SmsMachineContext::new(profile, device_model, hardware, self.z80_owner, generation)?;
        context.sms_hardware_profile = Some(sms_hardware_profile);
        self.next_generation = generation.checked_add(1);
        Ok(context)
    }

    /// Allocate the next immutable context for this owner. A failed allocation
    /// never wraps or reuses a generation.
    pub fn next_context(
        &mut self,
        profile: ProfileIdentity,
        device_model: DeviceModelIdentity,
        hardware: DeviceIdentity,
    ) -> Result<SmsMachineContext, ContextError> {
        let generation = self
            .next_generation
            .ok_or(ContextError::GenerationExhausted)?;
        let context =
            SmsMachineContext::new(profile, device_model, hardware, self.z80_owner, generation)?;
        self.next_generation = generation.checked_add(1);
        Ok(context)
    }

    fn next_generation_for_reset(&self, context: &SmsMachineContext) -> Result<u64, ContextError> {
        if self.z80_owner != context.z80_owner {
            return Err(ContextError::ResetAuthorityOwnerMismatch);
        }
        let expected = context
            .generation
            .checked_add(1)
            .ok_or(ContextError::GenerationExhausted)?;
        if self.next_generation != Some(expected) {
            return Err(ContextError::ResetAuthorityGenerationMismatch);
        }
        Ok(expected)
    }
}

impl SmsMachineContext {
    pub const fn profile(&self) -> ProfileIdentity {
        self.profile
    }
    pub const fn device_model(&self) -> DeviceModelIdentity {
        self.device_model
    }
    pub const fn hardware(&self) -> DeviceIdentity {
        self.hardware
    }
    pub const fn sms_hardware_profile(&self) -> Option<SmsHardwareProfileIdentity> {
        self.sms_hardware_profile
    }
    pub const fn z80_owner(&self) -> u64 {
        self.z80_owner
    }
    pub const fn generation(&self) -> u64 {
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
            || self.sms_hardware_profile != candidate.sms_hardware_profile
        {
            return Err(ContextError::IncompatibleContext);
        }

        if self.z80_owner != candidate.z80_owner || self.generation != candidate.generation {
            return Err(ContextError::ObsoleteGeneration);
        }

        Ok(())
    }
}

pub use sun_sms_memory::SegaScopeEye;

/// Logical input state for the SMS Light Phaser optical gun (Controller Port 1).
///
/// The desktop frontend only supplies normalized hardware coordinates (`x` in
/// `0..255`, `y` in `0..239`) and trigger state; optical brightness detection,
/// TH pin assertion (`$DD` bit 6), and VDP H-counter latching (`$7F`) are
/// executed deterministically inside the backend synchronized with the raster.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SmsLightPhaserInput {
    pub enabled: bool,
    pub x: u16,
    pub y: u16,
    pub trigger: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct SmsLightPhaserState {
    input: SmsLightPhaserInput,
    /// Remaining Z80 T-states for which active-low Port A TH (`$DD` bit 6) is
    /// asserted on the current scanline (software-compatibility pulse model;
    /// physical CRT phosphor/photodiode pulse width remains hardware-dependent/UNKNOWN).
    th_low_tstates_remaining: u16,
    /// VDP H-counter value latched on a TH high-to-low transition (read via `$7F`).
    latched_h_counter: u8,
    /// Count of `$7F` H-counter reads observed since boot/restore (for dynamic Light Phaser detection).
    h_counter_reads: u64,
}

impl SmsLightPhaserState {
    #[inline]
    fn advance_tstates(&mut self, tstates: u16) {
        if self.th_low_tstates_remaining > 0 {
            self.th_low_tstates_remaining = self.th_low_tstates_remaining.saturating_sub(tstates);
        }
    }
}

/// Logical controller inputs for the two standard SMS joypads.
///
/// Port encoding is performed by the machine, not by the desktop frontend.
/// SMS controller bits are active-low: a pressed switch clears its input bit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SmsControllerInput {
    pub player1_up: bool,
    pub player1_down: bool,
    pub player1_left: bool,
    pub player1_right: bool,
    pub player1_button_1: bool,
    pub player1_button_2: bool,
    pub player2_up: bool,
    pub player2_down: bool,
    pub player2_left: bool,
    pub player2_right: bool,
    pub player2_button_1: bool,
    pub player2_button_2: bool,
}

impl SmsControllerInput {
    /// Active-low value presented by SMS I/O port $DC.
    pub const fn port_dc_value(self) -> u8 {
        let mut value = 0xFF;
        if self.player1_up {
            value &= !0x01;
        }
        if self.player1_down {
            value &= !0x02;
        }
        if self.player1_left {
            value &= !0x04;
        }
        if self.player1_right {
            value &= !0x08;
        }
        if self.player1_button_1 {
            value &= !0x10;
        }
        if self.player1_button_2 {
            value &= !0x20;
        }
        if self.player2_up {
            value &= !0x40;
        }
        if self.player2_down {
            value &= !0x80;
        }
        value
    }

    /// Active-low value presented by SMS I/O port $DD.
    /// Reset, cartridge CONT and TH inputs remain released/high in this slice.
    pub const fn port_dd_value(self) -> u8 {
        let mut value = 0xFF;
        if self.player2_left {
            value &= !0x01;
        }
        if self.player2_right {
            value &= !0x02;
        }
        if self.player2_button_1 {
            value &= !0x04;
        }
        if self.player2_button_2 {
            value &= !0x08;
        }
        value
    }
}

/// Cheap cumulative counters for work completed by the composed SMS machine.
/// These are host-side diagnostics only and are deliberately excluded from snapshots.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SmsMachinePerformanceCounters {
    pub z80_tstates_completed: u64,
    pub z80_instructions_completed: u64,
    pub chronos_clock_cycles_advanced: u64,
    pub bus_transactions_completed: u64,
    pub memory_read_transactions: u64,
    pub memory_write_transactions: u64,
    pub io_read_transactions: u64,
    pub io_write_transactions: u64,
    pub wait_samples_recorded: u64,
    pub psg_input_clocks_advanced: u64,
    /// BASE, CB, ED, DD, FD, DDCB and FDCB instruction counts (DEEP only).
    pub instruction_family_counts: [u64; 7],
}

/// First composition root for the SMS vertical slice.
///
/// The supplied clock and all device initial states are explicit inputs. This
/// constructor does not select a clock ratio, reset profile, mapper, VDP state,
/// or PSG divider phase. The stepping API permits M1/memory reads and decoded
/// enabled system-RAM writes at the existing transaction-completion boundary.
/// Under the explicit `sms1-ntsc-japan` software-compatibility profile, Standard
/// Sega mapper writes (`FFFDÔÇôFFFF` under slot preconditions and `FFFC` values
/// `0x00`/`0x80` only), PSG writes on low-byte `$40-$7F` (A7:A6 = 01), canonical VDP
/// `$BE` R/W, and `$BF` W are admitted; `$BF` read and all other device I/O
/// remain fail-closed/blocked. Physical identity remains `UNKNOWN`.
/// Configurable virtual YM2413 (OPLL) software-compatibility mode.
///
/// This is an emulation/software-compatibility setting, independent of console
/// region, model (SMS1/SMS2), or physical hardware identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FmDeviceMode {
    /// Disable the virtual YM2413 completely; `$F0-$F2` produce no FM effect.
    #[default]
    Off,
    /// Expose the virtual YM2413 across any region so software that implements
    /// the YM2413 protocol (`$F0`/`$F1`/`$F2`) can detect and use it dynamically,
    /// while non-FM software continues using PSG only.
    Auto,
    /// Explicitly force the virtual YM2413 active (for hacks, homebrew, or
    /// unknown ROMs without requiring hash registration).
    On,
}

/// Dynamic observation of YM2413 I/O port activity (`$F0`, `$F1`, `$F2`).
///
/// A single isolated port write is intentionally NOT treated as definitive
/// evidence that a ROM requires FM (`fm_usage_confirmed()` requires either a
/// real register address+data pair or a `$F2` detection/enable sequence).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FmUsageObservation {
    pub address_writes: u64,
    pub data_writes: u64,
    pub control_writes: u64,
    pub control_reads: u64,
    pub fm_output_enabled_observed: bool,
}

impl FmUsageObservation {
    /// Returns `true` only when observed port traffic demonstrates multi-step
    /// YM2413 protocol usage rather than a single isolated port write.
    pub const fn fm_usage_confirmed(&self) -> bool {
        (self.address_writes >= 1 && self.data_writes >= 1)
            || (self.control_reads >= 1
                && self.control_writes >= 1
                && self.fm_output_enabled_observed)
    }
}

/// Maximum number of SDSC data-port (`$FD`) bytes retained by the diagnostic
/// capture. Writes beyond the cap still complete normally; only retention
/// stops, so a runaway stream cannot grow machine state without bound.
pub const SDSC_CAPTURE_CAPACITY_BYTES: usize = 64 * 1024;

#[derive(Debug)]
pub struct SmsMachine {
    context: SmsMachineContext,
    bridge: Z80ChronosBridge,
    memory: SmsMemory,
    vdp: SmsVdp,
    psg: SmsPsg,
    ym2413: Option<SmsYm2413>,
    fm_mode: FmDeviceMode,
    fm_audio_control: u8,
    fm_usage: FmUsageObservation,
    controller_port_3f: u8,
    /// SDSC Debug Console diagnostic sink: raw bytes written to `$FD`.
    /// Bounded by [`SDSC_CAPTURE_CAPACITY_BYTES`]; diagnostic-only state,
    /// never a peripheral effect. See `docs/compatibility/SMS_SDSC_DEBUG_CONSOLE_20270101.md`.
    sdsc_data_capture: Vec<u8>,
    /// Most recent byte written to the SDSC control port `$FC`.
    sdsc_last_control: u8,
    /// Latched when SDSC control command `$01` (suspend/finish) is written.
    sdsc_finished: bool,
    /// Most recent byte sampled by the CPU from the memory bus (opcode or
    /// operand fetch). On SMS1 profiles this is the open-bus byte returned
    /// by reads in the low I/O window `$00-$3F`; see
    /// `docs/compatibility/SMS_IO_LOW_PORT_READ_WINDOW_20270101.md`.
    last_memory_sampled_byte: u8,
    export_th_readback: bool,
    controller_input: SmsControllerInput,
    light_phaser: SmsLightPhaserState,
    active_instruction_id: Option<u64>,
    // Keep the exact WAIT observation until CHRONOS grants its sampling T-state.
    pending_wait_sample: Option<WaitSampleInput>,
    wait_sample_cursor: Option<WaitSampleCursor>,
    vdp_raster_cursor: Option<SmsVdpRasterCursor>,
    last_vdp_boundary_at: Option<MachineTime>,
    software_raster_driver: Option<SmsSoftwareRasterDriver>,
    #[cfg(test)]
    io_commit_authorization: Option<IoCommitAuthorization>,
    pending_io_write_authorization: Option<PendingIoWriteAuthorization>,
    pending_io_read_authorization: Option<PendingIoReadAuthorization>,
    pending_mapper_write_authorization: Option<PendingMapperWriteAuthorization>,
    last_mapper_write_receipt: Option<SegaMapperWriteReceipt>,
    performance_counters: SmsMachinePerformanceCounters,
    profile_recorder: ProfileRecorder,
    deep_prefix_state: u8,
    is_sms1_software_compat: bool,
    cached_vdp_data_write_auth: Option<IoCommitAuthorization>,
    cached_vdp_control_write_auth: Option<IoCommitAuthorization>,
    cached_psg_write_auth: Option<IoCommitAuthorization>,
}

impl SmsMachine {
    /// Compatibility constructor using deterministic synthetic extension state.
    ///
    /// The default extension values are not physical Z80/SMS power-on or reset
    /// values. Hardware/profile owners should use
    /// [`new_with_architectural_state`] with an explicit initial state.
    pub fn new(
        context: SmsMachineContext,
        clock: ClockDomain,
        registers: Z80Registers,
        memory: SmsMemory,
        vdp: SmsVdp,
        psg: SmsPsg,
    ) -> Self {
        Self::new_with_architectural_state(
            context,
            clock,
            registers,
            Z80ArchitecturalState::synthetic_zeroed(),
            memory,
            vdp,
            psg,
        )
    }

    /// Compose the SMS machine with an explicit full Z80 architectural state.
    ///
    /// This constructor does not apply a hardware reset profile or infer
    /// unspecified register contents.
    pub fn new_with_architectural_state(
        context: SmsMachineContext,
        clock: ClockDomain,
        registers: Z80Registers,
        architectural_state: Z80ArchitecturalState,
        memory: SmsMemory,
        vdp: SmsVdp,
        psg: SmsPsg,
    ) -> Self {
        let cpu = Z80::new_with_identity_and_architectural_state(
            registers,
            architectural_state,
            context.z80_owner,
            context.generation,
        );
        let adapter = Z80BusAdapter::new(context.z80_owner, context.generation);
        let bridge = Z80ChronosBridge::new(clock, cpu, adapter);
        let is_sms1_software_compat = compute_is_sms1_software_compatibility_context(&context);

        let mut machine = Self {
            context,
            bridge,
            memory,
            vdp,
            psg,
            ym2413: None,
            fm_mode: FmDeviceMode::Off,
            fm_audio_control: 0,
            fm_usage: FmUsageObservation::default(),
            // SMS1_NTSC_JAPAN software-profile all-input default; not a universal physical reset claim.
            controller_port_3f: 0xFF,
            sdsc_data_capture: Vec::new(),
            sdsc_last_control: 0,
            sdsc_finished: false,
            last_memory_sampled_byte: 0xFF,
            export_th_readback: false,
            controller_input: SmsControllerInput::default(),
            light_phaser: SmsLightPhaserState::default(),
            active_instruction_id: None,
            pending_wait_sample: None,
            wait_sample_cursor: None,
            vdp_raster_cursor: None,
            last_vdp_boundary_at: None,
            software_raster_driver: None,
            #[cfg(test)]
            io_commit_authorization: None,
            pending_io_write_authorization: None,
            pending_io_read_authorization: None,
            pending_mapper_write_authorization: None,
            last_mapper_write_receipt: None,
            performance_counters: SmsMachinePerformanceCounters::default(),
            profile_recorder: ProfileRecorder::default(),
            deep_prefix_state: 0,
            is_sms1_software_compat,
            cached_vdp_data_write_auth: None,
            cached_vdp_control_write_auth: None,
            cached_psg_write_auth: None,
        };
        machine.refresh_cached_io_write_authorizations();
        machine
    }

    fn refresh_cached_io_write_authorizations(&mut self) {
        if self.is_sms1_software_compat {
            self.cached_vdp_data_write_auth = IoOperationId::new("sms1.vdp.data-write")
                .zip(PortMatch::new(0x0080, 0x00C1))
                .and_then(|(op, port)| self.resolve_io_write_authorization(op, port).ok());
            self.cached_vdp_control_write_auth = IoOperationId::new("sms1.vdp.control-write")
                .zip(PortMatch::new(0x0081, 0x00C1))
                .and_then(|(op, port)| self.resolve_io_write_authorization(op, port).ok());
            self.cached_psg_write_auth = IoOperationId::new("sms1.psg.data-write")
                .zip(PortMatch::new(0x0040, 0x00C0))
                .and_then(|(op, port)| self.resolve_io_write_authorization(op, port).ok());
        } else {
            self.cached_vdp_data_write_auth = None;
            self.cached_vdp_control_write_auth = None;
            self.cached_psg_write_auth = None;
        }
    }

    /// Configure the virtual YM2413 (OPLL) FM device mode (`Off`, `Auto`, `On`).
    ///
    /// Availability is governed by software compatibility and emulation policy,
    /// independent of console region (NTSC-J, NTSC Export, PAL, PAL-M) or model
    /// (SMS1/SMS2), and never implies physical hardware verification.
    pub fn set_fm_mode(&mut self, mode: FmDeviceMode) {
        self.fm_mode = mode;
        match mode {
            FmDeviceMode::Off => {
                self.ym2413 = None;
                self.fm_audio_control = 0;
            }
            FmDeviceMode::Auto | FmDeviceMode::On => {
                if self.ym2413.is_none() {
                    self.ym2413 = Some(SmsYm2413::new());
                    self.fm_audio_control = 0;
                }
            }
        }
    }

    pub const fn fm_mode(&self) -> FmDeviceMode {
        self.fm_mode
    }

    pub const fn fm_usage_observation(&self) -> FmUsageObservation {
        self.fm_usage
    }

    /// Enable or disable the optional YM2413 (OPLL) FM Sound Unit.
    ///
    /// Enabling attaches a freshly reset YM2413 core (`FmDeviceMode::Auto`) and
    /// routes `$F0`/`$F1`/`$F2` to it; disabling detaches it (`FmDeviceMode::Off`).
    pub fn set_ym2413_enabled(&mut self, enabled: bool) {
        self.set_fm_mode(if enabled {
            FmDeviceMode::Auto
        } else {
            FmDeviceMode::Off
        });
    }

    pub const fn ym2413_enabled(&self) -> bool {
        self.ym2413.is_some()
    }

    pub const fn ym2413(&self) -> Option<&SmsYm2413> {
        self.ym2413.as_ref()
    }

    pub const fn fm_audio_control(&self) -> u8 {
        self.fm_audio_control
    }

    /// Raw bytes captured from the SDSC Debug Console data port (`$FD`).
    ///
    /// Diagnostic sink only: test ROMs such as ZEXDOC/ZEXALL stream their
    /// results here. The capture is bounded (see
    /// [`SDSC_CAPTURE_CAPACITY_BYTES`]); once full, further bytes still
    /// complete the I/O transaction but are no longer retained.
    pub fn sdsc_data_capture(&self) -> &[u8] {
        &self.sdsc_data_capture
    }

    /// Most recent byte written to the SDSC control port (`$FC`).
    pub const fn sdsc_last_control(&self) -> u8 {
        self.sdsc_last_control
    }

    /// Whether SDSC control command `$01` (suspend/finish) has been written.
    pub const fn sdsc_finished(&self) -> bool {
        self.sdsc_finished
    }

    /// Most recent byte sampled by the CPU from the memory bus (opcode or
    /// operand fetch). On SMS1 profiles this is the open-bus byte returned
    /// by reads in the low I/O window `$00-$3F`.
    pub const fn last_memory_sampled_byte(&self) -> u8 {
        self.last_memory_sampled_byte
    }

    #[inline]
    fn decode_io_read(&self, port_address: u16) -> Option<SmsIoReadTarget> {
        if self.ym2413.is_some() && (port_address as u8) == 0xF2 {
            Some(SmsIoReadTarget::FmAudioControl)
        } else {
            decode_sms_io_read(port_address)
        }
    }

    /// Return the explicit inactive `/WAIT` observation for the `sms1-ntsc-japan`
    /// software-compatibility profile strictly when `action` targets an admitted
    /// operation.
    ///
    /// Physical SMS1 `/WAIT` timing remains `UNKNOWN`. This policy never runs for
    /// unadmitted I/O (HCounter reads `$7F` and mirrors, other unknown ports),
    /// unsupported `FFFC` control bits,
    /// unmapped memory, unsupported VDP register writes, or non-compatibility
    /// contexts; those remain fail-closed (`None`). `$7E` VCounter reads,
    /// `$DC/$DD` reads, `$3E` RAM/I/O control and `$3F` controller-port writes
    /// have separate profile-scoped authorizations.
    pub fn software_modeled_wait_sample(&self, action: Z80Action) -> Option<WaitSampleInput> {
        if !self.is_sms1_software_compatibility_context() {
            return None;
        }
        let inactive = WaitSampleInput {
            source: WaitSource::SoftwareProfile,
            asserted: false,
        };
        match action {
            Z80Action::M1(pins) if pins.wait_sample => {
                matches!(self.memory.read(pins.address), BusRead::Driven(_)).then_some(inactive)
            }
            Z80Action::MemoryRead(pins) if pins.wait_sample => {
                let read = self.memory.read(pins.address);
                let admitted = matches!(read, BusRead::Driven(_))
                    || (self.memory.bios().is_some() && matches!(read, BusRead::OpenBus));
                admitted.then_some(inactive)
            }
            Z80Action::MemoryWrite(pins) if pins.wait_sample => {
                let system_ram_target = pins.address >= SYSTEM_RAM_START
                    && pins.address <= SYSTEM_RAM_MIRROR_END
                    && self.memory.memory_control().system_ram_enabled();
                if system_ram_target {
                    return self
                        .pending_mapper_write_authorization
                        .is_none()
                        .then_some(inactive);
                }
                if self.is_admitted_software_bios_memory_write(pins.address, pins.data)
                    || self.is_admitted_software_rom_no_effect_write(pins.address)
                {
                    return Some(inactive);
                }
                let cartridge_write_target = (0xFFFC..=0xFFFF).contains(&pins.address)
                    || (0x8000..=0xBFFF).contains(&pins.address)
                    || ((SYSTEM_RAM_START..=SYSTEM_RAM_MIRROR_END).contains(&pins.address)
                        && !self.memory.memory_control().system_ram_enabled());
                if cartridge_write_target {
                    let admitted = match self.pending_mapper_write_authorization {
                        Some(pending) => pending.matches(pins),
                        None if pins.phase == MemoryWritePhase::T1 => self
                            .memory
                            .authorize_software_compatibility_mapper_write(pins.address, pins.data)
                            .is_ok(),
                        None => false,
                    };
                    return admitted.then_some(inactive);
                }
                None
            }
            Z80Action::IoRead(pins) if pins.wait_sample => {
                let decoded = self.decode_io_read(pins.port_address)?;
                let (operation_name, port_value, port_mask, effect_disposition, drive_disposition) =
                    match decoded {
                        SmsIoReadTarget::VdpData => (
                            "sms1.vdp.data-read",
                            0x0080,
                            0x00C1,
                            IoReadEffectDisposition::StatefulSample {
                                effect: IoReadEffectId::new("sms1.vdp.data-read")?,
                            },
                            IoReadDriveDisposition::FullByteDriven,
                        ),
                        SmsIoReadTarget::VdpVCounter => {
                            self.current_v_counter_value().ok()?;
                            (
                                "sms1.vdp.v-counter-read",
                                0x0040,
                                0x00C1,
                                IoReadEffectDisposition::NoStateMutation,
                                IoReadDriveDisposition::FullByteDriven,
                            )
                        }
                        SmsIoReadTarget::VdpStatus => (
                            "sms1.vdp.status-read",
                            0x0081,
                            0x00C1,
                            IoReadEffectDisposition::StatefulSample {
                                effect: IoReadEffectId::new("sms1.vdp.status-read")?,
                            },
                            IoReadDriveDisposition::SoftwareCompatibilityByte,
                        ),
                        SmsIoReadTarget::VdpHCounter => (
                            "sms1.vdp.h-counter-read",
                            0x0041,
                            0x00C1,
                            IoReadEffectDisposition::NoStateMutation,
                            IoReadDriveDisposition::FullByteDriven,
                        ),
                        // Controller reads are input samples: authorization does not mutate device state.
                        SmsIoReadTarget::ControllerPortA => (
                            "sms1.controller.port-a-read",
                            0x00C0,
                            0x00C1,
                            IoReadEffectDisposition::NoStateMutation,
                            IoReadDriveDisposition::FullByteDriven,
                        ),
                        SmsIoReadTarget::ControllerPortB => (
                            "sms1.controller.port-b-read",
                            0x00C1,
                            0x00C1,
                            IoReadEffectDisposition::NoStateMutation,
                            IoReadDriveDisposition::FullByteDriven,
                        ),
                        SmsIoReadTarget::FmAudioControl => (
                            "sms1.fm.audio-control-read",
                            0x00F2,
                            0x00FF,
                            IoReadEffectDisposition::NoStateMutation,
                            IoReadDriveDisposition::FullByteDriven,
                        ),
                        SmsIoReadTarget::LowPortWindow => (
                            self.low_port_read_operation(),
                            0x0000,
                            0x00C0,
                            IoReadEffectDisposition::NoStateMutation,
                            IoReadDriveDisposition::FullByteDriven,
                        ),
                    };
                let admitted = match self.pending_io_read_authorization {
                    Some(pending) => pending.matches(pins),
                    None if pins.phase == sun_z80_core::IoCyclePhase::T1 => {
                        let operation = IoOperationId::new(operation_name)?;
                        let port = PortMatch::new(port_value, port_mask)?;
                        let Ok(authorization) = self.resolve_io_read_authorization_with_effect(
                            operation,
                            port,
                            effect_disposition,
                            drive_disposition,
                        ) else {
                            return None;
                        };
                        self.io_read_authorization_matches_context(
                            authorization,
                            operation,
                            port,
                            effect_disposition,
                            drive_disposition,
                        ) && authorization.authorizes_port_read(pins.port_address)
                    }
                    None => false,
                };
                admitted.then_some(inactive)
            }
            Z80Action::InterruptAcknowledge(pins) if pins.wait_sample => {
                let mode = match pins.interrupt_mode {
                    Z80InterruptMode::Mode0 => 0,
                    Z80InterruptMode::Mode1 => 1,
                    Z80InterruptMode::Mode2 => 2,
                };
                self.resolve_interrupt_acknowledge_authorization(mode)
                    .ok()
                    .map(|_| inactive)
            }
            Z80Action::IoWrite(pins) if pins.wait_sample => {
                let decoded = self.decode_io_write(pins.port_address, pins.data)?;
                if !decoded.is_software_compatibility() {
                    return None;
                }
                let admitted = match self.pending_io_write_authorization {
                    Some(pending) => {
                        pending.matches(pins, decoded)
                            && self.io_write_is_authorized(pins, pending.authorization)
                    }
                    None if pins.phase == sun_z80_core::IoCyclePhase::T1 => {
                        let authorization = self
                            .resolve_decoded_io_write_authorization(decoded, pins.port_address)?;
                        self.io_write_is_authorized(pins, authorization)
                    }
                    None => false,
                };
                admitted.then_some(inactive)
            }
            _ => None,
        }
    }

    fn is_admitted_software_bios_memory_write(&self, address: u16, value: u8) -> bool {
        if !self.is_sms1_software_compatibility_context()
            || self.pending_mapper_write_authorization.is_some()
            || self.memory.bios().is_none()
            || !self.memory.memory_control().bios_slot_selected()
        {
            return false;
        }
        if (0xFFFC..=0xFFFF).contains(&address) {
            return address != 0xFFFC || (value & !0x80 == 0);
        }
        address <= CARTRIDGE_ADDRESS_END
    }

    fn is_admitted_software_rom_no_effect_write(&self, address: u16) -> bool {
        if !self.is_sms1_software_compatibility_context()
            || self.pending_mapper_write_authorization.is_some()
        {
            return false;
        }
        let memory_control = self.memory.memory_control();
        if memory_control.expansion_enabled()
            || !memory_control.cartridge_slot_selected()
            || memory_control.bios_slot_selected()
        {
            return false;
        }
        let Some(cartridge) = self.memory.cartridge_opt() else {
            return false;
        };
        if (0xFFFC..=0xFFFF).contains(&address)
            && !matches!(
                cartridge.mapper_kind(),
                sun_sms_memory::MapperKind::Linear | sun_sms_memory::MapperKind::Sega
            )
        {
            return true;
        }
        if address > CARTRIDGE_ADDRESS_END {
            return false;
        }
        match cartridge.sega_control() {
            Some(control) => {
                // Retail mask-ROM cartridges are immutable regardless of $FFFC bit 7.
                // Slot 2 ($8000-$BFFF) with bit 3 set routes to the cartridge SRAM authorization path.
                !(address >= 0x8000 && control & 0x08 != 0)
            }
            // Non-Sega ROM cartridges (Linear, Codemasters, Korean, MSX, Nemesis, Janggun, 4PAK):
            // writes in $0000-$BFFF route directly through SmsMemory::write at the commit boundary.
            None => true,
        }
    }

    #[inline]
    fn is_sms1_software_compatibility_context(&self) -> bool {
        self.is_sms1_software_compat
    }

    /// Resolve the declared software profile for this machine context.
    /// Returns the matching admitted profile; falls back to SMS1_NTSC_JAPAN
    /// only when no declared profile matches (unreachable for admitted
    /// software-compatibility contexts, which are validated at construction).
    fn software_profile(&self) -> SmsSoftwareProfile {
        [
            SMS1_NTSC_JAPAN,
            SMS1_NTSC_EXPORT,
            SMS1_PAL_EUROPE,
            SMS1_PAL_M_BRAZIL,
            SMS2_NTSC_EXPORT,
            SMS2_PAL_EUROPE,
            SMS2_PAL_M_BRAZIL,
        ]
        .into_iter()
        .find(|profile| {
            profile.profile_identity() == Some(self.context.profile)
                && self.context.device_model.contract_identity()
                    == SoftwareDeviceModelIdentity::new(
                        profile.id(),
                        profile.revision(),
                        profile.contract_revision(),
                    )
        })
        .unwrap_or(SMS1_NTSC_JAPAN)
    }

    /// Operation ID for the low I/O read window `$00-$3F`, selected by the
    /// declared console model: SMS1 profiles sample the open-bus byte,
    /// SMS2 profiles sample `$FF`. See
    /// `docs/compatibility/SMS_IO_LOW_PORT_READ_WINDOW_20270101.md`.
    fn low_port_read_operation(&self) -> &'static str {
        match self.software_profile().console() {
            SmsConsoleModel::MasterSystem2 => "sms1.io.low-port-read-ff",
            SmsConsoleModel::MasterSystem1 => "sms1.io.low-port-read-open-bus",
        }
    }
}

fn compute_is_sms1_software_compatibility_context(context: &SmsMachineContext) -> bool {
    if context.hardware.family() != "sms-physical-identity-unresolved"
        || context.hardware.revision() != sun_device_contracts::DeviceRevision::Unknown
        || context.sms_hardware_profile.is_some()
    {
        return false;
    }
    [
        SMS1_NTSC_JAPAN,
        SMS1_NTSC_EXPORT,
        SMS1_PAL_EUROPE,
        SMS1_PAL_M_BRAZIL,
        SMS2_NTSC_EXPORT,
        SMS2_PAL_EUROPE,
        SMS2_PAL_M_BRAZIL,
    ]
    .into_iter()
    .any(|profile| {
        let expected_profile = profile.profile_identity();
        let expected_model = SoftwareDeviceModelIdentity::new(
            profile.id(),
            profile.revision(),
            profile.contract_revision(),
        );
        expected_profile == Some(context.profile)
            && context.device_model.contract_identity() == expected_model
    })
}

impl SmsMachine {
    #[inline]
    fn resolve_decoded_io_write_authorization(
        &self,
        decoded: SmsIoWriteTarget,
        port_address: u16,
    ) -> Option<IoCommitAuthorization> {
        match decoded {
            SmsIoWriteTarget::VdpData => {
                if let Some(auth) = self.cached_vdp_data_write_auth {
                    return Some(auth);
                }
            }
            SmsIoWriteTarget::VdpControl => {
                if let Some(auth) = self.cached_vdp_control_write_auth {
                    return Some(auth);
                }
            }
            SmsIoWriteTarget::PsgSoftwareCompatibility => {
                if let Some(auth) = self.cached_psg_write_auth {
                    return Some(auth);
                }
            }
            _ => {}
        }
        let port = Self::io_write_port_match(decoded, port_address)?;
        let operation = IoOperationId::new(decoded.operation_id())?;
        self.resolve_io_write_authorization(operation, port).ok()
    }

    /// Resolve an exact operation capability from this immutable machine context.
    /// Software compatibility uses its separate registry and leaves all physical
    /// identity fields UNKNOWN; hardware-backed operations retain the nine-field path.
    pub fn resolve_io_write_authorization(
        &self,
        operation: IoOperationId,
        port: PortMatch,
    ) -> Result<IoCommitAuthorization, AuthorizationError> {
        let software_model = self
            .context
            .device_model
            .contract_identity()
            .ok_or(AuthorizationError::InvalidSelector)?;
        let runtime = IoCommitRuntimeIdentity::new(self.context.z80_owner, self.context.generation)
            .ok_or(AuthorizationError::InvalidSelector)?;
        let selector = IoCommitAuthorizationSelector::new(
            self.context.profile,
            software_model,
            self.context.hardware,
            operation,
            port,
            IoDirection::Write,
        );
        if self.is_sms1_software_compatibility_context() {
            return resolve_software_compatibility_io_commit_authorization(selector, runtime);
        }
        let Some(hardware_profile) = self.context.sms_hardware_profile else {
            return Err(AuthorizationError::Blocked);
        };
        let requirements = HardwareIdentityRequirements::new([true; 9]);
        resolve_io_commit_authorization(
            selector.with_sms_hardware_profile(hardware_profile, requirements),
            runtime,
        )
    }

    /// Resolve a profile-scoped I/O read capability. The drive disposition is
    /// selected per operation and cannot promote software compatibility into
    /// physical electrical-drive evidence.
    pub fn resolve_io_read_authorization(
        &self,
        operation: IoOperationId,
        port: PortMatch,
    ) -> Result<IoReadAuthorization, AuthorizationError> {
        let effect = IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId::new(operation.as_str())
                .ok_or(AuthorizationError::InvalidSelector)?,
        };
        self.resolve_io_read_authorization_with_effect(
            operation,
            port,
            effect,
            IoReadDriveDisposition::FullByteDriven,
        )
    }

    fn resolve_io_read_authorization_with_effect(
        &self,
        operation: IoOperationId,
        port: PortMatch,
        effect_disposition: IoReadEffectDisposition,
        drive_disposition: IoReadDriveDisposition,
    ) -> Result<IoReadAuthorization, AuthorizationError> {
        let software_model = self
            .context
            .device_model
            .contract_identity()
            .ok_or(AuthorizationError::InvalidSelector)?;
        let runtime = IoCommitRuntimeIdentity::new(self.context.z80_owner, self.context.generation)
            .ok_or(AuthorizationError::InvalidSelector)?;
        let contract = IoReadOperationContract::new(
            IoReadSampleBoundary::T3Inference,
            effect_disposition,
            drive_disposition,
        );
        let selector = IoReadAuthorizationSelector::new(
            self.context.profile,
            software_model,
            self.context.hardware,
            operation,
            port,
            contract,
        );
        if self.is_sms1_software_compatibility_context() {
            return resolve_software_compatibility_io_read_authorization(selector, runtime);
        }
        let Some(hardware_profile) = self.context.sms_hardware_profile else {
            return Err(AuthorizationError::Blocked);
        };
        let requirements = HardwareIdentityRequirements::new([true; 9]);
        resolve_io_read_authorization(
            selector.with_sms_hardware_profile(hardware_profile, requirements),
            runtime,
        )
    }

    /// Resolve the exact SMS1 software-compatibility INTACK capability.
    /// This is separate from the physical nine-field identity registry.
    pub fn resolve_interrupt_acknowledge_authorization(
        &self,
        mode: u8,
    ) -> Result<InterruptAcknowledgeAuthorization, AuthorizationError> {
        if !self.is_sms1_software_compatibility_context() {
            return Err(AuthorizationError::Blocked);
        }
        let software_model = self
            .context
            .device_model
            .contract_identity()
            .ok_or(AuthorizationError::InvalidSelector)?;
        let runtime = IoCommitRuntimeIdentity::new(self.context.z80_owner, self.context.generation)
            .ok_or(AuthorizationError::InvalidSelector)?;
        let operation = IoOperationId::new("sms1.vdp.interrupt-acknowledge")
            .ok_or(AuthorizationError::InvalidSelector)?;
        let selector = InterruptAcknowledgeAuthorizationSelector::new(
            self.context.profile,
            software_model,
            self.context.hardware,
            operation,
        );
        let authorization =
            resolve_software_compatibility_interrupt_acknowledge_authorization(selector, runtime)?;
        if !authorization.authorizes_mode(mode) {
            return Err(AuthorizationError::Blocked);
        }
        Ok(authorization)
    }

    pub fn begin_instruction(&mut self) -> Result<u64, SmsMachineError> {
        let instruction_id = self
            .bridge
            .begin_instruction()
            .map_err(SmsMachineError::Bridge)?;
        self.active_instruction_id = Some(instruction_id);
        Ok(instruction_id)
    }

    /// Assert the CPU RESET input for the admitted SMS1 software profile.
    ///
    /// The caller supplies the same generation authority that created this
    /// machine context. CPU/adapter generations advance together; CHRONOS time,
    /// memory, VDP, PSG, controller inputs and raster progress are preserved.
    /// Pending device authorizations are discarded only after the bridge has
    /// safely fenced any cancellable bus transaction.
    pub fn reset_cpu(
        &mut self,
        authority: &mut SmsMachineContextAuthority,
    ) -> Result<Z80BridgeResetReceipt, SmsMachineError> {
        if !self.is_sms1_software_compatibility_context() {
            return Err(SmsMachineError::ResetProfileUnsupported);
        }
        let reset_profile = self.software_profile();

        let new_generation = authority.next_generation_for_reset(&self.context)?;
        let cpu_identity = self.bridge.cpu().snapshot();
        if cpu_identity.owner != self.context.z80_owner
            || cpu_identity.generation != self.context.generation
        {
            return Err(SmsMachineError::Bridge(BridgeError::IdentityMismatch));
        }
        let receipt = self.bridge.reset_cpu(reset_profile.z80_reset_policy())?;

        self.context.generation = new_generation;
        self.refresh_cached_io_write_authorizations();
        authority.next_generation = new_generation.checked_add(1);
        self.active_instruction_id = None;
        self.deep_prefix_state = 0;
        self.pending_wait_sample = None;
        self.wait_sample_cursor = None;
        self.pending_io_write_authorization = None;
        self.pending_io_read_authorization = None;
        self.pending_mapper_write_authorization = None;
        self.last_mapper_write_receipt = None;
        self.sdsc_data_capture.clear();
        self.sdsc_last_control = 0;
        self.sdsc_finished = false;
        self.last_memory_sampled_byte = 0xFF;
        #[cfg(test)]
        {
            self.io_commit_authorization = None;
        }

        Ok(receipt)
    }

    /// Set the host-only profiling detail level. NORMAL never reads the host clock.
    pub fn set_profile_mode(&mut self, mode: ProfileMode) {
        if self.profile_recorder.mode() != mode {
            self.profile_recorder.reset();
        }
        self.profile_recorder.set_mode(mode);
        self.deep_prefix_state = 0;
    }

    pub const fn profile_mode(&self) -> ProfileMode {
        self.profile_recorder.mode()
    }

    pub const fn profile_enabled(&self) -> bool {
        self.profile_recorder.is_enabled()
    }

    pub fn profile_snapshot(&self) -> ProfileSnapshot {
        self.profile_recorder.snapshot()
    }

    fn observe_deep_opcode_sample(&mut self, opcode: u8) {
        if self.profile_mode() != ProfileMode::Deep || self.deep_prefix_state == u8::MAX {
            return;
        }
        self.deep_prefix_state = match self.deep_prefix_state {
            0 => match opcode {
                0xCB => 1,
                0xED => 2,
                0xDD => 3,
                0xFD => 4,
                _ => 0,
            },
            3 => match opcode {
                0xCB => 5,
                0xED => 2,
                0xDD => 3,
                0xFD => 4,
                _ => 3,
            },
            4 => match opcode {
                0xCB => 6,
                0xED => 2,
                0xDD => 3,
                0xFD => 4,
                _ => 4,
            },
            prefix => prefix,
        };
    }

    /// Record a duration measured by an adjacent runtime/host stage.
    pub fn record_profile_work(&mut self, metric: ProfileMetric, elapsed_ns: u64, work_units: u64) {
        self.profile_recorder
            .record_work(metric, elapsed_ns, work_units);
    }

    pub const fn performance_counters(&self) -> SmsMachinePerformanceCounters {
        self.performance_counters
    }

    pub fn has_pending_bus_transaction(&self) -> bool {
        let bridge = self.bridge.snapshot();
        bridge.has_pending_grant()
            || bridge.has_pending_endpoint()
            || self.bridge.adapter().has_pending_transaction()
    }

    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, SmsMachineError> {
        let opcode = self
            .bridge
            .acknowledge_instruction_boundary()
            .map_err(SmsMachineError::Bridge)?;
        self.active_instruction_id = None;
        self.performance_counters.z80_instructions_completed = self
            .performance_counters
            .z80_instructions_completed
            .saturating_add(1);
        if self.profile_mode() == ProfileMode::Deep && self.deep_prefix_state <= 6 {
            let family = usize::from(self.deep_prefix_state);
            self.performance_counters.instruction_family_counts[family] =
                self.performance_counters.instruction_family_counts[family].saturating_add(1);
        }
        self.deep_prefix_state = 0;
        Ok(opcode)
    }

    /// Resume a high-level CPU driver after a boundaryless NMI entry.
    ///
    /// NMI entry returns the Z80 to Ready at 0066h without an ordinary
    /// instruction boundary. When a driver still owns the active operation,
    /// start the handler fetch rather than surfacing NoInstructionActive.
    fn next_action_or_begin_after_nmi_entry(&mut self) -> Result<Z80Action, SmsMachineError> {
        match self.bridge.cpu().next_action() {
            Ok(action) => Ok(action),
            Err(sun_z80_core::Z80Error::NoInstructionActive)
                if self.active_instruction_id.is_some() =>
            {
                self.begin_instruction()?;
                self.bridge
                    .cpu()
                    .next_action()
                    .map_err(|error| SmsMachineError::Bridge(BridgeError::Z80(error)))
            }
            Err(error) => Err(SmsMachineError::Bridge(BridgeError::Z80(error))),
        }
    }

    /// Run the supported CPU/bus/memory path without advancing PSG synthesis clocks.
    /// This is used by diagnostics and by the shared Disabled audio policy; all
    /// CPU T-states and non-audio effects still follow the same CHRONOS grants.
    pub fn run_cpu_until<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        wait_sample_provider: F,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let mut capture_written = 0;
        self.run_until_internal::<F, false>(
            constraints,
            max_tstates,
            wait_sample_provider,
            false,
            None,
            &mut capture_written,
        )
    }

    /// Run the currently integrated SMS CPU/PSG path under CHRONOS.
    ///
    /// Each elapsed Z80 clock cycle advances the PSG by one input clock. A cycle
    /// reached by CHRONOS is consumed even if an endpoint obligation holds the CPU
    /// grant; no cycle is consumed when CHRONOS stops before that edge. This 1:1
    /// relationship is an OBSERVATION, not a physical phase/reset claim. The caller supplies the
    /// complete initial PSG state, including divider phase. The admitted Standard Sega mapper
    /// slice and software-profile I/O operations run through their exact machine commit paths;
    /// unsupported mapper and port `$3E` effects remain fail-closed. The profile does not infer
    /// physical identity or timing. Autonomous raster dispatch and frame/PCM output remain
    /// outside this CPU/PSG stepping method. Raster events and VDP-to-Z80 INT publication use the
    /// separate CHRONOS line-boundary path. The SMS1 software profile admits the documented
    /// PSG write window plus the selected VDP/RAM-control operations; other I/O remains fail-closed.
    pub fn run_sms_until<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        wait_sample_provider: F,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let mut capture_written = 0;
        self.run_until_internal::<F, false>(
            constraints,
            max_tstates,
            wait_sample_provider,
            true,
            None,
            &mut capture_written,
        )
    }

    /// Run the CPU under CHRONOS using the shared system audio policy.
    ///
    /// Disabled audio selects the existing CPU/bus path with PSG input-clock
    /// advancement omitted. All CPU T-states and non-audio machine effects
    /// remain governed by the same CHRONOS grants.
    pub fn run_sms_until_with_audio_policy<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        audio_policy: sun_audio_policy::AudioProcessingMode,
        wait_sample_provider: F,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        match audio_policy {
            sun_audio_policy::AudioProcessingMode::Enabled => {
                self.run_sms_until(constraints, max_tstates, wait_sample_provider)
            }
            sun_audio_policy::AudioProcessingMode::Disabled => {
                self.run_cpu_until(constraints, max_tstates, wait_sample_provider)
            }
        }
    }

    /// Run under the software-profile WAIT policy and shared audio-processing mode.
    pub fn run_sms_until_with_audio_policy_and_software_wait(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        audio_policy: sun_audio_policy::AudioProcessingMode,
    ) -> Result<SmsCpuRunReport, SmsMachineError> {
        let mut capture_written = 0;
        self.run_until_internal_with_wait_mode::<_, false, true>(
            constraints,
            max_tstates,
            |_| None,
            audio_policy.is_enabled(),
            None,
            &mut capture_written,
        )
    }

    /// Run the same serial CPU/CHRONOS/PSG path while capturing each committed
    /// digital PSG /16 tick into caller-owned storage.
    ///
    /// Capture occurs only when the machine commits the corresponding PSG input
    /// clock. A full output slice stops before the T-state that would emit the
    /// next sample; the caller can resume with the remaining slice. If a later
    /// machine error occurs after a committed PSG edge, the error reports how
    /// many samples were already written. This does not create a PCM rate,
    /// analog transfer, or host clock.
    pub fn run_sms_until_with_psg_capture<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        output: &mut [SmsPsgCaptureSample],
        wait_sample_provider: F,
    ) -> Result<SmsPsgCaptureRunReport, SmsPsgCaptureRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let mut samples_written = 0;
        let run = self
            .run_until_internal::<F, true>(
                constraints,
                max_tstates,
                wait_sample_provider,
                true,
                Some(output),
                &mut samples_written,
            )
            .map_err(|error| SmsPsgCaptureRunError {
                error,
                samples_written,
            })?;
        Ok(SmsPsgCaptureRunReport {
            run,
            samples_written,
        })
    }

    fn run_until_internal<F, const CAPTURE_PSG: bool>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        wait_sample_provider: F,
        advance_psg_clock: bool,
        psg_capture: Option<&mut [SmsPsgCaptureSample]>,
        capture_written: &mut usize,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_until_internal_with_wait_mode::<F, CAPTURE_PSG, false>(
            constraints,
            max_tstates,
            wait_sample_provider,
            advance_psg_clock,
            psg_capture,
            capture_written,
        )
    }

    fn run_until_internal_with_wait_mode<F, const CAPTURE_PSG: bool, const SOFTWARE_WAIT: bool>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        mut wait_sample_provider: F,
        advance_psg_clock: bool,
        mut psg_capture: Option<&mut [SmsPsgCaptureSample]>,
        capture_written: &mut usize,
    ) -> Result<SmsCpuRunReport, SmsMachineError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        let start_time = self.current_time();
        let mut tstates_completed = 0_u64;
        let mut instructions_completed = 0_u64;
        let finish = |machine: &Self, tstates_completed, instructions_completed, stop_reason| {
            SmsCpuRunReport {
                start_time,
                end_time: machine.current_time(),
                tstates_completed,
                instructions_completed,
                active_instruction_id: machine.active_instruction_id,
                stop_reason,
            }
        };

        if max_tstates == 0 {
            return Ok(finish(
                self,
                tstates_completed,
                instructions_completed,
                SmsCpuRunStopReason::TStateBudgetExhausted {
                    at: self.current_time(),
                },
            ));
        }

        if self.active_instruction_id.is_none() {
            if advance_psg_clock {
                match self.preflight_psg_clock_if_next_edge(constraints) {
                    Ok(_) => {}
                    Err(SmsMachineError::PsgClockUnresolved) => {
                        return Ok(finish(
                            self,
                            tstates_completed,
                            instructions_completed,
                            SmsCpuRunStopReason::BlockUnresolved {
                                reason: MachineStepBlockReason::PsgClockUnresolved,
                            },
                        ));
                    }
                    Err(error) => return Err(error),
                }
            }
            self.begin_instruction()?;
        }

        loop {
            let action = self.next_action_or_begin_after_nmi_entry()?;

            if matches!(action, Z80Action::InstructionBoundary { .. }) {
                self.acknowledge_instruction_boundary()?;
                instructions_completed += 1;
                if tstates_completed >= max_tstates {
                    return Ok(finish(
                        self,
                        tstates_completed,
                        instructions_completed,
                        SmsCpuRunStopReason::TStateBudgetExhausted {
                            at: self.current_time(),
                        },
                    ));
                }
                if advance_psg_clock {
                    match self.preflight_psg_clock_if_next_edge(constraints) {
                        Ok(_) => {}
                        Err(SmsMachineError::PsgClockUnresolved) => {
                            return Ok(finish(
                                self,
                                tstates_completed,
                                instructions_completed,
                                SmsCpuRunStopReason::BlockUnresolved {
                                    reason: MachineStepBlockReason::PsgClockUnresolved,
                                },
                            ));
                        }
                        Err(error) => return Err(error),
                    }
                }
                self.begin_instruction()?;
                continue;
            }

            if tstates_completed >= max_tstates {
                return Ok(finish(
                    self,
                    tstates_completed,
                    instructions_completed,
                    SmsCpuRunStopReason::TStateBudgetExhausted {
                        at: self.current_time(),
                    },
                ));
            }

            let wait_required = matches!(action, Z80Action::M1(pins) if pins.wait_sample)
                || matches!(action, Z80Action::MemoryRead(pins) if pins.wait_sample)
                || matches!(action, Z80Action::MemoryWrite(pins) if pins.wait_sample)
                || matches!(action, Z80Action::IoRead(pins) if pins.wait_sample)
                || matches!(action, Z80Action::IoWrite(pins) if pins.wait_sample)
                || matches!(action, Z80Action::InterruptAcknowledge(pins) if pins.wait_sample);
            if wait_required && self.pending_wait_sample.is_none() {
                self.pending_wait_sample = if SOFTWARE_WAIT {
                    self.software_modeled_wait_sample(action)
                } else {
                    wait_sample_provider(action)
                };
            }
            let wait_input = if wait_required {
                self.pending_wait_sample
            } else {
                None
            };

            // Uninterrupted M1 (4T), 3T MemoryRead, and enabled-RAM MemoryWrite
            // cycles under the SMS1 software-compatibility WAIT policy can be
            // committed as one exact CHRONOS interval when no horizon, deadline,
            // external boundary, or causal limit falls inside the cycle.
            if SOFTWARE_WAIT
                && !wait_required
                && wait_input.is_none()
                && self.is_sms1_software_compat
            {
                let remaining = max_tstates - tstates_completed;
                enum FastMCycle {
                    M1 {
                        transaction_id: u64,
                        address: u16,
                        opcode: u8,
                    },
                    MemoryRead {
                        transaction_id: u64,
                        address: u16,
                        value: u8,
                    },
                    MemoryWrite {
                        transaction_id: u64,
                        address: u16,
                        data: u8,
                        effect_id: u64,
                    },
                    IoWrite {
                        transaction_id: u64,
                        port_address: u16,
                        data: u8,
                        effect_id: u64,
                        target: SmsIoWriteTarget,
                        authorization: IoCommitAuthorization,
                    },
                }
                let candidate = match action {
                    Z80Action::M1(pins) if pins.phase == M1Phase::T1 && remaining >= 4 => {
                        match self.memory.read(pins.address) {
                            BusRead::Driven(opcode) => Some((
                                4_u8,
                                FastMCycle::M1 {
                                    transaction_id: pins.transaction_id,
                                    address: pins.address,
                                    opcode,
                                },
                            )),
                            _ => None,
                        }
                    }
                    Z80Action::MemoryRead(pins)
                        if pins.phase == sun_z80_core::MemoryReadPhase::T1
                            && remaining >= 3
                            && self.bridge.cpu().is_three_tstate_memory_read_t1() =>
                    {
                        match self.memory.read(pins.address) {
                            BusRead::Driven(value) => Some((
                                3_u8,
                                FastMCycle::MemoryRead {
                                    transaction_id: pins.transaction_id,
                                    address: pins.address,
                                    value,
                                },
                            )),
                            _ => None,
                        }
                    }
                    Z80Action::MemoryWrite(pins)
                        if pins.phase == MemoryWritePhase::T1
                            && remaining >= 3
                            && pins.address >= SYSTEM_RAM_START
                            && pins.address <= SYSTEM_RAM_MIRROR_END
                            && self.memory.memory_control().system_ram_enabled()
                            && self.pending_mapper_write_authorization.is_none() =>
                    {
                        pins.transaction_id.checked_add(1).map(|effect_id| {
                            (
                                3_u8,
                                FastMCycle::MemoryWrite {
                                    transaction_id: pins.transaction_id,
                                    address: pins.address,
                                    data: pins.data,
                                    effect_id,
                                },
                            )
                        })
                    }
                    Z80Action::IoWrite(pins)
                        if pins.phase == sun_z80_core::IoCyclePhase::T1
                            && remaining >= 4
                            && self.pending_io_write_authorization.is_none() =>
                    {
                        match self.decode_io_write(pins.port_address, pins.data) {
                            Some(
                                target @ (SmsIoWriteTarget::VdpData | SmsIoWriteTarget::VdpControl),
                            ) => self
                                .resolve_decoded_io_write_authorization(target, pins.port_address)
                                .and_then(|authorization| {
                                    pins.transaction_id.checked_add(1).map(|effect_id| {
                                        (
                                            4_u8,
                                            FastMCycle::IoWrite {
                                                transaction_id: pins.transaction_id,
                                                port_address: pins.port_address,
                                                data: pins.data,
                                                effect_id,
                                                target,
                                                authorization,
                                            },
                                        )
                                    })
                                }),
                            _ => None,
                        }
                    }
                    _ => None,
                };

                if let Some((cycle_tstates, fast_cycle)) = candidate {
                    enum FastPreflightAbort {
                        Fallback,
                        PsgUnresolved,
                        PsgClock(sun_sms_psg::PsgError),
                    }
                    let mut psg_after_cycle = self.psg;
                    let mut staged_sample: Option<SmsPsgCaptureSample> = None;
                    let phase_before = self.psg.input_divider_phase();
                    let available_capture = if CAPTURE_PSG {
                        psg_capture
                            .as_deref()
                            .map(|output| output.len().saturating_sub(*capture_written))
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    let profiling = self.profile_recorder.is_enabled();
                    let cycle_started = profiling.then(std::time::Instant::now);
                    let mut psg_profile_ns: Option<u64> = None;
                    let mut capture_sample_clock: Option<u128> = None;
                    let mut capture_output: Option<PsgDigitalOutput> = None;
                    let preflight = |cycles: u128| -> Result<(), FastPreflightAbort> {
                        if !advance_psg_clock {
                            return Ok(());
                        }
                        let started = profiling.then(std::time::Instant::now);
                        if CAPTURE_PSG {
                            let mut out_buf = [PsgDigitalOutput {
                                channel_logic_levels: [false; 4],
                                attenuation: [0; 4],
                            }; 1];
                            let res =
                                psg_after_cycle.advance_input_clocks_into(cycles, &mut out_buf);
                            if let Some(s) = started {
                                psg_profile_ns =
                                    Some(s.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64);
                            }
                            match res {
                                Ok(report) => {
                                    if report.internal_ticks > 0 {
                                        if available_capture == 0 || report.internal_ticks > 1 {
                                            return Err(FastPreflightAbort::Fallback);
                                        }
                                        capture_sample_clock = Some(u128::from(
                                            INPUT_CLOCK_DIVIDER.saturating_sub(phase_before),
                                        ));
                                        capture_output = Some(out_buf[0]);
                                    }
                                    Ok(())
                                }
                                Err(sun_sms_psg::PsgError::OutputBufferTooSmall { .. }) => {
                                    Err(FastPreflightAbort::Fallback)
                                }
                                Err(
                                    sun_sms_psg::PsgError::Tone2NoiseClockBlocked
                                    | sun_sms_psg::PsgError::Tone2PeriodTooSmall(_),
                                ) => Err(FastPreflightAbort::PsgUnresolved),
                                Err(error) => Err(FastPreflightAbort::PsgClock(error)),
                            }
                        } else {
                            let res = psg_after_cycle.advance_input_clocks(cycles);
                            if let Some(s) = started {
                                psg_profile_ns =
                                    Some(s.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64);
                            }
                            match res {
                                Ok(_) => Ok(()),
                                Err(
                                    sun_sms_psg::PsgError::Tone2NoiseClockBlocked
                                    | sun_sms_psg::PsgError::Tone2PeriodTooSmall(_),
                                ) => Err(FastPreflightAbort::PsgUnresolved),
                                Err(error) => Err(FastPreflightAbort::PsgClock(error)),
                            }
                        }
                    };

                    // Pre-compute capture timestamp before committing clock if a
                    // /16 PSG edge falls inside this M-cycle.
                    let pre_capture_time = if CAPTURE_PSG
                        && advance_psg_clock
                        && u16::from(phase_before) + u16::from(cycle_tstates)
                            >= u16::from(INPUT_CLOCK_DIVIDER)
                    {
                        let clock_idx =
                            u128::from(INPUT_CLOCK_DIVIDER.saturating_sub(phase_before));
                        Some(
                            self.bridge
                                .edge_time_after_tstates(clock_idx)
                                .map_err(SmsMachineError::Bridge)?,
                        )
                    } else {
                        None
                    };

                    let exec_res = match fast_cycle {
                        FastMCycle::M1 {
                            transaction_id,
                            address,
                            opcode,
                        } => self
                            .bridge
                            .try_execute_uninterrupted_m1(
                                transaction_id,
                                address,
                                WaitSource::SoftwareProfile,
                                opcode,
                                constraints,
                                preflight,
                            )
                            .map_err(SmsMachineError::Bridge)?,
                        FastMCycle::MemoryRead {
                            transaction_id,
                            address,
                            value,
                        } => self
                            .bridge
                            .try_execute_uninterrupted_memory_read(
                                transaction_id,
                                address,
                                WaitSource::SoftwareProfile,
                                value,
                                constraints,
                                preflight,
                            )
                            .map_err(SmsMachineError::Bridge)?,
                        FastMCycle::MemoryWrite {
                            transaction_id,
                            address,
                            data,
                            effect_id,
                        } => {
                            let memory = &mut self.memory;
                            self.bridge
                                .try_execute_uninterrupted_memory_write_infallible(
                                    transaction_id,
                                    address,
                                    data,
                                    effect_id,
                                    WaitSource::SoftwareProfile,
                                    constraints,
                                    preflight,
                                    || {
                                        let _ = memory.write(address, data);
                                    },
                                )
                                .map_err(SmsMachineError::Bridge)?
                        }
                        FastMCycle::IoWrite {
                            transaction_id,
                            port_address,
                            data,
                            effect_id,
                            target,
                            authorization,
                        } => {
                            let vdp = &mut self.vdp;
                            self.bridge
                                .try_execute_uninterrupted_io_write_infallible(
                                    transaction_id,
                                    port_address,
                                    data,
                                    effect_id,
                                    CommitPlan {
                                        marker_id: 0,
                                        boundary: BusBoundary::IoWriteOperationCompletion,
                                        evidence: BusEvidenceClass::Observation,
                                        authorization: Some(authorization),
                                    },
                                    WaitSource::SoftwareProfile,
                                    constraints,
                                    preflight,
                                    || match target {
                                        SmsIoWriteTarget::VdpData => {
                                            let _ = vdp.write_data_port(data);
                                        }
                                        SmsIoWriteTarget::VdpControl => {
                                            let _ = vdp.write_control_port(data);
                                        }
                                        _ => unreachable!(
                                            "only VdpData and VdpControl use the infallible IoWrite fast path"
                                        ),
                                    },
                                )
                                .map_err(SmsMachineError::Bridge)?
                        }
                    };

                    if let Some(elapsed_ns) = psg_profile_ns {
                        self.profile_recorder.record_work(
                            ProfileMetric::Psg,
                            elapsed_ns,
                            u64::from(cycle_tstates),
                        );
                    }

                    match exec_res {
                        Ok(true) => {
                            if let Some(started) = cycle_started {
                                self.profile_recorder.record_work(
                                    ProfileMetric::Chronos,
                                    started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64,
                                    u64::from(cycle_tstates),
                                );
                            }
                            if advance_psg_clock {
                                self.psg = psg_after_cycle;
                                self.performance_counters.psg_input_clocks_advanced = self
                                    .performance_counters
                                    .psg_input_clocks_advanced
                                    .saturating_add(u64::from(cycle_tstates));
                            }
                            if CAPTURE_PSG
                                && let (Some(sample_delta), Some(out), Some(at)) =
                                    (capture_sample_clock, capture_output, pre_capture_time)
                            {
                                let fm_output = if let Some(ym) = self.ym2413.as_mut() {
                                    if advance_psg_clock {
                                        let delta = sample_delta.min(u128::from(cycle_tstates));
                                        ym.advance_input_clocks(delta);
                                        let sampled = ym.current_output().mixed_sum;
                                        let rem = u128::from(cycle_tstates).saturating_sub(delta);
                                        if rem > 0 {
                                            ym.advance_input_clocks(rem);
                                        }
                                        Some(sampled)
                                    } else {
                                        Some(ym.current_output().mixed_sum)
                                    }
                                } else {
                                    None
                                };
                                staged_sample = Some(SmsPsgCaptureSample {
                                    at,
                                    output: out,
                                    fm_output,
                                    fm_audio_control: self.fm_audio_control,
                                });
                            } else if advance_psg_clock && let Some(ym) = self.ym2413.as_mut() {
                                ym.advance_input_clocks(u128::from(cycle_tstates));
                            }
                            if let Some(sample) = staged_sample {
                                let output = psg_capture.as_deref_mut().expect(
                                    "capture specialization requires caller-owned output storage",
                                );
                                output[*capture_written] = sample;
                                *capture_written += 1;
                            }
                            self.light_phaser.advance_tstates(u16::from(cycle_tstates));
                            self.performance_counters.z80_tstates_completed = self
                                .performance_counters
                                .z80_tstates_completed
                                .saturating_add(u64::from(cycle_tstates));
                            self.performance_counters.chronos_clock_cycles_advanced = self
                                .performance_counters
                                .chronos_clock_cycles_advanced
                                .saturating_add(u64::from(cycle_tstates));
                            self.performance_counters.wait_samples_recorded = self
                                .performance_counters
                                .wait_samples_recorded
                                .saturating_add(
                                    if matches!(fast_cycle, FastMCycle::IoWrite { .. }) {
                                        2
                                    } else {
                                        1
                                    },
                                );
                            self.performance_counters.bus_transactions_completed = self
                                .performance_counters
                                .bus_transactions_completed
                                .saturating_add(1);
                            match fast_cycle {
                                FastMCycle::M1 { opcode, .. } => {
                                    // Fast M-cycle commits bypass the per-T-state
                                    // sample path; keep the open-bus tracker in
                                    // sync with the byte just sampled.
                                    self.last_memory_sampled_byte = opcode;
                                    self.performance_counters.memory_read_transactions = self
                                        .performance_counters
                                        .memory_read_transactions
                                        .saturating_add(1);
                                    if self.profile_mode() == ProfileMode::Deep {
                                        self.observe_deep_opcode_sample(opcode);
                                    }
                                }
                                FastMCycle::MemoryRead { value, .. } => {
                                    self.last_memory_sampled_byte = value;
                                    self.performance_counters.memory_read_transactions = self
                                        .performance_counters
                                        .memory_read_transactions
                                        .saturating_add(1);
                                }
                                FastMCycle::MemoryWrite { .. } => {
                                    self.performance_counters.memory_write_transactions = self
                                        .performance_counters
                                        .memory_write_transactions
                                        .saturating_add(1);
                                }
                                FastMCycle::IoWrite { .. } => {
                                    self.performance_counters.io_write_transactions = self
                                        .performance_counters
                                        .io_write_transactions
                                        .saturating_add(1);
                                }
                            }
                            tstates_completed += u64::from(cycle_tstates);
                            continue;
                        }
                        Ok(false) | Err(FastPreflightAbort::Fallback) => {}
                        Err(FastPreflightAbort::PsgUnresolved) => {
                            return Ok(finish(
                                self,
                                tstates_completed,
                                instructions_completed,
                                SmsCpuRunStopReason::BlockUnresolved {
                                    reason: MachineStepBlockReason::PsgClockUnresolved,
                                },
                            ));
                        }
                        Err(FastPreflightAbort::PsgClock(error)) => {
                            return Err(SmsMachineError::PsgClock(error));
                        }
                    }
                }
            }

            // Internal CPU-local spans can be consumed as one exact CHRONOS
            // interval. The bridge rejects any span containing a bus transaction,
            // pending adapter state, deadline, external boundary or causal limit.
            // The PSG candidate/capture is staged first so a blocked PSG model or
            // full capture buffer cannot leave CPU time partially advanced.
            if !wait_required
                && wait_input.is_none()
                && matches!(action, Z80Action::InternalTState { .. })
            {
                let remaining = max_tstates - tstates_completed;
                let max_batch = remaining.min(16) as u8;
                if let Some(batch) = self
                    .bridge
                    .preview_internal_tstate_batch(max_batch, constraints)
                    .map_err(SmsMachineError::Bridge)?
                {
                    let batch_tstates = batch.tstates();
                    let phase_before = self.psg.input_divider_phase();
                    let mut psg_after_batch = self.psg;
                    let mut staged_outputs = [PsgDigitalOutput {
                        channel_logic_levels: [false; 4],
                        attenuation: [0; 4],
                    }; 2];
                    let mut staged_capture = [SmsPsgCaptureSample {
                        at: MachineTime::ZERO,
                        output: staged_outputs[0],
                        fm_output: None,
                        fm_audio_control: 0,
                    }; 2];
                    let mut ym_after_batch = self.ym2413;
                    let mut sample_count = 0_usize;
                    let mut capture_capacity_ok = true;

                    if advance_psg_clock {
                        if CAPTURE_PSG {
                            let advance = self.profile_recorder.measure_work(
                                ProfileMetric::Psg,
                                u64::from(batch_tstates),
                                || {
                                    psg_after_batch.advance_input_clocks_into(
                                        u128::from(batch_tstates),
                                        &mut staged_outputs,
                                    )
                                },
                            );
                            match advance {
                                Ok(report) => {
                                    sample_count = usize::try_from(report.internal_ticks)
                                        .map_err(|_| SmsMachineError::PsgClockUnresolved)?;
                                    let available_samples = psg_capture
                                        .as_deref()
                                        .map(|output| output.len().saturating_sub(*capture_written))
                                        .unwrap_or(0);
                                    if sample_count > available_samples {
                                        capture_capacity_ok = false;
                                    } else {
                                        let first_sample_clock = u128::from(
                                            INPUT_CLOCK_DIVIDER.saturating_sub(phase_before),
                                        );
                                        let mut ym_advanced_in_batch = 0u128;
                                        for (index, (sample, output)) in staged_capture
                                            .iter_mut()
                                            .zip(staged_outputs.iter().copied())
                                            .take(sample_count)
                                            .enumerate()
                                        {
                                            let clock_index = first_sample_clock
                                                .checked_add(
                                                    (index as u128)
                                                        .checked_mul(u128::from(
                                                            INPUT_CLOCK_DIVIDER,
                                                        ))
                                                        .ok_or(
                                                            SmsMachineError::PsgClockUnresolved,
                                                        )?,
                                                )
                                                .ok_or(SmsMachineError::PsgClockUnresolved)?;
                                            let fm_output =
                                                if let Some(ym) = ym_after_batch.as_mut() {
                                                    let delta = clock_index
                                                        .saturating_sub(ym_advanced_in_batch);
                                                    if delta > 0 {
                                                        ym.advance_input_clocks(delta);
                                                        ym_advanced_in_batch += delta;
                                                    }
                                                    Some(ym.current_output().mixed_sum)
                                                } else {
                                                    None
                                                };
                                            *sample = SmsPsgCaptureSample {
                                                at: self
                                                    .bridge
                                                    .edge_time_after_tstates(clock_index)
                                                    .map_err(SmsMachineError::Bridge)?,
                                                output,
                                                fm_output,
                                                fm_audio_control: self.fm_audio_control,
                                            };
                                        }
                                        if let Some(ym) = ym_after_batch.as_mut() {
                                            let rem = u128::from(batch_tstates)
                                                .saturating_sub(ym_advanced_in_batch);
                                            if rem > 0 {
                                                ym.advance_input_clocks(rem);
                                            }
                                        }
                                    }
                                }
                                Err(sun_sms_psg::PsgError::OutputBufferTooSmall { .. }) => {
                                    // Fall back to single-T-state stepping. Its existing
                                    // preflight stops exactly before the uncaptured /16 tick.
                                    capture_capacity_ok = false;
                                }
                                Err(
                                    sun_sms_psg::PsgError::Tone2NoiseClockBlocked
                                    | sun_sms_psg::PsgError::Tone2PeriodTooSmall(_),
                                ) => {
                                    return Ok(finish(
                                        self,
                                        tstates_completed,
                                        instructions_completed,
                                        SmsCpuRunStopReason::BlockUnresolved {
                                            reason: MachineStepBlockReason::PsgClockUnresolved,
                                        },
                                    ));
                                }
                                Err(error) => return Err(SmsMachineError::PsgClock(error)),
                            }
                        } else {
                            let advance = self.profile_recorder.measure_work(
                                ProfileMetric::Psg,
                                u64::from(batch_tstates),
                                || psg_after_batch.advance_input_clocks(u128::from(batch_tstates)),
                            );
                            match advance {
                                Ok(_) => {}
                                Err(
                                    sun_sms_psg::PsgError::Tone2NoiseClockBlocked
                                    | sun_sms_psg::PsgError::Tone2PeriodTooSmall(_),
                                ) => {
                                    return Ok(finish(
                                        self,
                                        tstates_completed,
                                        instructions_completed,
                                        SmsCpuRunStopReason::BlockUnresolved {
                                            reason: MachineStepBlockReason::PsgClockUnresolved,
                                        },
                                    ));
                                }
                                Err(error) => return Err(SmsMachineError::PsgClock(error)),
                            }
                        }
                    }

                    if capture_capacity_ok {
                        self.bridge
                            .commit_internal_tstate_batch(batch)
                            .map_err(SmsMachineError::Bridge)?;
                        if advance_psg_clock {
                            self.psg = psg_after_batch;
                            if CAPTURE_PSG {
                                self.ym2413 = ym_after_batch;
                            } else if let Some(ym) = self.ym2413.as_mut() {
                                ym.advance_input_clocks(u128::from(batch_tstates));
                            }
                            self.performance_counters.psg_input_clocks_advanced = self
                                .performance_counters
                                .psg_input_clocks_advanced
                                .saturating_add(u64::from(batch_tstates));
                        }
                        self.light_phaser.advance_tstates(u16::from(batch_tstates));
                        self.performance_counters.z80_tstates_completed = self
                            .performance_counters
                            .z80_tstates_completed
                            .saturating_add(u64::from(batch_tstates));
                        self.performance_counters.chronos_clock_cycles_advanced = self
                            .performance_counters
                            .chronos_clock_cycles_advanced
                            .saturating_add(u64::from(batch_tstates));
                        if CAPTURE_PSG && sample_count != 0 {
                            let output = psg_capture.as_deref_mut().expect(
                                "capture specialization requires caller-owned output storage",
                            );
                            let end = (*capture_written)
                                .checked_add(sample_count)
                                .ok_or(SmsMachineError::PsgClockUnresolved)?;
                            output[*capture_written..end]
                                .copy_from_slice(&staged_capture[..sample_count]);
                            *capture_written = end;
                        }
                        tstates_completed += u64::from(batch_tstates);
                        continue;
                    }
                }
            }

            let psg_phase_before = if CAPTURE_PSG {
                let output = psg_capture
                    .as_deref()
                    .expect("capture specialization requires caller-owned output storage");
                let phase = self.psg.input_divider_phase();
                if *capture_written >= output.len() && phase == INPUT_CLOCK_DIVIDER - 1 {
                    let next_clock_cycles = self
                        .bridge
                        .preview_next_tstate_clock_cycles(constraints)
                        .map_err(SmsMachineError::Bridge)?;
                    if next_clock_cycles == 1 {
                        return Ok(finish(
                            self,
                            tstates_completed,
                            instructions_completed,
                            SmsCpuRunStopReason::PsgCaptureBufferFull {
                                at: self.current_time(),
                            },
                        ));
                    }
                }
                Some(phase)
            } else {
                None
            };

            let step_result = self.step_tstate_internal(
                Some(action),
                constraints,
                wait_input,
                true,
                true,
                advance_psg_clock,
            );
            if CAPTURE_PSG
                && let Some(phase_before) = psg_phase_before
                && phase_before == INPUT_CLOCK_DIVIDER - 1
                && self.psg.input_divider_phase() == 0
                && let Some(output) = psg_capture.as_deref_mut()
            {
                output[*capture_written] = SmsPsgCaptureSample {
                    at: self.current_time(),
                    output: self.psg.digital_output(),
                    fm_output: self.ym2413.map(|ym| ym.current_output().mixed_sum),
                    fm_audio_control: self.fm_audio_control,
                };
                *capture_written += 1;
            }

            match step_result? {
                MachineStepOutcome::TStateCompleted { .. } => {
                    // Consume the sample only after the corresponding T-state
                    // has actually completed under CHRONOS.
                    if wait_required {
                        self.pending_wait_sample = None;
                    }
                    tstates_completed += 1;
                }
                MachineStepOutcome::InstructionBoundary { .. } => {
                    self.acknowledge_instruction_boundary()?;
                    instructions_completed += 1;
                    if tstates_completed >= max_tstates {
                        return Ok(finish(
                            self,
                            tstates_completed,
                            instructions_completed,
                            SmsCpuRunStopReason::TStateBudgetExhausted {
                                at: self.current_time(),
                            },
                        ));
                    }
                    if advance_psg_clock {
                        match self.prepare_psg_clock_candidate() {
                            Ok(_) => {}
                            Err(SmsMachineError::PsgClockUnresolved) => {
                                return Ok(finish(
                                    self,
                                    tstates_completed,
                                    instructions_completed,
                                    SmsCpuRunStopReason::BlockUnresolved {
                                        reason: MachineStepBlockReason::PsgClockUnresolved,
                                    },
                                ));
                            }
                            Err(error) => return Err(error),
                        }
                    }
                    self.begin_instruction()?;
                }
                MachineStepOutcome::StoppedAtHorizon { at } => {
                    return Ok(finish(
                        self,
                        tstates_completed,
                        instructions_completed,
                        SmsCpuRunStopReason::SafeHorizonReached { at },
                    ));
                }
                MachineStepOutcome::StoppedAtBoundary { at, plan } => {
                    return Ok(finish(
                        self,
                        tstates_completed,
                        instructions_completed,
                        SmsCpuRunStopReason::TemporalBoundary { at, plan },
                    ));
                }
                MachineStepOutcome::StoppedAtEndpoint { at, plan } => {
                    return Ok(finish(
                        self,
                        tstates_completed,
                        instructions_completed,
                        SmsCpuRunStopReason::TemporalEndpoint { at, plan },
                    ));
                }
                MachineStepOutcome::BlockUnresolved { reason } => {
                    // A fail-closed result is terminal for this attempt; do not
                    // silently retry an invalid or unusable WAIT observation.
                    if wait_required {
                        self.pending_wait_sample = None;
                    }
                    return Ok(finish(
                        self,
                        tstates_completed,
                        instructions_completed,
                        SmsCpuRunStopReason::BlockUnresolved { reason },
                    ));
                }
            }
        }
    }

    /// Execute a supported CPU T-state without advancing peripheral clocks.
    /// This diagnostic primitive preserves the original CPU-only stepping contract.
    pub fn step_tstate(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        self.step_tstate_internal(None, constraints, wait_input, true, true, false)
    }

    /// Execute one T-state of the currently integrated SMS CPU/PSG path.
    ///
    /// The PSG receives one input clock when CHRONOS advances the Z80 clock
    /// domain to the corresponding edge, including an endpoint edge where the
    /// CPU grant remains pending. An unresolved Tone-2 noise mode blocks before
    /// temporal advancement, leaving CPU, PSG and virtual time unchanged.
    pub fn step_sms_tstate(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        self.step_tstate_internal(None, constraints, wait_input, true, true, true)
    }

    /// Read-only diagnostic variant; it neither commits RAM writes nor advances PSG.
    pub fn step_read_only_tstate(
        &mut self,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        self.step_tstate_internal(None, constraints, wait_input, false, false, false)
    }

    /// Execute the remainder of one already-started instruction through CHRONOS.
    ///
    /// Call `begin_instruction` first. This method owns the T-state loop and
    /// acknowledges the completed instruction boundary. WAIT observations are
    /// consumed only when the current M1, memory, or authorized I/O-write phase
    /// explicitly requests one.
    ///
    /// A `Stopped` result preserves the CPU continuation. Call this method
    /// again with updated temporal constraints or additional WAIT observations
    /// to resume the same instruction. `BlockUnresolved` is returned as a
    /// stop result; it is never converted into a grant or a fabricated value.
    ///
    /// This is a CPU/bus/memory execution helper, not a complete SMS runtime:
    /// VDP/PSG clocks, interrupt delivery and frame generation remain outside
    /// this method. The N02 I/O bridge is present but production admission remains
    /// fail-closed until an accepted registry record exists.
    pub fn step_instruction(
        &mut self,
        constraints: AdvanceConstraints,
        wait_samples: &mut impl Iterator<Item = WaitSampleInput>,
    ) -> Result<MachineInstructionOutcome, SmsMachineError> {
        loop {
            let action = self.next_action_or_begin_after_nmi_entry()?;

            if let Z80Action::InstructionBoundary { opcode } = action {
                let acknowledged = self.acknowledge_instruction_boundary()?;
                debug_assert_eq!(acknowledged, opcode);
                return Ok(MachineInstructionOutcome::Completed {
                    opcode: acknowledged,
                });
            }

            let wait_required = matches!(
                action,
                Z80Action::M1(pins) if pins.wait_sample
            ) || matches!(
                action,
                Z80Action::MemoryRead(pins) if pins.wait_sample
            ) || matches!(
                action,
                Z80Action::MemoryWrite(pins) if pins.wait_sample
            ) || matches!(
                action,
                Z80Action::IoWrite(pins) if pins.wait_sample
            ) || matches!(action, Z80Action::InterruptAcknowledge(pins) if pins.wait_sample);
            if wait_required && self.pending_wait_sample.is_none() {
                self.pending_wait_sample = wait_samples.next();
            }
            let wait_input = if wait_required {
                self.pending_wait_sample
            } else {
                None
            };

            match self.step_tstate(constraints, wait_input)? {
                MachineStepOutcome::TStateCompleted { .. } => {
                    // The observation is consumed only after the grant and
                    // completion of the T-state that sampled it.
                    if wait_required {
                        self.pending_wait_sample = None;
                    }
                }
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    let acknowledged = self.acknowledge_instruction_boundary()?;
                    debug_assert_eq!(acknowledged, opcode);
                    return Ok(MachineInstructionOutcome::Completed {
                        opcode: acknowledged,
                    });
                }
                stopped @ (MachineStepOutcome::StoppedAtHorizon { .. }
                | MachineStepOutcome::StoppedAtBoundary { .. }
                | MachineStepOutcome::StoppedAtEndpoint { .. }) => {
                    // CHRONOS did not grant the T-state: retain the exact sample
                    // for the next call, even if the caller's iterator is finite.
                    return Ok(MachineInstructionOutcome::Stopped(stopped));
                }
                stopped => {
                    // Fail-closed outcomes retain their existing semantics:
                    // an invalid/unusable observation is not silently retried.
                    if wait_required {
                        self.pending_wait_sample = None;
                    }
                    return Ok(MachineInstructionOutcome::Stopped(stopped));
                }
            }
        }
    }

    fn step_tstate_internal(
        &mut self,
        pre_fetched_action: Option<Z80Action>,
        constraints: AdvanceConstraints,
        wait_input: Option<WaitSampleInput>,
        allow_system_ram_write: bool,
        _allow_io_write: bool,
        advance_psg_clock: bool,
    ) -> Result<MachineStepOutcome, SmsMachineError> {
        let action = match pre_fetched_action {
            Some(action) => action,
            None => self
                .bridge
                .cpu()
                .next_action()
                .map_err(|error| SmsMachineError::Bridge(BridgeError::Z80(error)))?,
        };

        if let Z80Action::InstructionBoundary { opcode } = action {
            if wait_input.is_some() {
                return Err(SmsMachineError::UnexpectedWaitInput);
            }
            return Ok(MachineStepOutcome::InstructionBoundary { opcode });
        }

        let StepActionPlan {
            transaction_id,
            wait_required,
            sample_value,
            transaction_complete,
            memory_write,
            io_write,
        } = match action {
            Z80Action::InterruptAcknowledgeComplete { .. } => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::InterruptServicePending,
                });
            }
            Z80Action::InterruptAcknowledge(pins) => {
                let mode = match pins.interrupt_mode {
                    Z80InterruptMode::Mode0 => 0,
                    Z80InterruptMode::Mode1 => 1,
                    Z80InterruptMode::Mode2 => 2,
                };
                if self
                    .resolve_interrupt_acknowledge_authorization(mode)
                    .is_err()
                    || pins.vector_sample
                {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::InterruptAcknowledgeAuthorizationMissing,
                    });
                }
                StepActionPlan {
                    transaction_id: Some(pins.transaction_id),
                    wait_required: pins.wait_sample,
                    sample_value: None,
                    transaction_complete: pins.phase == InterruptAcknowledgePhase::T4,
                    memory_write: None,
                    io_write: None,
                }
            }
            Z80Action::M1(pins) => {
                let sample_value = if pins.phase == M1Phase::T4 {
                    None
                } else {
                    let read =
                        self.profile_recorder
                            .measure_work(ProfileMetric::BusMemory, 1, || {
                                self.memory.read(pins.address)
                            });
                    match read {
                        BusRead::Driven(value) => pins.opcode_sample.then_some(value),
                        BusRead::OpenBus => pins.opcode_sample.then_some(0xFF),
                        BusRead::Unmapped => {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::UnmappedMemory {
                                    address: pins.address,
                                },
                            });
                        }
                    }
                };
                StepActionPlan {
                    transaction_id: Some(pins.transaction_id),
                    wait_required: pins.wait_sample,
                    sample_value: sample_value.map(|value| (true, value)),
                    transaction_complete: pins.phase == M1Phase::T4,
                    memory_write: None,
                    io_write: None,
                }
            }
            Z80Action::MemoryRead(pins) => {
                let read = self
                    .profile_recorder
                    .measure_work(ProfileMetric::BusMemory, 1, || {
                        self.memory.read(pins.address)
                    });
                let sample_value = match read {
                    BusRead::Driven(value) => pins.data_sample.then_some(value),
                    BusRead::OpenBus => pins.data_sample.then_some(0xFF),
                    BusRead::Unmapped => {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::UnmappedMemory {
                                address: pins.address,
                            },
                        });
                    }
                };
                StepActionPlan {
                    transaction_id: Some(pins.transaction_id),
                    wait_required: pins.wait_sample,
                    sample_value: sample_value.map(|value| (false, value)),
                    transaction_complete: pins.transaction_complete,
                    memory_write: None,
                    io_write: None,
                }
            }
            Z80Action::MemoryWrite(pins) => {
                if !allow_system_ram_write {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::MemoryWriteEffectUnresolved,
                    });
                }
                let Some(effect_id) = pins.transaction_id.checked_add(1) else {
                    return Err(SmsMachineError::MemoryEffectIdExhausted);
                };
                let system_ram_target = pins.address >= SYSTEM_RAM_START
                    && pins.address <= SYSTEM_RAM_MIRROR_END
                    && self.memory.memory_control().system_ram_enabled();
                if system_ram_target {
                    if self.pending_mapper_write_authorization.is_some() {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
                        });
                    }
                } else if self.is_admitted_software_bios_memory_write(pins.address, pins.data)
                    || self.is_admitted_software_rom_no_effect_write(pins.address)
                {
                    // Software-compatibility BIOS internal mapper ($FFFC-$FFFF) or
                    // read-only ROM window ($0000-$BFFF) write: completes with one bus commit receipt.
                } else if self.is_sms1_software_compatibility_context()
                    && ((0xFFFC..=0xFFFF).contains(&pins.address)
                        || (0x8000..=0xBFFF).contains(&pins.address)
                        || ((SYSTEM_RAM_START..=SYSTEM_RAM_MIRROR_END).contains(&pins.address)
                            && !self.memory.memory_control().system_ram_enabled()))
                {
                    let pending = match self.pending_mapper_write_authorization {
                        Some(pending) if pending.matches(pins) => pending,
                        Some(_) => {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
                            });
                        }
                        None if pins.phase == MemoryWritePhase::T1 => {
                            let Ok(authorization) =
                                self.memory.authorize_software_compatibility_mapper_write(
                                    pins.address,
                                    pins.data,
                                )
                            else {
                                return Ok(MachineStepOutcome::BlockUnresolved {
                                    reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
                                });
                            };
                            let pending = PendingMapperWriteAuthorization {
                                transaction_id: pins.transaction_id,
                                address: pins.address,
                                value: pins.data,
                                effect_id,
                                authorization,
                            };
                            self.pending_mapper_write_authorization = Some(pending);
                            pending
                        }
                        None => {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
                            });
                        }
                    };
                    if pending.effect_id != effect_id {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
                        });
                    }
                } else {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
                    });
                }
                if pins.phase == MemoryWritePhase::T3 && !pins.commit_boundary {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
                    });
                }
                StepActionPlan {
                    transaction_id: Some(pins.transaction_id),
                    wait_required: pins.wait_sample,
                    sample_value: None,
                    transaction_complete: pins.phase == MemoryWritePhase::T3
                        && pins.commit_boundary,
                    memory_write: Some((pins.address, pins.data, effect_id)),
                    io_write: None,
                }
            }
            Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. } => {
                StepActionPlan {
                    transaction_id: None,
                    wait_required: false,
                    sample_value: None,
                    transaction_complete: false,
                    memory_write: None,
                    io_write: None,
                }
            }
            Z80Action::IoRead(pins) => {
                if !_allow_io_write {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                    });
                }
                let Some(decoded) = self.decode_io_read(pins.port_address) else {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoReadDecodeUnresolved,
                    });
                };
                match self.pending_io_read_authorization {
                    Some(pending) if pending.matches(pins) => {}
                    Some(_) => {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                        });
                    }
                    None if pins.phase == sun_z80_core::IoCyclePhase::T1 => {
                        let (
                            operation_name,
                            port_value,
                            port_mask,
                            effect_disposition,
                            drive_disposition,
                        ) = match decoded {
                            SmsIoReadTarget::VdpData => (
                                "sms1.vdp.data-read",
                                0x0080,
                                0x00C1,
                                IoReadEffectDisposition::StatefulSample {
                                    effect: IoReadEffectId::new("sms1.vdp.data-read")
                                        .ok_or(SmsMachineError::IoAuthorizationContextMismatch)?,
                                },
                                IoReadDriveDisposition::FullByteDriven,
                            ),
                            SmsIoReadTarget::VdpVCounter => {
                                if self.current_v_counter_value().is_err() {
                                    return Ok(MachineStepOutcome::BlockUnresolved {
                                        reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                                    });
                                }
                                (
                                    "sms1.vdp.v-counter-read",
                                    0x0040,
                                    0x00C1,
                                    IoReadEffectDisposition::NoStateMutation,
                                    IoReadDriveDisposition::FullByteDriven,
                                )
                            }
                            SmsIoReadTarget::VdpStatus => (
                                "sms1.vdp.status-read",
                                0x0081,
                                0x00C1,
                                IoReadEffectDisposition::StatefulSample {
                                    effect: IoReadEffectId::new("sms1.vdp.status-read")
                                        .ok_or(SmsMachineError::IoAuthorizationContextMismatch)?,
                                },
                                IoReadDriveDisposition::SoftwareCompatibilityByte,
                            ),
                            SmsIoReadTarget::VdpHCounter => (
                                "sms1.vdp.h-counter-read",
                                0x0041,
                                0x00C1,
                                IoReadEffectDisposition::NoStateMutation,
                                IoReadDriveDisposition::FullByteDriven,
                            ),
                            SmsIoReadTarget::ControllerPortA => (
                                "sms1.controller.port-a-read",
                                0x00C0,
                                0x00C1,
                                IoReadEffectDisposition::NoStateMutation,
                                IoReadDriveDisposition::FullByteDriven,
                            ),
                            SmsIoReadTarget::ControllerPortB => (
                                "sms1.controller.port-b-read",
                                0x00C1,
                                0x00C1,
                                IoReadEffectDisposition::NoStateMutation,
                                IoReadDriveDisposition::FullByteDriven,
                            ),
                            SmsIoReadTarget::FmAudioControl => (
                                "sms1.fm.audio-control-read",
                                0x00F2,
                                0x00FF,
                                IoReadEffectDisposition::NoStateMutation,
                                IoReadDriveDisposition::FullByteDriven,
                            ),
                            SmsIoReadTarget::LowPortWindow => (
                                self.low_port_read_operation(),
                                0x0000,
                                0x00C0,
                                IoReadEffectDisposition::NoStateMutation,
                                IoReadDriveDisposition::FullByteDriven,
                            ),
                        };
                        let operation = IoOperationId::new(operation_name)
                            .ok_or(SmsMachineError::IoAuthorizationContextMismatch)?;
                        let port = PortMatch::new(port_value, port_mask)
                            .ok_or(SmsMachineError::IoAuthorizationContextMismatch)?;
                        let Ok(authorization) = self.resolve_io_read_authorization_with_effect(
                            operation,
                            port,
                            effect_disposition,
                            drive_disposition,
                        ) else {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                            });
                        };
                        if !self.io_read_authorization_matches_context(
                            authorization,
                            operation,
                            port,
                            effect_disposition,
                            drive_disposition,
                        ) || !authorization.authorizes_port_read(pins.port_address)
                        {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                            });
                        }
                        let pending = PendingIoReadAuthorization {
                            transaction_id: pins.transaction_id,
                            port_address: pins.port_address,
                            authorization,
                        };
                        self.pending_io_read_authorization = Some(pending);
                    }
                    None => {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                        });
                    }
                };
                StepActionPlan {
                    transaction_id: Some(pins.transaction_id),
                    wait_required: pins.wait_sample,
                    sample_value: None,
                    transaction_complete: pins.phase == sun_z80_core::IoCyclePhase::T3
                        && pins.data_sample,
                    memory_write: None,
                    io_write: None,
                }
            }
            Z80Action::IoWrite(pins) => {
                let Some(decoded) = self.decode_io_write(pins.port_address, pins.data) else {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoWriteDecodeUnresolved,
                    });
                };
                if !_allow_io_write {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                    });
                }
                let pending = match self.pending_io_write_authorization {
                    Some(pending) => pending,
                    None if pins.phase == sun_z80_core::IoCyclePhase::T1 => {
                        #[cfg(test)]
                        let authorization = if decoded.is_software_compatibility() {
                            self.resolve_decoded_io_write_authorization(decoded, pins.port_address)
                        } else {
                            self.io_commit_authorization
                        };
                        #[cfg(not(test))]
                        let authorization =
                            self.resolve_decoded_io_write_authorization(decoded, pins.port_address);
                        let Some(authorization) = authorization else {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                            });
                        };
                        if !self.io_write_is_authorized(pins, authorization) {
                            return Ok(MachineStepOutcome::BlockUnresolved {
                                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                            });
                        }
                        let Some(effect_id) = pins.transaction_id.checked_add(1) else {
                            return Err(SmsMachineError::IoEffectIdExhausted);
                        };
                        let pending = PendingIoWriteAuthorization {
                            transaction_id: pins.transaction_id,
                            port_address: pins.port_address,
                            data: pins.data,
                            effect_id,
                            authorization,
                        };
                        self.pending_io_write_authorization = Some(pending);
                        pending
                    }
                    None => {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                        });
                    }
                };
                if !pending.matches(pins, decoded)
                    || !self.io_write_is_authorized(pins, pending.authorization)
                {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                    });
                }
                StepActionPlan {
                    transaction_id: Some(pins.transaction_id),
                    wait_required: pins.wait_sample,
                    sample_value: None,
                    transaction_complete: pins.device_commit_pending,
                    memory_write: None,
                    io_write: Some((decoded, pins.data, pending.effect_id)),
                }
            }
            Z80Action::InstructionBoundary { .. } => unreachable!("handled above"),
        };

        let io_write_commit_plan = match action {
            Z80Action::IoWrite(pins) if pins.phase == sun_z80_core::IoCyclePhase::T1 => {
                let pending = self
                    .pending_io_write_authorization
                    .ok_or(SmsMachineError::IoAuthorizationContextMismatch)?;
                Some(CommitPlan {
                    marker_id: 0,
                    boundary: BusBoundary::IoWriteOperationCompletion,
                    evidence: BusEvidenceClass::Observation,
                    authorization: Some(pending.authorization),
                })
            }
            _ => None,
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
            let Some(transaction_id) = transaction_id else {
                return Err(SmsMachineError::MissingWaitTransactionId);
            };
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

        let z80_cycles_before = self.bridge.clock().total_cycles();
        let mut expected_clock_cycles = 0_u128;
        let mut psg_after_tstate = self.psg;
        let mut psg_write_committed = false;
        let mut io_write_committed = false;

        let io_read_authorization = match action {
            Z80Action::IoRead(_) => self
                .pending_io_read_authorization
                .map(|pending| pending.authorization),
            _ => None,
        };
        let interrupt_ack_authorization = match action {
            Z80Action::InterruptAcknowledge(pins) => {
                let mode = match pins.interrupt_mode {
                    Z80InterruptMode::Mode0 => 0,
                    Z80InterruptMode::Mode1 => 1,
                    Z80InterruptMode::Mode2 => 2,
                };
                self.resolve_interrupt_acknowledge_authorization(mode).ok()
            }
            _ => None,
        };
        let grant_decision_result = {
            let (profile, bridge, psg) = (&mut self.profile_recorder, &mut self.bridge, &self.psg);
            let mut psg_profile_ns: Option<u64> = None;
            let profiling = profile.is_enabled();
            let preflight_res = profile.measure_work(ProfileMetric::Chronos, 1, || {
                bridge.grant_next_tstate_with_device_authorizations_and_preflight(
                    constraints,
                    io_write_commit_plan,
                    io_read_authorization,
                    interrupt_ack_authorization,
                    |cycles| {
                        expected_clock_cycles = cycles;
                        if cycles > 1 {
                            return Err(SmsMachineError::PsgClockAdvanceMismatch(cycles));
                        }
                        if advance_psg_clock && cycles == 1 {
                            let mut candidate = *psg;
                            let started = profiling.then(std::time::Instant::now);
                            let advance = candidate.advance_input_clocks(1);
                            if let Some(started) = started {
                                psg_profile_ns =
                                    Some(started.elapsed().as_nanos().min(u128::from(u64::MAX))
                                        as u64);
                            }
                            match advance {
                                Ok(_) => psg_after_tstate = candidate,
                                Err(
                                    sun_sms_psg::PsgError::Tone2NoiseClockBlocked
                                    | sun_sms_psg::PsgError::Tone2PeriodTooSmall(_),
                                ) => return Err(SmsMachineError::PsgClockUnresolved),
                                Err(error) => return Err(SmsMachineError::PsgClock(error)),
                            }
                        }
                        Ok(())
                    },
                )
            });
            if let Some(elapsed_ns) = psg_profile_ns {
                profile.record_work(ProfileMetric::Psg, elapsed_ns, 1);
            }
            match preflight_res {
                Ok(Ok(decision)) => Ok(decision),
                Ok(Err(SmsMachineError::PsgClockUnresolved)) => {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::PsgClockUnresolved,
                    });
                }
                Ok(Err(error)) => return Err(error),
                Err(error) => Err(error),
            }
        };

        let grant_decision = match grant_decision_result {
            Ok(decision) => decision,
            Err(error) => {
                // Some bridge failures are terminal after CHRONOS has already
                // committed the edge (for example, adapter admission failure).
                // Keep the PSG aligned if that happened; do not clock it when
                // the bridge failed before time advanced.
                let elapsed = self
                    .bridge
                    .clock()
                    .total_cycles()
                    .checked_sub(z80_cycles_before)
                    .ok_or(SmsMachineError::PsgClockDomainReversed)?;
                if elapsed == expected_clock_cycles {
                    self.commit_psg_for_elapsed_z80_cycles(
                        z80_cycles_before,
                        psg_after_tstate,
                        expected_clock_cycles,
                        advance_psg_clock,
                    )?;
                } else if elapsed != 0 {
                    return Err(SmsMachineError::PsgClockAdvanceMismatch(elapsed));
                }
                return Err(SmsMachineError::Bridge(error));
            }
        };

        let grant = match grant_decision {
            GrantDecision::Granted(grant) => grant,
            GrantDecision::StoppedAtHorizon { at } => {
                self.commit_psg_for_elapsed_z80_cycles(
                    z80_cycles_before,
                    psg_after_tstate,
                    expected_clock_cycles,
                    advance_psg_clock,
                )?;
                return Ok(MachineStepOutcome::StoppedAtHorizon { at });
            }
            GrantDecision::StoppedAtBoundary { at, plan } => {
                self.commit_psg_for_elapsed_z80_cycles(
                    z80_cycles_before,
                    psg_after_tstate,
                    expected_clock_cycles,
                    advance_psg_clock,
                )?;
                return Ok(MachineStepOutcome::StoppedAtBoundary { at, plan });
            }
            GrantDecision::StoppedAtEndpoint { at, plan } => {
                self.commit_psg_for_elapsed_z80_cycles(
                    z80_cycles_before,
                    psg_after_tstate,
                    expected_clock_cycles,
                    advance_psg_clock,
                )?;
                return Ok(MachineStepOutcome::StoppedAtEndpoint { at, plan });
            }
            GrantDecision::BlockedIoWriteBoundary { .. } => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                });
            }
            GrantDecision::BlockedIoReadAuthorization { .. } => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                });
            }
            GrantDecision::BlockedInterruptAcknowledgeAuthorization { .. } => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::InterruptAcknowledgeAuthorizationMissing,
                });
            }
            GrantDecision::BlockedInterruptServicePending { .. } => {
                return Ok(MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::InterruptServicePending,
                });
            }
        };

        // CHRONOS has committed this local edge. On the integrated SMS path,
        // commit the matching PSG state before any later bus/CPU continuation
        // error can leave the peripheral behind virtual time. CPU-only diagnostic
        // paths deliberately opt out. This is software accounting, not a claim
        // about physical sub-T-state bus-edge ordering.
        self.commit_psg_for_elapsed_z80_cycles(
            z80_cycles_before,
            psg_after_tstate,
            expected_clock_cycles,
            advance_psg_clock,
        )?;

        let mut input = Z80TStateInput::default();
        if let Some((sample_id, next_sample_id, wait)) = wait_sample {
            let observation = self
                .bridge
                .record_wait_sample(grant, sample_id, wait.source, wait.asserted)
                .map_err(SmsMachineError::Bridge)?;
            self.performance_counters.wait_samples_recorded = self
                .performance_counters
                .wait_samples_recorded
                .saturating_add(1);
            input.wait_observation = Some(observation);
            self.wait_sample_cursor = Some(WaitSampleCursor {
                transaction_id: transaction_id.ok_or(SmsMachineError::MissingWaitTransactionId)?,
                next_sample_id,
                source: wait.source,
            });
        }
        if let Some((opcode_sample, value)) = sample_value {
            let sample = self
                .profile_recorder
                .measure_work(ProfileMetric::BusMemory, 1, || {
                    self.bridge.sample_read(grant, value)
                })
                .map_err(SmsMachineError::Bridge)?;
            // Track the last byte driven on the memory data bus: this is the
            // open-bus byte sampled by SMS1 low-port I/O reads ($00-$3F).
            self.last_memory_sampled_byte = value;
            if opcode_sample {
                input.opcode_sample = Some(sample);
            } else {
                input.memory_sample = Some(sample);
            }
        }
        if let Some((address, value, effect_id)) = memory_write
            && matches!(action, Z80Action::MemoryWrite(pins) if pins.commit_boundary)
        {
            if let Some(pending) = self.pending_mapper_write_authorization {
                if pending.address != address
                    || pending.value != value
                    || pending.effect_id != effect_id
                {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
                    });
                }
                let (profile, bridge, memory, last_receipt) = (
                    &mut self.profile_recorder,
                    &mut self.bridge,
                    &mut self.memory,
                    &mut self.last_mapper_write_receipt,
                );
                let receipt_result = profile.measure_work(ProfileMetric::BusMemory, 1, || {
                    bridge.commit_write(grant, effect_id, || {
                        *last_receipt =
                            Some(memory.commit_software_compatibility_mapper_write(
                                pending.authorization,
                            )?);
                        Ok(())
                    })
                });
                let receipt = receipt_result.map_err(|error| match error {
                    CommitError::Transaction(error) => SmsMachineError::MemoryCommit(error),
                    CommitError::Effect(error) => SmsMachineError::MapperWriteCommit(error),
                })?;
                input.memory_commit = Some(receipt);
            } else {
                // Existing software transaction-completion boundary; no physical
                // WR edge or sub-T-state timing is inferred here.
                let (profile, bridge, memory) = (
                    &mut self.profile_recorder,
                    &mut self.bridge,
                    &mut self.memory,
                );
                let receipt_result = profile.measure_work(ProfileMetric::BusMemory, 1, || {
                    bridge.commit_write_infallible(grant, effect_id, || {
                        let _ = memory.write(address, value);
                    })
                });
                let receipt = receipt_result.map_err(|error| match error {
                    CommitError::Transaction(error) => SmsMachineError::MemoryCommit(error),
                    CommitError::Effect(never) => match never {},
                })?;
                input.memory_commit = Some(receipt);
            }
        }

        if let Z80Action::IoRead(pins) = action
            && pins.phase == sun_z80_core::IoCyclePhase::T3
            && pins.data_sample
        {
            let sample = match self.decode_io_read(pins.port_address) {
                Some(SmsIoReadTarget::VdpData) => {
                    let (profile, bridge, vdp) =
                        (&mut self.profile_recorder, &mut self.bridge, &mut self.vdp);
                    profile
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            bridge.sample_read_staged(grant, vdp, 0xD001, |candidate| {
                                Ok::<u64, Infallible>(u64::from(candidate.read_data_port()))
                            })
                        })
                        .map_err(|error| match error {
                            CommitError::Transaction(error) => {
                                SmsMachineError::VdpReadSampleCommit(error)
                            }
                            CommitError::Effect(never) => match never {},
                        })?
                }
                Some(SmsIoReadTarget::ControllerPortA) => {
                    let value = if self.memory.memory_control().io_enabled() {
                        self.controller_port_a_value()
                    } else {
                        0xFF
                    };
                    self.profile_recorder
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            self.bridge.sample_read(grant, value)
                        })
                        .map_err(SmsMachineError::Bridge)?
                }
                Some(SmsIoReadTarget::ControllerPortB) => {
                    let value = if self.memory.memory_control().io_enabled() {
                        self.controller_port_b_value()
                    } else {
                        0xFF
                    };
                    self.profile_recorder
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            self.bridge.sample_read(grant, value)
                        })
                        .map_err(SmsMachineError::Bridge)?
                }
                Some(SmsIoReadTarget::VdpVCounter) => {
                    let Ok(value) = self.current_v_counter_value() else {
                        return Ok(MachineStepOutcome::BlockUnresolved {
                            reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                        });
                    };
                    self.profile_recorder
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            self.bridge.sample_read(grant, value)
                        })
                        .map_err(SmsMachineError::Bridge)?
                }
                Some(SmsIoReadTarget::VdpStatus) => {
                    let mut stage = self.vdp.status_read_stage();
                    let sample = {
                        let (profile, bridge, vdp) =
                            (&mut self.profile_recorder, &mut self.bridge, &mut self.vdp);
                        let sample = profile
                            .measure_work(ProfileMetric::BusIo, 1, || {
                                bridge.sample_read_staged(grant, &mut stage, 0xD003, |candidate| {
                                    Ok::<u64, Infallible>(u64::from(
                                        candidate.read_status_port().software_compatibility_value,
                                    ))
                                })
                            })
                            .map_err(|error| match error {
                                CommitError::Transaction(error) => {
                                    SmsMachineError::VdpReadSampleCommit(error)
                                }
                                CommitError::Effect(never) => match never {},
                            })?;
                        vdp.apply_status_read_stage(stage);
                        sample
                    };
                    self.refresh_vdp_interrupt_line();
                    sample
                }
                Some(SmsIoReadTarget::FmAudioControl) => {
                    let value = self.fm_audio_control & 0x0F;
                    self.fm_usage.control_reads = self.fm_usage.control_reads.saturating_add(1);
                    self.profile_recorder
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            self.bridge.sample_read(grant, value)
                        })
                        .map_err(SmsMachineError::Bridge)?
                }
                Some(SmsIoReadTarget::VdpHCounter) => {
                    self.light_phaser.h_counter_reads =
                        self.light_phaser.h_counter_reads.saturating_add(1);
                    let value = self.light_phaser.latched_h_counter;
                    self.profile_recorder
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            self.bridge.sample_read(grant, value)
                        })
                        .map_err(SmsMachineError::Bridge)?
                }
                Some(SmsIoReadTarget::LowPortWindow) => {
                    // SMS2 profiles drive $FF; SMS1 profiles leave the bus
                    // undriven, so the CPU samples the last memory byte.
                    let value = match self.software_profile().console() {
                        SmsConsoleModel::MasterSystem2 => 0xFF,
                        SmsConsoleModel::MasterSystem1 => self.last_memory_sampled_byte,
                    };
                    self.profile_recorder
                        .measure_work(ProfileMetric::BusIo, 1, || {
                            self.bridge.sample_read(grant, value)
                        })
                        .map_err(SmsMachineError::Bridge)?
                }
                None => {
                    return Ok(MachineStepOutcome::BlockUnresolved {
                        reason: MachineStepBlockReason::IoReadAuthorizationMissing,
                    });
                }
            };
            input.io_sample = Some(sample);
        }

        // The software-visible SMS1 completion order is explicit: first publish
        // the PSG input clock for this CHRONOS-confirmed T-state, then apply the
        // authorized PSG write at CompletedIoWriteOperation. This orders SUN's
        // deterministic model only; it does not infer a physical edge or setup time.
        if let Some((target, data, effect_id)) = io_write
            && matches!(action, Z80Action::IoWrite(pins) if pins.device_commit_pending)
        {
            let (
                profile,
                bridge,
                vdp,
                memory,
                controller_port_3f,
                ym2413,
                fm_audio_control,
                fm_usage,
                sdsc_data_capture,
                sdsc_last_control,
                sdsc_finished,
            ) = (
                &mut self.profile_recorder,
                &mut self.bridge,
                &mut self.vdp,
                &mut self.memory,
                &mut self.controller_port_3f,
                &mut self.ym2413,
                &mut self.fm_audio_control,
                &mut self.fm_usage,
                &mut self.sdsc_data_capture,
                &mut self.sdsc_last_control,
                &mut self.sdsc_finished,
            );
            let receipt = match target {
                SmsIoWriteTarget::Psg(_) | SmsIoWriteTarget::PsgSoftwareCompatibility => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || psg_after_tstate.write_data(data).map(|_| ()),
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::PsgCommit(error),
                        CommitError::Effect(error) => SmsMachineError::PsgEffect(error),
                    })?,
                SmsIoWriteTarget::SdscControl => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                *sdsc_last_control = data;
                                match data {
                                    // SDSC command 2: clear the debug console.
                                    0x02 => sdsc_data_capture.clear(),
                                    // SDSC command 1: suspend emulation / finished.
                                    0x01 => *sdsc_finished = true,
                                    _ => {}
                                }
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::SdscData => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                if sdsc_data_capture.len() < SDSC_CAPTURE_CAPACITY_BYTES {
                                    sdsc_data_capture.push(data);
                                }
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::VdpData => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                let _ = vdp.write_data_port(data);
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::VdpCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::VdpControl => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                let _ = vdp.write_control_port(data);
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::VdpCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::MemoryControlRamAndIoEnable => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                memory.write_memory_control_port(data);
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::ControllerPortControl => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                *controller_port_3f = data;
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::HighPortWriteNoEffect
                | SmsIoWriteTarget::FmPortNoEffectWithoutYm2413 => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || Ok::<(), Infallible>(()),
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::FmYm2413Address => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                if let Some(ym) = ym2413.as_mut() {
                                    ym.write_address(data);
                                    fm_usage.address_writes =
                                        fm_usage.address_writes.saturating_add(1);
                                }
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::FmYm2413Data => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                if let Some(ym) = ym2413.as_mut() {
                                    ym.write_data(data);
                                    fm_usage.data_writes = fm_usage.data_writes.saturating_add(1);
                                }
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
                SmsIoWriteTarget::FmAudioControl => profile
                    .measure_work(ProfileMetric::BusIo, 1, || {
                        bridge.commit_io_write(
                            grant,
                            BusBoundary::IoWriteOperationCompletion,
                            effect_id,
                            || {
                                *fm_audio_control = data & 0x0F;
                                fm_usage.control_writes = fm_usage.control_writes.saturating_add(1);
                                if data & 0x01 != 0 {
                                    fm_usage.fm_output_enabled_observed = true;
                                }
                                Ok::<(), Infallible>(())
                            },
                        )
                    })
                    .map_err(|error| match error {
                        CommitError::Transaction(error) => SmsMachineError::IoWriteCommit(error),
                        CommitError::Effect(never) => match never {},
                    })?,
            };
            input.io_commit = Some(receipt);
            io_write_committed = true;
            psg_write_committed = matches!(
                target,
                SmsIoWriteTarget::Psg(_) | SmsIoWriteTarget::PsgSoftwareCompatibility
            );
            #[cfg(test)]
            {
                self.io_commit_authorization = None;
            }
        }

        self.profile_recorder
            .measure_work(ProfileMetric::Z80, 1, || {
                self.bridge.complete_grant(grant, input)
            })
            .map_err(SmsMachineError::Bridge)?;
        if self.profile_mode() == ProfileMode::Deep
            && let Some(sample) = input.opcode_sample
        {
            self.observe_deep_opcode_sample(sample.value() as u8);
        }
        self.light_phaser.advance_tstates(1);
        self.performance_counters.z80_tstates_completed = self
            .performance_counters
            .z80_tstates_completed
            .saturating_add(1);
        if transaction_complete {
            self.performance_counters.bus_transactions_completed = self
                .performance_counters
                .bus_transactions_completed
                .saturating_add(1);
            match action {
                Z80Action::M1(_) | Z80Action::MemoryRead(_) => {
                    self.performance_counters.memory_read_transactions = self
                        .performance_counters
                        .memory_read_transactions
                        .saturating_add(1);
                }
                Z80Action::MemoryWrite(_) => {
                    self.performance_counters.memory_write_transactions = self
                        .performance_counters
                        .memory_write_transactions
                        .saturating_add(1);
                }
                Z80Action::IoRead(_) => {
                    self.performance_counters.io_read_transactions = self
                        .performance_counters
                        .io_read_transactions
                        .saturating_add(1);
                }
                Z80Action::IoWrite(_) => {
                    self.performance_counters.io_write_transactions = self
                        .performance_counters
                        .io_write_transactions
                        .saturating_add(1);
                }
                _ => {}
            }
        }
        if psg_write_committed {
            self.psg = psg_after_tstate;
        }
        if io_write_committed {
            self.pending_io_write_authorization = None;
        }
        if transaction_complete {
            self.wait_sample_cursor = None;
            self.pending_io_read_authorization = None;
            self.pending_mapper_write_authorization = None;
        }

        Ok(MachineStepOutcome::TStateCompleted {
            action,
            at: grant.at(),
        })
    }

    fn prepare_psg_clock_candidate(&mut self) -> Result<SmsPsg, SmsMachineError> {
        let mut candidate = self.psg;
        let advance = self
            .profile_recorder
            .measure_work(ProfileMetric::Psg, 1, || candidate.advance_input_clocks(1));
        match advance {
            Ok(_) => Ok(candidate),
            Err(
                sun_sms_psg::PsgError::Tone2NoiseClockBlocked
                | sun_sms_psg::PsgError::Tone2PeriodTooSmall(_),
            ) => Err(SmsMachineError::PsgClockUnresolved),
            Err(error) => Err(SmsMachineError::PsgClock(error)),
        }
    }

    fn preflight_psg_clock_if_next_edge(
        &mut self,
        constraints: AdvanceConstraints,
    ) -> Result<(), SmsMachineError> {
        match self
            .bridge
            .preview_next_tstate_clock_cycles(constraints)
            .map_err(SmsMachineError::Bridge)?
        {
            0 => Ok(()),
            1 => self.prepare_psg_clock_candidate().map(|_| ()),
            unexpected => Err(SmsMachineError::PsgClockAdvanceMismatch(unexpected)),
        }
    }

    fn commit_psg_for_elapsed_z80_cycles(
        &mut self,
        cycles_before: u128,
        candidate: SmsPsg,
        expected_clock_cycles: u128,
        advance_psg_clock: bool,
    ) -> Result<(), SmsMachineError> {
        let elapsed = self
            .bridge
            .clock()
            .total_cycles()
            .checked_sub(cycles_before)
            .ok_or(SmsMachineError::PsgClockDomainReversed)?;
        if elapsed != expected_clock_cycles {
            return Err(SmsMachineError::PsgClockAdvanceMismatch(elapsed));
        }
        match elapsed {
            0 => Ok(()),
            1 if advance_psg_clock => {
                self.psg = candidate;
                if let Some(ym) = self.ym2413.as_mut() {
                    ym.advance_input_clocks(1);
                }
                self.performance_counters.chronos_clock_cycles_advanced = self
                    .performance_counters
                    .chronos_clock_cycles_advanced
                    .saturating_add(1);
                self.performance_counters.psg_input_clocks_advanced = self
                    .performance_counters
                    .psg_input_clocks_advanced
                    .saturating_add(1);
                Ok(())
            }
            1 => {
                self.performance_counters.chronos_clock_cycles_advanced = self
                    .performance_counters
                    .chronos_clock_cycles_advanced
                    .saturating_add(1);
                Ok(())
            }
            unexpected => Err(SmsMachineError::PsgClockAdvanceMismatch(unexpected)),
        }
    }

    fn io_read_authorization_matches_context(
        &self,
        authorization: IoReadAuthorization,
        operation: IoOperationId,
        port: PortMatch,
        effect_disposition: IoReadEffectDisposition,
        drive_disposition: IoReadDriveDisposition,
    ) -> bool {
        self.is_sms1_software_compatibility_context()
            && authorization.basis() == IoAuthorizationBasis::SoftwareCompatibility
            && authorization.profile() == self.context.profile()
            && authorization.software_model()
                == self.context.device_model.contract_identity().unwrap()
            && authorization.device() == self.context.hardware()
            && authorization.sms_hardware_profile().is_none()
            && authorization.hardware_requirements().is_none()
            && authorization.owner_id() == self.context.z80_owner()
            && authorization.generation() == self.context.generation()
            && authorization.operation() == operation
            && authorization.port() == port
            && authorization.sample_boundary() == IoReadSampleBoundary::T3Inference
            && authorization.effect_disposition() == effect_disposition
            && authorization.drive_disposition() == drive_disposition
            && authorization.evidence_class() == DeviceEvidenceClass::Observation
            && authorization.evidence_review_disposition()
                == sun_device_contracts::EvidenceReviewDisposition::Accepted
    }

    fn io_authorization_matches_context(&self, authorization: IoCommitAuthorization) -> bool {
        let common = authorization.profile() == self.context.profile()
            && authorization.software_model()
                == self.context.device_model.contract_identity().unwrap()
            && authorization.device() == self.context.hardware()
            && authorization.owner_id() == self.context.z80_owner()
            && authorization.generation() == self.context.generation()
            && authorization.direction() == IoDirection::Write
            && authorization.evidence_class() == DeviceEvidenceClass::Observation
            && authorization.compatibility_boundary()
                == CompatibilityBoundary::CompletedIoWriteOperation
            && authorization.rendezvous() == IoCommitRendezvous::CpuBridgeCompletion;
        if !common {
            return false;
        }
        match authorization.basis() {
            IoAuthorizationBasis::PhysicalHardware => {
                let operation_supported = matches!(
                    authorization.operation().as_str(),
                    "sms1.psg.n02.tone0-volume-latch" | "sms1.psg.n02.tone0-volume-data"
                );
                let selected_port = [
                    PortMatch::new(0x9F7E, u16::MAX).unwrap(),
                    PortMatch::new(0x9F7F, u16::MAX).unwrap(),
                ]
                .contains(&authorization.port());
                let Some(hardware_profile) = self.context.sms_hardware_profile() else {
                    return false;
                };
                let expected_requirements = HardwareIdentityRequirements::new([true; 9]);
                operation_supported
                    && selected_port
                    && authorization.sms_hardware_profile() == Some(hardware_profile)
                    && authorization.hardware_requirements() == Some(expected_requirements)
                    && expected_requirements.is_satisfied_by(hardware_profile)
            }
            IoAuthorizationBasis::SoftwareCompatibility => {
                self.is_sms1_software_compatibility_context()
                    && authorization.sms_hardware_profile().is_none()
                    && authorization.hardware_requirements().is_none()
                    && [
                        PortMatch::new(0x0040, 0x00C0).unwrap(),
                        PortMatch::new(0x0080, 0x00C1).unwrap(),
                        PortMatch::new(0x0081, 0x00C1).unwrap(),
                        PortMatch::new(0x0000, 0x00C1).unwrap(),
                        PortMatch::new(0x0001, 0x00C1).unwrap(),
                        PortMatch::new(0x00C0, 0x00E0).unwrap(),
                        PortMatch::new(0x00F0, 0x00FF).unwrap(),
                        PortMatch::new(0x00F1, 0x00FF).unwrap(),
                        PortMatch::new(0x00F2, 0x00FF).unwrap(),
                        PortMatch::new(0x00FC, 0x00FF).unwrap(),
                        PortMatch::new(0x00FD, 0x00FF).unwrap(),
                    ]
                    .contains(&authorization.port())
                    && matches!(
                        authorization.operation().as_str(),
                        "sms1.psg.data-write"
                            | "sms1.vdp.data-write"
                            | "sms1.vdp.control-write"
                            | "sms1.memory-control.ram-and-io-enable"
                            | "sms1.controller.port-control-write"
                            | "sms1.io.high-port-write-no-effect"
                            | "sms1.fm.port-write-no-effect-without-ym2413"
                            | "sms1.fm.ym2413-address-write"
                            | "sms1.fm.ym2413-data-write"
                            | "sms1.fm.audio-control-write"
                            | "sms1.sdsc.control-write"
                            | "sms1.sdsc.data-write"
                    )
            }
        }
    }

    fn decode_io_write(&self, port_address: u16, data: u8) -> Option<SmsIoWriteTarget> {
        // The exact N02 physical fixture remains available to hardware-backed
        // contexts. The admitted software profile uses the broader documented
        // PSG write window, including bytes that overlap that fixture's values.
        let low = port_address as u8;
        if self.ym2413.is_some() {
            match low {
                0xF0 => return Some(SmsIoWriteTarget::FmYm2413Address),
                0xF1 => return Some(SmsIoWriteTarget::FmYm2413Data),
                0xF2 => return Some(SmsIoWriteTarget::FmAudioControl),
                _ => {}
            }
        }
        if self.is_sms1_software_compatibility_context() && low & 0xC0 == 0x40 {
            Some(SmsIoWriteTarget::PsgSoftwareCompatibility)
        } else {
            decode_sms_io_write(port_address, data)
        }
    }

    fn io_write_port_match(decoded: SmsIoWriteTarget, port_address: u16) -> Option<PortMatch> {
        match decoded {
            SmsIoWriteTarget::PsgSoftwareCompatibility => PortMatch::new(0x0040, 0x00C0),
            SmsIoWriteTarget::HighPortWriteNoEffect => PortMatch::new(0x00C0, 0x00E0),
            SmsIoWriteTarget::FmPortNoEffectWithoutYm2413 => {
                PortMatch::new(u16::from(port_address as u8), 0x00FF)
            }
            SmsIoWriteTarget::SdscControl => PortMatch::new(0x00FC, 0x00FF),
            SmsIoWriteTarget::SdscData => PortMatch::new(0x00FD, 0x00FF),
            SmsIoWriteTarget::MemoryControlRamAndIoEnable => PortMatch::new(0x0000, 0x00C1),
            SmsIoWriteTarget::ControllerPortControl => PortMatch::new(0x0001, 0x00C1),
            SmsIoWriteTarget::VdpData => PortMatch::new(0x0080, 0x00C1),
            SmsIoWriteTarget::VdpControl => PortMatch::new(0x0081, 0x00C1),
            _ if decoded.is_software_compatibility() => {
                PortMatch::new(u16::from(port_address as u8), 0x00FF)
            }
            _ => PortMatch::new(port_address, u16::MAX),
        }
    }

    fn io_write_is_authorized(
        &self,
        pins: sun_z80_core::IoWritePins,
        authorization: IoCommitAuthorization,
    ) -> bool {
        if !self.io_authorization_matches_context(authorization)
            || !authorization.authorizes_port_write(pins.port_address)
        {
            return false;
        }
        let Some(decoded) = self.decode_io_write(pins.port_address, pins.data) else {
            return false;
        };
        if decoded.operation_id() != authorization.operation().as_str() {
            return false;
        }
        match decoded {
            SmsIoWriteTarget::PsgSoftwareCompatibility
            | SmsIoWriteTarget::HighPortWriteNoEffect
            | SmsIoWriteTarget::FmPortNoEffectWithoutYm2413
            | SmsIoWriteTarget::FmYm2413Address
            | SmsIoWriteTarget::FmYm2413Data
            | SmsIoWriteTarget::FmAudioControl
            | SmsIoWriteTarget::ControllerPortControl
            | SmsIoWriteTarget::SdscControl
            | SmsIoWriteTarget::SdscData => {
                authorization.basis() == IoAuthorizationBasis::SoftwareCompatibility
            }
            SmsIoWriteTarget::Psg(io_decode::N02PsgWrite::Tone0VolumeLatch) => {
                authorization.basis() == IoAuthorizationBasis::PhysicalHardware
            }
            SmsIoWriteTarget::Psg(io_decode::N02PsgWrite::Tone0VolumeData) => {
                authorization.basis() == IoAuthorizationBasis::PhysicalHardware
                    && self.psg.latched_register() == 1
            }
            SmsIoWriteTarget::VdpData => {
                authorization.basis() == IoAuthorizationBasis::SoftwareCompatibility
            }
            SmsIoWriteTarget::VdpControl => {
                authorization.basis() == IoAuthorizationBasis::SoftwareCompatibility
                    && self.vdp.can_write_control_port(pins.data)
            }
            SmsIoWriteTarget::MemoryControlRamAndIoEnable => {
                authorization.basis() == IoAuthorizationBasis::SoftwareCompatibility
                    && (self.memory.bios().is_some()
                        || (pins.data ^ self.memory.memory_control().port_value()) & !0x17 == 0)
            }
        }
    }
    #[cfg(test)]
    pub fn set_test_io_commit_authorization(
        &mut self,
        authorization: IoCommitAuthorization,
    ) -> Result<(), SmsMachineError> {
        if self.bridge.cpu().next_action().is_ok()
            || !self.io_authorization_matches_context(authorization)
        {
            return Err(SmsMachineError::IoAuthorizationContextMismatch);
        }
        self.io_commit_authorization = Some(authorization);
        Ok(())
    }

    /// Latch one console PAUSE press as an NMI edge at the current CHRONOS boundary.
    ///
    /// This publishes the active and inactive NMI levels without advancing virtual
    /// time. The Z80 core owns edge detection and acceptance at its next valid boundary.
    pub fn request_console_pause(&mut self) {
        self.bridge.set_interrupt_lines(false, true);
        self.bridge.set_interrupt_lines(false, false);
    }

    pub const fn context(&self) -> &SmsMachineContext {
        &self.context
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

    pub fn cartridge_sram_size(&self) -> Option<sun_sms_memory::CartridgeSramSize> {
        self.memory
            .cartridge_opt()
            .and_then(sun_sms_memory::Cartridge::cartridge_sram_size)
    }

    pub fn cartridge_sram(&self) -> Option<&[u8]> {
        self.memory
            .cartridge_opt()
            .and_then(sun_sms_memory::Cartridge::cartridge_sram)
    }

    pub fn load_cartridge_sram(
        &mut self,
        contents: &[u8],
    ) -> Result<(), sun_sms_memory::CartridgeError> {
        self.memory.load_cartridge_sram(contents)
    }
    pub const fn vdp(&self) -> &SmsVdp {
        &self.vdp
    }

    /// Latch collision, overflow and the first additional SAT index produced
    /// by the trusted Mode 4 scanline evaluator. The VDP status-read operation
    /// owns acknowledgement; later line observations cannot replace the first
    /// index while overflow remains pending.
    pub fn latch_vdp_sprite_scanline_status(
        &mut self,
        observation: &sun_sms_vdp::VdpComposedScanline,
    ) {
        self.vdp.latch_sprite_scanline_status(observation);
    }

    pub fn latch_vdp_sprite_flags(
        &mut self,
        sprite_collision: bool,
        sprite_overflow: bool,
        sprite_overflow_index: Option<u8>,
    ) {
        self.vdp
            .latch_sprite_flags(sprite_collision, sprite_overflow, sprite_overflow_index);
    }
    pub const fn psg(&self) -> &SmsPsg {
        &self.psg
    }
    /// Last committed software mapper effect receipt, if any.
    pub const fn last_mapper_write_receipt(&self) -> Option<SegaMapperWriteReceipt> {
        self.last_mapper_write_receipt
    }
    /// Current output/direction latch for controller port $3F.
    pub const fn controller_port_3f(&self) -> u8 {
        self.controller_port_3f
    }

    /// Replace the logical state of both standard SMS joypads.
    ///
    /// This is an input-state update only: it does not advance CHRONOS or
    /// mutate CPU, VDP, PSG, mapper, or bus transaction state.
    pub fn set_controller_input(&mut self, input: SmsControllerInput) {
        self.controller_input = input;
    }

    /// Replace the logical Light Phaser aim/trigger state (Port 1).
    pub fn set_light_phaser_input(&mut self, input: SmsLightPhaserInput) {
        self.light_phaser.input = input;
        if !input.enabled {
            self.light_phaser.th_low_tstates_remaining = 0;
        }
    }

    pub const fn light_phaser_input(&self) -> SmsLightPhaserInput {
        self.light_phaser.input
    }

    pub const fn latched_h_counter(&self) -> u8 {
        self.light_phaser.latched_h_counter
    }

    pub const fn light_phaser_th_low(&self) -> bool {
        self.light_phaser.th_low_tstates_remaining > 0
    }

    pub const fn light_phaser_h_counter_reads(&self) -> u64 {
        self.light_phaser.h_counter_reads
    }

    /// Clear active-low Port A TH at VBlank entry so the sensor never stays stuck low.
    pub fn clear_light_phaser_th(&mut self) {
        self.light_phaser.th_low_tstates_remaining = 0;
    }

    /// Current SegaScope 3-D Glasses hardware shutter eye (`$FFF8-$FFFB` bit 0).
    pub const fn sega_scope_eye(&self) -> SegaScopeEye {
        self.memory.sega_scope_eye()
    }

    /// Total `$FFF8-$FFFB` shutter writes observed since boot/restore.
    pub const fn sega_scope_shutter_writes(&self) -> u64 {
        self.memory.sega_scope_shutter_writes()
    }

    /// Evaluate Light Phaser optical luminosity at the given rendered active
    /// scanline, asserting a bounded per-scanline Port A TH low pulse (`$DD` bit 6)
    /// and latching the VDP H-counter (`$7F`) on each lit scanline.
    pub fn evaluate_light_phaser_scanline(
        &mut self,
        scanline_index: u16,
        rgb_pixels: &[sun_sms_vdp::Sms1RgbColor; 256],
    ) {
        if !self.light_phaser.input.enabled {
            self.light_phaser.th_low_tstates_remaining = 0;
            return;
        }
        let aim_x = self.light_phaser.input.x.min(255) as usize;
        let aim_y = self.light_phaser.input.y;
        // Center the 6-scanline optical aperture around `aim_y` (accounting for
        // scanline-boundary delivery so the V-Counter average lands directly on `aim_y`).
        let y_start = aim_y.saturating_sub(3);
        let y_end = aim_y.saturating_add(2);
        let detected = if scanline_index >= y_start && scanline_index <= y_end {
            let x_start = aim_x.saturating_sub(6);
            let x_end = (aim_x + 6).min(255);
            rgb_pixels[x_start..=x_end].iter().any(|c| {
                let luma = (77u16 * u16::from(c.red)
                    + 150u16 * u16::from(c.green)
                    + 29u16 * u16::from(c.blue))
                    >> 8;
                luma >= 120
            })
        } else {
            false
        };

        if detected {
            // Software-compatibility SMS Light Phaser H-counter latch: active pixels
            // 0..255 map to 2-pixel H-counter counts plus +28px (+0x0E) sensor offset.
            self.light_phaser.latched_h_counter = ((aim_x.min(255) + 28) >> 1) as u8;
            // Assert TH low for 64 Z80 T-states (~28% of a 228-T-state scanline) so
            // multi-sample Light Phaser polling routines observe both TH=0 and TH=1
            // on every lit scanline.
            self.light_phaser.th_low_tstates_remaining = 64;
        } else {
            self.light_phaser.th_low_tstates_remaining = 0;
        }
    }

    fn controller_port_a_value(&self) -> u8 {
        let mut value = self.controller_input.port_dc_value();
        if self.light_phaser.input.enabled {
            // When the Light Phaser is plugged into Port 1, joypad directions and
            // TR are released (high) and only Port A TL ($DC bit 4) carries the trigger.
            value |= 0x3F;
            if self.light_phaser.input.trigger {
                value &= !0x10;
            }
        }
        // Port A TR is read on $DC bit 5; $3F bit 0 selects direction and
        // bit 4 supplies the output level.
        if self.controller_port_3f & 0x01 == 0 {
            value = (value & !0x20) | ((self.controller_port_3f & 0x10) << 1);
        }
        value
    }

    fn controller_port_b_value(&self) -> u8 {
        let mut value = self.controller_input.port_dd_value();
        // Port B TR is read on $DD bit 3; $3F bit 2 selects direction and
        // bit 6 supplies the output level.
        if self.controller_port_3f & 0x04 == 0 {
            value = (value & !0x08) | ((self.controller_port_3f & 0x40) >> 3);
        }

        // Light Phaser photodiode drives Port A TH ($DD bit 6, active-low) when
        // TH is configured as input ($3F bit 1 == 1).
        if self.light_phaser.input.enabled
            && (self.controller_port_3f & 0x02 != 0)
            && self.light_phaser.th_low_tstates_remaining > 0
        {
            value &= !0x40;
        }

        // The admitted SMS1 NTSC Japan software profile has no usable TH
        // input: when either TH pin is configured as an output, the matching
        // $DD read bit is observed low regardless of the programmed output
        // level. This is a profile compatibility rule, not a physical
        // identity claim for unresolved board revisions.
        if self.is_sms1_software_compatibility_context() {
            if self.export_th_readback {
                if self.controller_port_3f & 0x02 == 0 {
                    value = (value & !0x40) | ((self.controller_port_3f & 0x20) << 1);
                }
                if self.controller_port_3f & 0x08 == 0 {
                    value = (value & !0x80) | (self.controller_port_3f & 0x80);
                }
            } else {
                if self.controller_port_3f & 0x02 == 0 {
                    value &= !0x40; // Port A TH -> $DD bit 6.
                }
                if self.controller_port_3f & 0x08 == 0 {
                    value &= !0x80; // Port B TH -> $DD bit 7.
                }
            }
        }
        value
    }

    pub fn set_export_th_readback(&mut self, enabled: bool) {
        self.export_th_readback = enabled;
    }

    pub const fn controller_input(&self) -> SmsControllerInput {
        self.controller_input
    }

    /// Render the current stable VDP state as a static SMS1 Mode 4 RGB8 frame.
    ///
    /// Per-line vertical-scroll latches are explicit caller input. The method
    /// snapshots CRAM by borrowing the current device state and performs only
    /// pure rendering/conversion: it does not advance CHRONOS, mutate devices,
    /// publish a host framebuffer, or represent mid-frame writes.
    pub fn render_mode4_static_frame_rgb8(
        &self,
        latched_vertical_scroll_by_line: &[u8; sun_sms_vdp::VDP_MODE4_STATIC_FRAME_LINES],
    ) -> Result<VdpRgbStaticFrame, VdpRenderError> {
        let indexed_frame = self
            .vdp
            .render_mode4_static_frame(latched_vertical_scroll_by_line)?;
        Ok(indexed_frame.convert_to_rgb8(self.vdp.cram()))
    }
}

/// Explicit WAIT input for a Z80 T-state that samples the WAIT line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitSampleInput {
    pub source: WaitSource,
    pub asserted: bool,
}

#[derive(Debug, Clone, Copy)]
struct PendingIoWriteAuthorization {
    transaction_id: u64,
    port_address: u16,
    data: u8,
    effect_id: u64,
    authorization: IoCommitAuthorization,
}

impl PendingIoWriteAuthorization {
    fn matches(self, pins: sun_z80_core::IoWritePins, decoded: SmsIoWriteTarget) -> bool {
        self.transaction_id == pins.transaction_id
            && self.port_address == pins.port_address
            && self.data == pins.data
            && self.authorization.operation().as_str() == decoded.operation_id()
            && self.authorization.authorizes_port_write(pins.port_address)
    }
}

#[derive(Debug, Clone, Copy)]
struct PendingIoReadAuthorization {
    transaction_id: u64,
    port_address: u16,
    authorization: IoReadAuthorization,
}

impl PendingIoReadAuthorization {
    fn matches(self, pins: sun_z80_core::IoReadPins) -> bool {
        self.transaction_id == pins.transaction_id
            && self.port_address == pins.port_address
            && self.authorization.authorizes_port_read(pins.port_address)
    }
}

#[derive(Debug, Clone, Copy)]
struct PendingMapperWriteAuthorization {
    transaction_id: u64,
    address: u16,
    value: u8,
    effect_id: u64,
    authorization: SegaMapperWriteAuthorization,
}

impl PendingMapperWriteAuthorization {
    fn matches(self, pins: sun_z80_core::MemoryWritePins) -> bool {
        self.transaction_id == pins.transaction_id
            && self.address == pins.address
            && self.value == pins.data
            && self.authorization.address() == pins.address
            && self.authorization.value() == pins.data
    }
}

#[derive(Debug, Clone, Copy)]
struct StepActionPlan {
    transaction_id: Option<u64>,
    wait_required: bool,
    sample_value: Option<(bool, u8)>,
    transaction_complete: bool,
    memory_write: Option<(u16, u8, u64)>,
    io_write: Option<(SmsIoWriteTarget, u8, u64)>,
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
    MemoryWriteTargetUnresolved,
    MapperWriteAuthorizationMissing,
    IoReadDecodeUnresolved,
    IoReadAuthorizationMissing,
    IoWriteDecodeUnresolved,
    IoWriteAuthorizationMissing,
    InterruptAcknowledgeAuthorizationMissing,
    InterruptServicePending,
    PsgClockUnresolved,
    PsgWriteOrderingUnresolved,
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

/// Stop reason for a bounded CPU-only or integrated SMS execution loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsCpuRunStopReason {
    SafeHorizonReached {
        at: MachineTime,
    },
    TemporalBoundary {
        at: MachineTime,
        plan: AdvancePlan,
    },
    TemporalEndpoint {
        at: MachineTime,
        plan: AdvancePlan,
    },
    BlockUnresolved {
        reason: MachineStepBlockReason,
    },
    TStateBudgetExhausted {
        at: MachineTime,
    },
    /// Caller-owned digital PSG capture storage filled before the next /16 tick.
    PsgCaptureBufferFull {
        at: MachineTime,
    },
}

/// Result of one bounded CPU-only or integrated SMS run. T-state counts are grants actually
/// completed by CHRONOS, not predicted instruction timings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsCpuRunReport {
    pub start_time: MachineTime,
    pub end_time: MachineTime,
    pub tstates_completed: u64,
    pub instructions_completed: u64,
    pub active_instruction_id: Option<u64>,
    pub stop_reason: SmsCpuRunStopReason,
}

/// One digital PSG snapshot captured at its CHRONOS virtual timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsPsgCaptureSample {
    pub at: MachineTime,
    pub output: PsgDigitalOutput,
    pub fm_output: Option<i32>,
    pub fm_audio_control: u8,
}

impl SmsPsgCaptureSample {
    pub const fn psg_only(at: MachineTime, output: PsgDigitalOutput) -> Self {
        Self {
            at,
            output,
            fm_output: None,
            fm_audio_control: 0,
        }
    }
}

/// Result of a bounded run that also captures committed digital PSG ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsPsgCaptureRunReport {
    pub run: SmsCpuRunReport,
    pub samples_written: usize,
}

/// An internal machine error after a capture attempt, including any digital
/// samples already written for CHRONOS-committed PSG edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsPsgCaptureRunError {
    pub error: SmsMachineError,
    pub samples_written: usize,
}

impl fmt::Display for SmsPsgCaptureRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PSG capture failed after {} committed samples: {}",
            self.samples_written, self.error
        )
    }
}

impl std::error::Error for SmsPsgCaptureRunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Result of the coarse-grained instruction driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineInstructionOutcome {
    Completed {
        opcode: u8,
    },
    /// The instruction continuation is preserved for a later resume.
    Stopped(MachineStepOutcome),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsMachineError {
    Bridge(BridgeError),
    MemoryCommit(TransactionError),
    MemoryEffectIdExhausted,
    PsgClock(sun_sms_psg::PsgError),
    PsgClockUnresolved,
    PsgClockDomainReversed,
    PsgClockAdvanceMismatch(u128),
    IoAuthorizationContextMismatch,
    IoWriteCommit(TransactionError),
    PsgCommit(TransactionError),
    PsgEffect(sun_sms_psg::PsgError),
    PsgEffectIdExhausted,
    IoEffectIdExhausted,
    MapperWriteCommit(SegaMapperWriteError),
    VdpCommit(TransactionError),
    VdpReadSample(BridgeError),
    VdpReadSampleCommit(TransactionError),
    UnexpectedWaitInput,
    MissingWaitTransactionId,
    WaitSampleCounterOverflow,
    Context(ContextError),
    ResetProfileUnsupported,
}

impl From<ContextError> for SmsMachineError {
    fn from(value: ContextError) -> Self {
        Self::Context(value)
    }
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
    use sun_chronos_coordinator::{OwnedDeadline, TemporalIdentity};
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{
        DeviceRevision, EvidenceClass as DeviceEvidenceClass, EvidenceReviewDisposition,
        HardwareFieldEvidence, HardwareFieldValue, TestEvidence,
    };
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{
        CRAM_BYTES, DisplayHeight, REGISTER_COUNT, SmsVdpInitialState, VRAM_BYTES, VdpRegion,
    };
    use sun_z80_core::{IoCyclePhase, IoReadPins};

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

    fn sms1_reset_authority_context() -> (SmsMachineContextAuthority, SmsMachineContext) {
        let mut authority = SmsMachineContextAuthority::new(7).unwrap();
        let profile = SMS1_NTSC_JAPAN.profile_identity().unwrap();
        let model = DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap();
        let hardware =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap();
        let _ = authority.next_context(profile, model, hardware).unwrap();
        let _ = authority.next_context(profile, model, hardware).unwrap();
        let context = authority.next_context(profile, model, hardware).unwrap();
        (authority, context)
    }

    fn software_context_for(profile: SmsSoftwareProfile) -> SmsMachineContext {
        SmsMachineContext::new(
            profile.profile_identity().unwrap(),
            DeviceModelIdentity::new(
                profile.id(),
                profile.revision(),
                profile.contract_revision(),
            )
            .unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            7,
            3,
        )
        .unwrap()
    }

    fn software_compatibility_context() -> SmsMachineContext {
        SmsMachineContext::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            7,
            3,
        )
        .unwrap()
    }

    fn software_mapper_machine(
        program: &[u8],
        registers: Z80Registers,
        memory_control: u8,
    ) -> SmsMachine {
        let mut rom = vec![0; 8 * 0x4000];
        rom[..program.len()].copy_from_slice(program);
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(memory_control),
            [0; SYSTEM_RAM_BYTES],
        );
        synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            registers,
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        )
    }

    fn software_sram_machine(
        program: &[u8],
        registers: Z80Registers,
        memory_control: u8,
        sram_size: sun_sms_memory::CartridgeSramSize,
    ) -> SmsMachine {
        let mut rom = vec![0; 8 * 0x4000];
        rom[..program.len()].copy_from_slice(program);
        let cartridge = Cartridge::new_sega_with_sram(rom, [0, 1, 2], 0, sram_size).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(memory_control),
            [0; SYSTEM_RAM_BYTES],
        );
        synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            registers,
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        )
    }

    fn software_mapper_machine_with_mapper_control(
        program: &[u8],
        registers: Z80Registers,
        mapper_control: u8,
    ) -> SmsMachine {
        let mut rom = vec![0; 8 * 0x4000];
        rom[..program.len()].copy_from_slice(program);
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], mapper_control).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            registers,
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        )
    }

    fn unknown_sms_hardware_profile() -> SmsHardwareProfileIdentity {
        SmsHardwareProfileIdentity::new(
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
            HardwareFieldValue::unknown(),
        )
    }

    fn test_hardware_field(value: &'static str) -> HardwareFieldValue {
        let evidence = HardwareFieldEvidence::new(
            DeviceEvidenceClass::Fact,
            EvidenceReviewDisposition::Accepted,
            "test://sms-machine/structured-hardware-profile",
            "sms-machine-test-fixture-v1",
            None,
        )
        .unwrap();
        HardwareFieldValue::known(value, evidence).unwrap()
    }

    /// Synthetic test identity only; it makes no claim about a physical SMS board.
    fn test_sms_hardware_profile(vdp_part_number: &'static str) -> SmsHardwareProfileIdentity {
        SmsHardwareProfileIdentity::new(
            test_hardware_field("test-board-part"),
            test_hardware_field("test-board-revision"),
            test_hardware_field("test-silicon-revision"),
            test_hardware_field("test-io-asic"),
            test_hardware_field(vdp_part_number),
            test_hardware_field("test-cpu"),
            test_hardware_field("test-region-video"),
            test_hardware_field("test-clock-profile"),
            test_hardware_field("test-bios-state"),
        )
    }

    #[test]
    fn cpu_reset_cancels_pending_grant_preserves_devices_and_runs_three_hold_tstates() {
        let (mut authority, context) = sms1_reset_authority_context();
        let mut machine = synthetic_machine_with_context(
            vec![0x00],
            0,
            Z80Registers {
                pc: 0x4567,
                sp: 0xDFF0,
                ..Z80Registers::default()
            },
            context,
        );
        machine.controller_port_3f = 0x5A;
        let memory_control = machine.memory.memory_control();
        let vdp_before = machine.vdp.snapshot();
        let psg_before = machine.psg.snapshot();

        machine.begin_instruction().unwrap();
        let GrantDecision::Granted(grant) = machine
            .bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        else {
            panic!("expected an admitted M1 T-state");
        };
        let reset_at = machine.current_time();
        let old_cpu = machine.bridge.cpu().snapshot();

        let receipt = machine.reset_cpu(&mut authority).unwrap();

        assert_eq!(receipt.old_generation, 3);
        assert_eq!(receipt.new_generation, 4);
        assert_eq!(receipt.reset_at, reset_at);
        assert_eq!(receipt.cancelled_grant_id, Some(grant.id()));
        assert_eq!(receipt.cancelled_transaction_key, grant.transaction_key());
        assert_eq!(receipt.reset_hold_tstates, 3);
        assert_eq!(machine.current_time(), reset_at);
        assert_eq!(machine.context.generation, 4);
        assert_eq!(authority.next_generation, Some(5));
        assert_eq!(machine.active_instruction_id, None);
        assert!(machine.pending_wait_sample.is_none());
        assert!(machine.wait_sample_cursor.is_none());
        assert!(machine.pending_io_write_authorization.is_none());
        assert!(machine.pending_io_read_authorization.is_none());
        assert!(machine.pending_mapper_write_authorization.is_none());
        assert!(machine.last_mapper_write_receipt.is_none());
        assert_eq!(machine.controller_port_3f, 0x5A);
        assert_eq!(machine.memory.memory_control(), memory_control);
        assert_eq!(machine.vdp.snapshot(), vdp_before);
        assert_eq!(machine.psg.snapshot(), psg_before);

        let bridge_snapshot = machine.bridge.snapshot();
        assert_eq!(bridge_snapshot.cpu().generation, 4);
        assert_eq!(bridge_snapshot.adapter().generation, 4);
        assert_eq!(
            bridge_snapshot.cpu().next_transaction_id,
            old_cpu.next_transaction_id
        );
        assert!(!bridge_snapshot.has_pending_grant());
        assert_eq!(
            bridge_snapshot.cpu().execution,
            sun_z80_core::Z80ExecutionSnapshot::ResetHold {
                remaining_tstates: 3,
            }
        );

        for phase in [
            sun_z80_core::InternalTStatePhase::ResetT1,
            sun_z80_core::InternalTStatePhase::ResetT2,
            sun_z80_core::InternalTStatePhase::ResetT3,
        ] {
            assert_eq!(
                machine.bridge.cpu().next_action().unwrap(),
                Z80Action::InternalTState { opcode: 0, phase }
            );
            machine
                .step_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
                    None,
                )
                .unwrap();
        }
        assert_eq!(
            machine.bridge.cpu().next_action(),
            Err(sun_z80_core::Z80Error::NoInstructionActive)
        );

        machine.begin_instruction().unwrap();
        assert_eq!(machine.bridge.cpu().snapshot().generation, 4);
    }

    #[test]
    fn cpu_reset_rejects_stale_generation_authority_atomically() {
        let (mut authority, context) = sms1_reset_authority_context();
        let mut machine =
            synthetic_machine_with_context(vec![0x00], 0, Z80Registers::default(), context);
        authority.next_generation = Some(99);
        let before_bridge = machine.bridge.snapshot();
        let before_context_generation = machine.context.generation;

        assert_eq!(
            machine.reset_cpu(&mut authority),
            Err(SmsMachineError::Context(
                ContextError::ResetAuthorityGenerationMismatch
            ))
        );
        assert_eq!(machine.bridge.snapshot(), before_bridge);
        assert_eq!(machine.context.generation, before_context_generation);
        assert_eq!(authority.next_generation, Some(99));
    }

    #[test]
    fn structured_sms_hardware_identity_is_immutable_context_state() {
        let mut authority = SmsMachineContextAuthority::new(19).unwrap();
        let profile = unknown_sms_hardware_profile();
        let context = authority
            .next_context_with_sms_hardware_profile(
                ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
                hardware(),
                profile,
            )
            .unwrap();
        assert_eq!(context.sms_hardware_profile(), Some(profile));

        let replacement = authority
            .next_context_with_sms_hardware_profile(
                ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
                hardware(),
                profile,
            )
            .unwrap();
        assert_eq!(
            context.validate_candidate(Some(&replacement)),
            Err(ContextError::ObsoleteGeneration)
        );
    }

    #[test]
    fn structured_unknown_hardware_identity_blocks_io_authorization() {
        let mut authority = SmsMachineContextAuthority::new(23).unwrap();
        let context = authority
            .next_context_with_sms_hardware_profile(
                ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms1", DeviceRevision::Exact(1)).unwrap(),
                unknown_sms_hardware_profile(),
            )
            .unwrap();
        let machine = synthetic_machine_with_context(vec![0], 0, Z80Registers::default(), context);
        assert_eq!(
            machine.resolve_io_write_authorization(
                IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
                PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            ),
            Err(AuthorizationError::Blocked)
        );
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
        machine_context: SmsMachineContext,
    ) -> SmsMachine {
        synthetic_machine_with_context_and_architectural_state(
            rom,
            memory_control,
            registers,
            machine_context,
            Z80ArchitecturalState::synthetic_zeroed(),
        )
    }

    fn synthetic_machine_with_context_and_architectural_state(
        rom: Vec<u8>,
        memory_control: u8,
        registers: Z80Registers,
        machine_context: SmsMachineContext,
        architectural_state: Z80ArchitecturalState,
    ) -> SmsMachine {
        let cartridge = Cartridge::new_linear(rom).unwrap();
        let memory_control = if memory_control == 0 {
            0xAB
        } else {
            memory_control
        };
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(memory_control),
            [0; SYSTEM_RAM_BYTES],
        );
        synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            registers,
            machine_context,
            architectural_state,
        )
    }

    fn synthetic_machine_with_memory(memory: SmsMemory, registers: Z80Registers) -> SmsMachine {
        synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            registers,
            context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        )
    }

    fn synthetic_machine_with_memory_and_context_and_architectural_state(
        memory: SmsMemory,
        registers: Z80Registers,
        machine_context: SmsMachineContext,
        architectural_state: Z80ArchitecturalState,
    ) -> SmsMachine {
        // 1:1 is an explicit synthetic test ratio, not an SMS hardware claim.
        let ratio = ClockRatio::new(1, 1).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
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

        SmsMachine::new_with_architectural_state(
            machine_context,
            clock,
            registers,
            architectural_state,
            memory,
            vdp,
            psg,
        )
    }

    #[test]
    fn static_rgb_frame_rendering_propagates_unresolved_vdp_without_mutation() {
        let machine = synthetic_machine_with(vec![0], 0, Z80Registers::default());
        let vdp_before = machine.vdp().snapshot();
        let time_before = machine.current_time();
        let scroll = [0; sun_sms_vdp::VDP_MODE4_STATIC_FRAME_LINES];

        let result = machine.render_mode4_static_frame_rgb8(&scroll);

        assert_eq!(
            result,
            Err(VdpRenderError::BlockUnresolved(
                sun_sms_vdp::VdpRenderBlockReason::Mode4NotEnabled,
            ))
        );
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.current_time(), time_before);
    }

    #[test]
    fn static_rgb_frame_rendering_returns_pixels_without_advancing_machine_time() {
        let mut machine = synthetic_machine_with(vec![0], 0, Z80Registers::default());
        let mut vdp_state = machine.vdp().snapshot();
        vdp_state.registers[0] = 0x06;
        vdp_state.registers[1] = 0x40;
        vdp_state.registers[2] = 0xFF;
        vdp_state.registers[3] = 0xFF;
        vdp_state.registers[4] = 0x07;
        vdp_state.vram[0x3800] = 0;
        vdp_state.vram[0x3801] = 0;
        vdp_state.vram[0] = 0x80;
        vdp_state.cram[1] = 0x03;
        machine.vdp.restore(vdp_state).unwrap();

        let vdp_before = machine.vdp().snapshot();
        let time_before = machine.current_time();
        let scroll = [0; sun_sms_vdp::VDP_MODE4_STATIC_FRAME_LINES];

        let frame = machine.render_mode4_static_frame_rgb8(&scroll).unwrap();

        assert_eq!(
            frame.scanlines().len(),
            sun_sms_vdp::VDP_MODE4_STATIC_FRAME_LINES
        );
        assert_eq!(
            frame.scanline(0).unwrap().pixels[0],
            sun_sms_vdp::Sms1RgbColor {
                red: 255,
                green: 0,
                blue: 0,
            }
        );
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.current_time(), time_before);
    }

    fn context_with_exact_test_device() -> SmsMachineContext {
        // Exact(1) and the structured field values below are synthetic test
        // identities only; none identifies a physical 315-5124 silicon revision.
        let mut context = SmsMachineContext::new(
            ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms1", DeviceRevision::Exact(1)).unwrap(),
            7,
            3,
        )
        .unwrap();
        context.sms_hardware_profile = Some(test_sms_hardware_profile("test-vdp"));
        context
    }

    fn fixture_authorization(
        selector: IoCommitAuthorizationSelector,
        owner_id: u64,
        generation: u64,
    ) -> IoCommitAuthorization {
        IoCommitAuthorization::test_fixture(
            selector,
            TestEvidence {
                digest: [
                    0x6c, 0x7d, 0x2c, 0x6f, 0xac, 0xd0, 0xbc, 0xe9, 0xc0, 0xc7, 0x77, 0xca,
                    0xab, 0xd5, 0x88, 0x57, 0xf7, 0xd3, 0xad, 0x7f, 0x64, 0xc3, 0x0f, 0xfb,
                    0x90, 0x41, 0x31, 0xf9, 0xc7, 0xa3, 0x9d, 0x66,
                ],
                class: DeviceEvidenceClass::Observation,
                source_locator:
                    "SUN-V2/docs/temporal-core/R4_N02_SOFTWARE_COMPATIBILITY_DISPOSITION_20261214.md",
                source_revision: "R4-N02; Gearsystem 3.9.27; Mesen2 2.1.1; ares v148",
                observation_scenario:
                    Some("N02 SMS1 Tone-0 volume-latch/DATA 12T; exact byte and port fixture"),
            },
            IoCommitRuntimeIdentity::new(owner_id, generation).unwrap(),
        )
        .unwrap()
    }

    fn n02_test_authorization(
        context: &SmsMachineContext,
        operation: &'static str,
        port: u16,
        owner_id: u64,
    ) -> IoCommitAuthorization {
        n02_test_authorization_for_runtime(context, operation, port, owner_id, context.generation())
    }

    fn n02_test_authorization_for_runtime(
        context: &SmsMachineContext,
        operation: &'static str,
        port: u16,
        owner_id: u64,
        generation: u64,
    ) -> IoCommitAuthorization {
        let hardware_profile = context.sms_hardware_profile().unwrap();
        let requirements = HardwareIdentityRequirements::new([true; 9]);
        let selector = IoCommitAuthorizationSelector::new(
            context.profile(),
            SoftwareDeviceModelIdentity::new(
                context.device_model().id(),
                context.device_model().revision(),
                context.device_model().contract_revision(),
            )
            .unwrap(),
            context.hardware(),
            IoOperationId::new(operation).unwrap(),
            PortMatch::new(port, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(hardware_profile, requirements);
        fixture_authorization(selector, owner_id, generation)
    }

    fn synthetic_machine() -> SmsMachine {
        synthetic_machine_with(vec![0x00], 0, Z80Registers::default())
    }

    #[test]
    fn empty_sms_cartridge_slot_is_sampled_as_open_bus_ff_by_the_z80() {
        let memory = SmsMemory::with_bios_and_cartridge(
            None,
            None,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let mut machine = synthetic_machine_with_memory(
            memory,
            Z80Registers {
                sp: 0xD000,
                ..Z80Registers::default()
            },
        );

        let opcode = run_fixture_instruction(&mut machine);

        assert_eq!(opcode, 0xFF);
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0038);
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
            Z80Action::IoWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::IoRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::InterruptAcknowledge(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };
        machine
            .step_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                wait_input,
            )
            .unwrap()
    }

    fn run_fixture_instruction(machine: &mut SmsMachine) -> u8 {
        machine.begin_instruction().unwrap();
        loop {
            match fixture_step_supported(machine) {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                    return opcode;
                }
                other => panic!("fixture instruction did not complete: {other:?}"),
            }
        }
    }

    #[test]
    fn profile_mode_records_real_machine_regions() {
        let mut machine = synthetic_machine_with(vec![0x00], 0, Z80Registers::default());
        machine.set_profile_mode(ProfileMode::Profile);
        let report = machine
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(4_000)),
                4,
                |action| match action {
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
                    Z80Action::IoRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    Z80Action::InterruptAcknowledge(pins) if pins.wait_sample => {
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: false,
                        })
                    }
                    _ => None,
                },
            )
            .unwrap();
        assert_eq!(report.instructions_completed, 1);

        let profile = machine.profile_snapshot();
        assert!(profile.metric(ProfileMetric::Chronos).samples > 0);
        assert!(profile.metric(ProfileMetric::Chronos).work_units > 0);
        assert!(profile.metric(ProfileMetric::Z80).samples > 0);
        assert!(profile.metric(ProfileMetric::Z80).work_units > 0);
        assert!(profile.metric(ProfileMetric::BusMemory).samples > 0);
        assert!(profile.metric(ProfileMetric::BusMemory).work_units > 0);
        assert!(profile.metric(ProfileMetric::Psg).samples > 0);
        assert!(profile.metric(ProfileMetric::Psg).work_units > 0);
        assert_eq!(machine.performance_counters().z80_instructions_completed, 1);
    }

    #[test]
    fn deep_profile_counts_instruction_families_without_changing_machine_state() {
        let rom = vec![0x00, 0xCB, 0x00];
        let mut normal = synthetic_machine_with(rom.clone(), 0, Z80Registers::default());
        let mut deep = synthetic_machine_with(rom, 0, Z80Registers::default());
        deep.set_profile_mode(ProfileMode::Deep);

        for _ in 0..2 {
            assert_eq!(
                run_fixture_instruction(&mut normal),
                run_fixture_instruction(&mut deep)
            );
        }

        let normal_snapshot = normal.snapshot().expect("normal machine snapshot");
        let deep_snapshot = deep.snapshot().expect("deep-profile machine snapshot");
        assert_eq!(format!("{normal_snapshot:?}"), format!("{deep_snapshot:?}"));
        assert_eq!(
            normal.performance_counters().z80_instructions_completed,
            deep.performance_counters().z80_instructions_completed
        );
        assert_eq!(deep.performance_counters().instruction_family_counts[0], 1);
        assert_eq!(deep.performance_counters().instruction_family_counts[1], 1);
        assert_eq!(deep.profile_mode(), ProfileMode::Deep);
    }

    #[test]
    fn cpu_reset_clears_transient_deep_prefix_tracking() {
        let (mut authority, machine_context) = sms1_reset_authority_context();
        let mut machine =
            synthetic_machine_with_context(vec![0], 0, Z80Registers::default(), machine_context);
        machine.set_profile_mode(ProfileMode::Deep);
        machine.deep_prefix_state = 3;

        machine.reset_cpu(&mut authority).unwrap();

        assert_eq!(machine.deep_prefix_state, 0);
        assert_eq!(machine.profile_mode(), ProfileMode::Deep);
    }

    fn run_authorized_psg_out(
        machine: &mut SmsMachine,
        authorization: IoCommitAuthorization,
        expected_port: u16,
        expected_data: u8,
        expected_opcode: u8,
        expected_volume: u8,
    ) -> (MachineTime, u64) {
        machine
            .set_test_io_commit_authorization(authorization)
            .unwrap();
        let start = machine.current_time();
        let start_pc = machine.bridge().cpu().registers().pc;
        let before_psg = machine.psg().snapshot();
        assert_eq!(machine.memory().read(start_pc), BusRead::Driven(0xED));
        machine.begin_instruction().unwrap();

        for phase in 0..4 {
            let outcome = fixture_step_supported(machine);
            assert!(
                matches!(
                    outcome,
                    MachineStepOutcome::TStateCompleted {
                        action: Z80Action::M1(_),
                        ..
                    }
                ),
                "first ED M1 phase {phase}, start PC {start_pc:04X}, current PC {:04X}, outcome {outcome:?}",
                machine.bridge().cpu().registers().pc
            );
        }
        let sun_z80_core::Z80ExecutionSnapshot::M1(prefix_state) =
            machine.bridge().cpu().snapshot().execution
        else {
            panic!("ED prefix must leave a second M1 fetch pending");
        };
        assert_eq!(prefix_state.prefix, sun_z80_core::M1Prefix::Ed);
        assert_eq!(prefix_state.address, start_pc.wrapping_add(1));

        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::M1(_),
                    ..
                }
            ));
        }

        let Z80Action::IoWrite(io_t1) = machine.bridge().cpu().next_action().unwrap() else {
            panic!(
                "ED {expected_opcode:02X} must start an I/O write after two M1 cycles; PC={:04X}, next={:?}",
                machine.bridge().cpu().registers().pc,
                machine.bridge().cpu().next_action()
            );
        };
        assert_eq!(io_t1.phase, sun_z80_core::IoCyclePhase::T1);
        assert_eq!(io_t1.port_address, expected_port);
        assert_eq!(io_t1.data, expected_data);
        let transaction_id = io_t1.transaction_id;

        for expected_phase in [
            sun_z80_core::IoCyclePhase::T1,
            sun_z80_core::IoCyclePhase::T2,
            sun_z80_core::IoCyclePhase::TwAutomatic,
        ] {
            let Z80Action::IoWrite(pins) = machine.bridge().cpu().next_action().unwrap() else {
                panic!("expected I/O write phase {expected_phase:?}");
            };
            assert_eq!(pins.phase, expected_phase);
            assert_eq!(pins.transaction_id, transaction_id);
            assert_eq!(pins.port_address, expected_port);
            assert_eq!(pins.data, expected_data);
            assert!(matches!(
                fixture_step_supported(machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::IoWrite(_),
                    ..
                }
            ));
            assert_eq!(machine.psg().snapshot(), before_psg);
        }

        let Z80Action::IoWrite(io_t3) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected I/O write T3");
        };
        assert_eq!(io_t3.phase, sun_z80_core::IoCyclePhase::T3);
        assert_eq!(io_t3.transaction_id, transaction_id);
        assert!(io_t3.device_commit_pending);
        assert_eq!(io_t3.port_address, expected_port);
        assert_eq!(io_t3.data, expected_data);
        assert!(matches!(
            fixture_step_supported(machine),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(_),
                ..
            }
        ));
        assert_eq!(machine.psg().attenuation()[0], expected_volume);
        assert_eq!(machine.psg().latched_register(), 1);
        assert_eq!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: expected_opcode
            }
        );
        assert_eq!(
            machine.acknowledge_instruction_boundary(),
            Ok(expected_opcode)
        );

        assert_eq!(
            machine.current_time().checked_duration_since(start),
            Some(12)
        );
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert_eq!(terminal.commit_effect_id(0), Some(transaction_id + 1));
        assert_eq!(
            terminal
                .descriptor()
                .effect_reversibility(EffectKind::Commit, 0),
            Some(EffectReversibility::Unknown)
        );
        (start, transaction_id)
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
    fn context_authority_allocates_monotonic_non_reused_generations() {
        let mut authority = SmsMachineContextAuthority::new(0x51).unwrap();
        let profile = ProfileIdentity::new("sms1-japan", 1, 1).unwrap();
        let device = DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap();
        let first = authority.next_context(profile, device, hardware()).unwrap();
        let second = authority.next_context(profile, device, hardware()).unwrap();

        assert_eq!(authority.z80_owner(), 0x51);
        assert_eq!(first.z80_owner(), 0x51);
        assert_eq!(second.z80_owner(), 0x51);
        assert_eq!(first.generation(), 1);
        assert_eq!(second.generation(), 2);
    }

    #[test]
    fn context_authority_rejects_zero_owner() {
        assert_eq!(
            SmsMachineContextAuthority::new(0).err(),
            Some(ContextError::ZeroZ80Owner)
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
    fn sega_mapper_reads_fixed_region_and_all_rom_slots_through_chronos() {
        const ROM_BANK_BYTES: usize = 0x4000;
        const ROM_BANK_COUNT: usize = 16;
        const PROGRAM_ADDRESS: usize = 0x0100;

        for (address, expected) in [
            (0x03FF_u16, 0x40_u8),
            (0x0400, 0x45),
            (0x4000, 0x47),
            (0x8000, 0x49),
        ] {
            let mut rom = vec![0; ROM_BANK_BYTES * ROM_BANK_COUNT];
            let (banks, _) = rom.as_mut_slice().as_chunks_mut::<ROM_BANK_BYTES>();
            for (bank, bytes) in banks.iter_mut().enumerate() {
                bytes.fill(0x40 + u8::try_from(bank).unwrap());
            }
            let [address_low, address_high] = address.to_le_bytes();
            rom[PROGRAM_ADDRESS..PROGRAM_ADDRESS + 3].copy_from_slice(&[
                0x3A,
                address_low,
                address_high,
            ]);

            let cartridge = Cartridge::new_sega(rom, [5, 7, 9], 0).unwrap();
            assert_eq!(cartridge.sega_bank(0), Some(5));
            assert_eq!(cartridge.sega_bank(1), Some(7));
            assert_eq!(cartridge.sega_bank(2), Some(9));

            let memory = SmsMemory::new(
                cartridge,
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
            );
            let mut machine = synthetic_machine_with_memory(
                memory,
                Z80Registers {
                    pc: PROGRAM_ADDRESS as u16,
                    ..Z80Registers::default()
                },
            );

            assert_eq!(run_fixture_instruction(&mut machine), 0x3A);
            assert_eq!(
                machine.bridge().cpu().registers().a,
                expected,
                "unexpected ROM byte at {address:04X}",
            );
            assert_eq!(
                machine.memory().read(address),
                BusRead::Driven(expected),
                "memory map disagreed at {address:04X}",
            );
            assert_eq!(machine.bridge().cpu().registers().pc, 0x0103);
            assert_eq!(machine.current_time(), MachineTime::from_ticks(13));
            assert!(!machine.bridge().adapter().has_pending_transaction());
        }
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
    fn selected_empty_card_slot_executes_open_bus_ff_through_z80() {
        let registers = Z80Registers {
            sp: 0xD000,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with(vec![0x00], 0x40, registers);

        assert_eq!(run_fixture_instruction(&mut machine), 0xFF);
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0038);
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
    fn jp_nn_reads_little_endian_target_through_chronos_in_ten_tstates() {
        let initial_flags = 0xA5;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            vec![0xC3, 0x34, 0x12],
            0,
            Z80Registers {
                pc: 0,
                a: 0x5A,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        machine.begin_instruction().unwrap();

        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::M1(_),
                    ..
                }
            ));
        }
        let Z80Action::MemoryRead(low_t1) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected JP nn low-byte read");
        };
        assert_eq!(low_t1.address, 1);
        let low_id = low_t1.transaction_id;
        for _ in 0..3 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::MemoryRead(_),
                    ..
                }
            ));
        }

        let Z80Action::MemoryRead(high_t1) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected JP nn high-byte read");
        };
        assert_eq!(high_t1.address, 2);
        assert_eq!(high_t1.transaction_id, low_id + 1);
        for _ in 0..3 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::MemoryRead(_),
                    ..
                }
            ));
        }

        assert_eq!(machine.current_time(), MachineTime::from_ticks(10));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x1234);
        assert_eq!(machine.bridge().cpu().registers().r, 1);
        assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0xC3 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xC3));
        let adapter = machine.bridge().adapter().snapshot();
        assert_eq!(adapter.pending_key, None);
        assert_eq!(adapter.terminal_through, Some(2));
    }

    #[test]
    fn jr_e_runs_three_m_cycles_and_twelve_tstates_through_chronos() {
        let initial_flags = 0xA5;
        for (displacement, expected_target) in [(0x03, 0x0005), (0xFE, 0x0000)] {
            let mut machine = synthetic_machine_with_context_and_architectural_state(
                vec![0x18, displacement],
                0,
                Z80Registers {
                    pc: 0,
                    r: 0x80,
                    ..Z80Registers::default()
                },
                context(),
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            machine.begin_instruction().unwrap();

            for _ in 0..12 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }

            assert_eq!(machine.current_time(), MachineTime::from_ticks(12));
            assert_eq!(machine.bridge().cpu().registers().pc, expected_target);
            assert_eq!(machine.bridge().cpu().registers().r, 0x81);
            assert_eq!(
                machine.bridge().cpu().architectural_state().f,
                initial_flags
            );
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::InstructionBoundary { opcode: 0x18 }
            );
            assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x18));
            let adapter = machine.bridge().adapter().snapshot();
            assert_eq!(adapter.pending_key, None);
            assert_eq!(adapter.terminal_through, Some(1));
        }
    }

    #[test]
    fn jr_cc_all_conditions_run_taken_and_not_taken_through_chronos() {
        let cases = [
            (0x20, 0x40, false), // NZ
            (0x28, 0x40, true),  // Z
            (0x30, 0x01, false), // NC
            (0x38, 0x01, true),  // C
        ];

        for (opcode, condition_mask, set_means_taken) in cases {
            for taken in [false, true] {
                let initial_flags = (0xA5 & !condition_mask)
                    | if taken == set_means_taken {
                        condition_mask
                    } else {
                        0
                    };
                let mut machine = synthetic_machine_with_context_and_architectural_state(
                    vec![opcode, 0xFE],
                    0,
                    Z80Registers {
                        pc: 0,
                        r: 0x80,
                        a: 0x5A,
                        ..Z80Registers::default()
                    },
                    context(),
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                machine.begin_instruction().unwrap();

                let expected_tstates = if taken { 12 } else { 7 };
                for _ in 0..expected_tstates {
                    assert!(
                        matches!(
                            fixture_step_supported(&mut machine),
                            MachineStepOutcome::TStateCompleted { .. }
                        ),
                        "opcode={opcode:#04X}, taken={taken}"
                    );
                }

                assert_eq!(
                    machine.current_time(),
                    MachineTime::from_ticks(expected_tstates)
                );
                assert_eq!(
                    machine.bridge().cpu().registers().pc,
                    if taken { 0x0000 } else { 0x0002 },
                    "opcode={opcode:#04X}, taken={taken}"
                );
                assert_eq!(machine.bridge().cpu().registers().r, 0x81);
                assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
                assert_eq!(
                    machine.bridge().cpu().architectural_state().f,
                    initial_flags
                );
                assert_eq!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::InstructionBoundary { opcode }
                );
                assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                let adapter = machine.bridge().adapter().snapshot();
                assert_eq!(adapter.pending_key, None);
                assert_eq!(adapter.terminal_through, Some(1));
            }
        }
    }

    #[test]
    fn djnz_taken_and_not_taken_paths_run_through_chronos() {
        for original_b in [0x00_u8, 0x01, 0x02, 0xFF] {
            for displacement in [0xFE_u8, 0x02] {
                let initial_flags = 0xA5;
                let initial_c = 0x34;
                let mut machine = synthetic_machine_with_context_and_architectural_state(
                    vec![0x10, displacement],
                    0,
                    Z80Registers {
                        pc: 0,
                        r: 0x80,
                        a: 0x5A,
                        bc: (u16::from(original_b) << 8) | u16::from(initial_c),
                        de: 0x1234,
                        hl: 0xBEEF,
                        sp: 0xD000,
                        ..Z80Registers::default()
                    },
                    context(),
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                machine.begin_instruction().unwrap();

                let decremented_b = original_b.wrapping_sub(1);
                let taken = decremented_b != 0;
                let expected_tstates = if taken { 13 } else { 8 };
                let sequential_pc = 2_u16;
                let expected_pc = if taken {
                    sequential_pc.wrapping_add((displacement as i8) as i16 as u16)
                } else {
                    sequential_pc
                };
                for _ in 0..expected_tstates {
                    assert!(
                        matches!(
                            fixture_step_supported(&mut machine),
                            MachineStepOutcome::TStateCompleted { .. }
                        ),
                        "B={original_b:#04X}, displacement={displacement:#04X}"
                    );
                }

                assert_eq!(
                    machine.current_time(),
                    MachineTime::from_ticks(expected_tstates)
                );
                let registers = machine.bridge().cpu().registers();
                assert_eq!(registers.pc, expected_pc);
                assert_eq!(registers.bc >> 8, u16::from(decremented_b));
                assert_eq!(registers.bc as u8, initial_c);
                assert_eq!(registers.r, 0x81);
                assert_eq!(registers.a, 0x5A);
                assert_eq!(registers.de, 0x1234);
                assert_eq!(registers.hl, 0xBEEF);
                assert_eq!(registers.sp, 0xD000);
                assert_eq!(
                    machine.bridge().cpu().architectural_state().f,
                    initial_flags
                );
                assert_eq!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::InstructionBoundary { opcode: 0x10 }
                );
                assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x10));
                let adapter = machine.bridge().adapter().snapshot();
                assert_eq!(adapter.pending_key, None);
                assert_eq!(adapter.terminal_through, Some(1));
            }
        }
    }

    #[test]
    fn djnz_m2_wait_resumes_without_repeating_counter_or_pc_commit() {
        let initial_flags = 0xA5;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            vec![0x10, 0xFC],
            0,
            Z80Registers {
                pc: 0,
                r: 0x80,
                bc: 0x0207,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        machine.begin_instruction().unwrap();

        for _ in 0..6 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.bridge().cpu().registers().bc >> 8, 1);
        assert_eq!(machine.bridge().cpu().registers().pc, 2);

        assert!(matches!(
            machine.step_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: true,
                }),
            ),
            Ok(MachineStepOutcome::TStateCompleted {
                action: Z80Action::MemoryRead(_),
                ..
            })
        ));
        assert_eq!(machine.bridge().cpu().registers().bc >> 8, 1);
        assert_eq!(machine.bridge().cpu().registers().pc, 2);

        assert!(matches!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::MemoryRead(_),
                ..
            }
        ));
        assert_eq!(machine.bridge().cpu().registers().bc >> 8, 1);
        assert_eq!(machine.bridge().cpu().registers().pc, 2);

        for _ in 0..6 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }

        assert_eq!(machine.current_time(), MachineTime::from_ticks(14));
        assert_eq!(machine.bridge().cpu().registers().pc, 0xFFFE);
        assert_eq!(machine.bridge().cpu().registers().bc >> 8, 1);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0x10 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x10));
        let adapter = machine.bridge().adapter().snapshot();
        assert_eq!(adapter.pending_key, None);
        assert_eq!(adapter.terminal_through, Some(1));
    }

    #[test]
    fn push_pop_register_pairs_round_trip_through_sms_system_ram_and_chronos() {
        let mut rom = vec![0; 0x2000];
        rom[0] = 0xC5; // PUSH BC
        rom[1] = 0xD1; // POP DE
        let initial_flags = 0xA5;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            rom,
            0,
            Z80Registers {
                pc: 0,
                r: 0x80,
                a: 0x5A,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        machine.begin_instruction().unwrap();
        for _ in 0..11 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.current_time(), MachineTime::from_ticks(11));
        assert_eq!(machine.bridge().cpu().registers().pc, 1);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xCFFE);
        assert_eq!(machine.bridge().cpu().registers().bc, 0x1234);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0xC5 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xC5));

        machine.begin_instruction().unwrap();
        for _ in 0..10 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.current_time(), MachineTime::from_ticks(21));
        assert_eq!(machine.bridge().cpu().registers().pc, 2);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xD000);
        assert_eq!(machine.bridge().cpu().registers().bc, 0x1234);
        assert_eq!(machine.bridge().cpu().registers().de, 0x1234);
        assert_eq!(machine.bridge().cpu().registers().hl, 0x9ABC);
        assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
        assert_eq!(machine.bridge().cpu().registers().r, 0x82);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0xD1 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xD1));

        let adapter = machine.bridge().adapter().snapshot();
        assert_eq!(adapter.pending_key, None);
        assert_eq!(adapter.terminal_through, Some(5));
    }

    #[test]
    fn call_ret_round_trip_uses_sms_system_ram_stack_through_chronos() {
        let mut rom = vec![0; 0x2000];
        rom[0] = 0xCD;
        rom[1] = 0x34;
        rom[2] = 0x12;
        rom[0x1234] = 0xC9;
        let initial_flags = 0xA5;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            rom,
            0,
            Z80Registers {
                pc: 0,
                r: 0x80,
                a: 0x5A,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        machine.begin_instruction().unwrap();
        for _ in 0..17 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.current_time(), MachineTime::from_ticks(17));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x1234);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xCFFE);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0xCD }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xCD));

        machine.begin_instruction().unwrap();
        for _ in 0..10 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.current_time(), MachineTime::from_ticks(27));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0003);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xD000);
        assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
        assert_eq!(machine.bridge().cpu().registers().bc, 0x1234);
        assert_eq!(machine.bridge().cpu().registers().de, 0x5678);
        assert_eq!(machine.bridge().cpu().registers().hl, 0x9ABC);
        assert_eq!(machine.bridge().cpu().registers().r, 0x82);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::InstructionBoundary { opcode: 0xC9 }
        );
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xC9));

        let adapter = machine.bridge().adapter().snapshot();
        assert_eq!(adapter.pending_key, None);
        assert_eq!(adapter.terminal_through, Some(7));
    }

    #[test]
    fn call_keeps_committed_high_stack_write_when_low_target_is_unresolved() {
        let mut rom = vec![0; 0x2000];
        rom[0x0100] = 0xCD;
        rom[0x0101] = 0x34;
        rom[0x0102] = 0x12;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            rom,
            0,
            Z80Registers {
                pc: 0x0100,
                r: 0x80,
                sp: 0xC001,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        );
        machine.begin_instruction().unwrap();

        for _ in 0..14 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }

        let before_block = machine.current_time();
        assert_eq!(before_block, MachineTime::from_ticks(14));
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x01));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0103);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xBFFF);
        let adapter_before = machine.bridge().adapter().snapshot();
        assert_eq!(adapter_before.pending_key, None);
        assert_eq!(adapter_before.terminal_through, Some(3));
        let terminal_before = adapter_before.terminal.unwrap();
        assert!(terminal_before.is_committed(0));
        assert_eq!(terminal_before.commit_effect_id(0), Some(4));
        assert_eq!(
            terminal_before
                .descriptor()
                .effect_reversibility(EffectKind::Commit, 0),
            Some(EffectReversibility::Unknown)
        );

        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::MemoryWriteTargetUnresolved,
            }
        );

        assert_eq!(machine.current_time(), before_block);
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x01));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0103);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xBFFF);
        assert!(matches!(
            machine.bridge().cpu().next_action(),
            Ok(Z80Action::MemoryWrite(pins))
                if pins.phase == MemoryWritePhase::T1
                    && pins.address == 0xBFFF
                    && pins.data == 0x03
        ));
        let adapter_after = machine.bridge().adapter().snapshot();
        assert_eq!(adapter_after.pending_key, None);
        assert_eq!(adapter_after.terminal_through, Some(3));
        assert_eq!(adapter_after.terminal.unwrap().commit_effect_id(0), Some(4));
    }

    #[test]
    fn jp_hl_completes_one_m1_through_chronos_without_operand_bus_cycle() {
        let initial_flags = 0xD7;
        for target in [0x0000, 0x1234, 0xFFFF] {
            let mut machine = synthetic_machine_with_context_and_architectural_state(
                vec![0xE9],
                0,
                Z80Registers {
                    pc: 0,
                    hl: target,
                    r: 0x80,
                    ..Z80Registers::default()
                },
                context(),
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            machine.begin_instruction().unwrap();

            for _ in 0..4 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }

            assert_eq!(machine.current_time(), MachineTime::from_ticks(4));
            assert_eq!(machine.bridge().cpu().registers().pc, target);
            assert_eq!(machine.bridge().cpu().registers().hl, target);
            assert_eq!(machine.bridge().cpu().registers().r, 0x81);
            assert_eq!(
                machine.bridge().cpu().architectural_state().f,
                initial_flags
            );
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::InstructionBoundary { opcode: 0xE9 }
            );
            assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xE9));
            let adapter = machine.bridge().adapter().snapshot();
            assert_eq!(adapter.pending_key, None);
            assert_eq!(adapter.terminal_through, Some(0));
        }
    }

    #[test]
    fn jp_cc_nn_all_conditions_run_taken_and_not_taken_through_chronos() {
        let cases = [
            (0xC2, 0x40, false), // NZ
            (0xCA, 0x40, true),  // Z
            (0xD2, 0x01, false), // NC
            (0xDA, 0x01, true),  // C
            (0xE2, 0x04, false), // PO
            (0xEA, 0x04, true),  // PE
            (0xF2, 0x80, false), // P
            (0xFA, 0x80, true),  // M
        ];

        for (opcode, condition_mask, set_means_taken) in cases {
            for taken in [false, true] {
                let initial_flags = (0xA5 & !condition_mask)
                    | if taken == set_means_taken {
                        condition_mask
                    } else {
                        0
                    };
                let mut machine = synthetic_machine_with_context_and_architectural_state(
                    vec![opcode, 0x34, 0x12],
                    0,
                    Z80Registers {
                        pc: 0,
                        ..Z80Registers::default()
                    },
                    context(),
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                machine.begin_instruction().unwrap();

                for _ in 0..10 {
                    assert!(
                        matches!(
                            fixture_step_supported(&mut machine),
                            MachineStepOutcome::TStateCompleted { .. }
                        ),
                        "opcode={opcode:#04X}, taken={taken}"
                    );
                }

                assert_eq!(machine.current_time(), MachineTime::from_ticks(10));
                assert_eq!(
                    machine.bridge().cpu().registers().pc,
                    if taken { 0x1234 } else { 0x0003 },
                    "opcode={opcode:#04X}, taken={taken}"
                );
                assert_eq!(
                    machine.bridge().cpu().architectural_state().f,
                    initial_flags
                );
                assert_eq!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::InstructionBoundary { opcode }
                );
                assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                let adapter = machine.bridge().adapter().snapshot();
                assert_eq!(adapter.pending_key, None);
                assert_eq!(adapter.terminal_through, Some(2));
            }
        }
    }

    #[test]
    fn add_hl_register_pairs_advance_chronos_without_opening_bus_transactions() {
        let cases = [
            (
                0x09,
                Z80Registers {
                    hl: 0x0FFF,
                    bc: 0x0001,
                    ..Z80Registers::default()
                },
                0x1000,
                0xFF,
                0xFC,
            ),
            (
                0x19,
                Z80Registers {
                    hl: 0xFFFF,
                    de: 0x0001,
                    ..Z80Registers::default()
                },
                0x0000,
                0xFF,
                0xFD,
            ),
            (
                0x29,
                Z80Registers {
                    hl: 0x8000,
                    ..Z80Registers::default()
                },
                0x0000,
                0xFF,
                0xED,
            ),
            (
                0x39,
                Z80Registers {
                    hl: 0x1234,
                    sp: 0x0100,
                    ..Z80Registers::default()
                },
                0x1334,
                0x13,
                0x00,
            ),
        ];

        for (opcode, registers, expected_hl, initial_flags, expected_flags) in cases {
            let mut machine = synthetic_machine_with_context_and_architectural_state(
                vec![opcode],
                0,
                registers,
                context(),
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            machine.begin_instruction().unwrap();

            for _ in 0..4 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            assert_eq!(machine.bridge().adapter().snapshot().pending_key, None);
            let terminal_before_internal = machine.bridge().adapter().snapshot().terminal_through;
            for phase in [
                sun_z80_core::InternalTStatePhase::T5,
                sun_z80_core::InternalTStatePhase::T6,
                sun_z80_core::InternalTStatePhase::T7,
                sun_z80_core::InternalTStatePhase::T8,
                sun_z80_core::InternalTStatePhase::T9,
                sun_z80_core::InternalTStatePhase::T10,
                sun_z80_core::InternalTStatePhase::T11,
            ] {
                assert_eq!(
                    machine.bridge().cpu().next_action().unwrap(),
                    Z80Action::InternalTState { opcode, phase }
                );
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted {
                        action: Z80Action::InternalTState {
                            opcode: action_opcode,
                            phase: action_phase
                        },
                        ..
                    } if action_opcode == opcode && action_phase == phase
                ));
                assert_eq!(machine.bridge().adapter().snapshot().pending_key, None);
                assert_eq!(
                    machine.bridge().adapter().snapshot().terminal_through,
                    terminal_before_internal
                );
            }
            assert_eq!(machine.current_time(), MachineTime::from_ticks(11));
            assert_eq!(machine.bridge().cpu().registers().hl, expected_hl);
            assert_eq!(machine.bridge().cpu().registers().pc, 1);
            assert_eq!(machine.bridge().cpu().registers().r, 1);
            assert_eq!(
                machine.bridge().cpu().architectural_state().f,
                expected_flags
            );
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::InstructionBoundary { opcode }
            );
            assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
        }
    }

    #[test]
    fn inc_dec_register_pairs_advance_chronos_without_opening_bus_transactions() {
        let cases = [
            (
                0x03,
                Z80Registers {
                    bc: 0xFFFF,
                    ..Z80Registers::default()
                },
                0x0000,
            ),
            (
                0x13,
                Z80Registers {
                    de: 0x0000,
                    ..Z80Registers::default()
                },
                0x0001,
            ),
            (
                0x23,
                Z80Registers {
                    hl: 0x8000,
                    ..Z80Registers::default()
                },
                0x8001,
            ),
            (
                0x33,
                Z80Registers {
                    sp: 0x1234,
                    ..Z80Registers::default()
                },
                0x1235,
            ),
            (
                0x0B,
                Z80Registers {
                    bc: 0x0000,
                    ..Z80Registers::default()
                },
                0xFFFF,
            ),
            (
                0x1B,
                Z80Registers {
                    de: 0x0100,
                    ..Z80Registers::default()
                },
                0x00FF,
            ),
            (
                0x2B,
                Z80Registers {
                    hl: 0x0001,
                    ..Z80Registers::default()
                },
                0x0000,
            ),
            (
                0x3B,
                Z80Registers {
                    sp: 0x0000,
                    ..Z80Registers::default()
                },
                0xFFFF,
            ),
        ];

        for (opcode, registers, expected) in cases {
            let mut machine = synthetic_machine_with_context_and_architectural_state(
                vec![opcode],
                0,
                registers,
                context(),
                Z80ArchitecturalState {
                    f: 0xD7,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            machine.begin_instruction().unwrap();

            for _ in 0..4 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            assert_eq!(machine.bridge().adapter().snapshot().pending_key, None);
            let terminal_before_internal = machine.bridge().adapter().snapshot().terminal_through;
            assert_eq!(
                machine.bridge().cpu().next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode,
                    phase: sun_z80_core::InternalTStatePhase::T5,
                }
            );

            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::InternalTState {
                        phase: sun_z80_core::InternalTStatePhase::T5,
                        ..
                    },
                    ..
                }
            ));
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::InternalTState {
                        phase: sun_z80_core::InternalTStatePhase::T6,
                        ..
                    },
                    ..
                }
            ));
            assert_eq!(machine.bridge().adapter().snapshot().pending_key, None);
            assert_eq!(
                machine.bridge().adapter().snapshot().terminal_through,
                terminal_before_internal
            );
            assert_eq!(machine.current_time(), MachineTime::from_ticks(6));
            assert_eq!(machine.bridge().cpu().registers().pc, 1);
            assert_eq!(machine.bridge().cpu().registers().r, 1);
            assert_eq!(machine.bridge().cpu().architectural_state().f, 0xD7);

            let actual = match opcode {
                0x03 | 0x0B => machine.bridge().cpu().registers().bc,
                0x13 | 0x1B => machine.bridge().cpu().registers().de,
                0x23 | 0x2B => machine.bridge().cpu().registers().hl,
                0x33 | 0x3B => machine.bridge().cpu().registers().sp,
                _ => unreachable!(),
            };
            assert_eq!(actual, expected, "opcode {opcode:02X}");
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::InstructionBoundary { opcode }
            );
            assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
        }
    }

    #[test]
    fn inc_dec_hl_commit_through_the_existing_system_ram_write_receipt() {
        for (opcode, initial_flags, expected_data, expected_flags) in
            [(0x34, 0x29, 0x01, 0x29), (0x35, 0x28, 0xFF, 0xBA)]
        {
            let registers = Z80Registers {
                hl: 0xC000,
                ..Z80Registers::default()
            };
            let mut machine = synthetic_machine_with_context_and_architectural_state(
                vec![opcode],
                0,
                registers,
                context(),
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            machine.begin_instruction().unwrap();

            for _ in 0..4 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            let read_id = match machine.bridge().cpu().next_action().unwrap() {
                Z80Action::MemoryRead(pins) if pins.phase == sun_z80_core::MemoryReadPhase::T1 => {
                    pins.transaction_id
                }
                other => panic!("expected INC/DEC (HL) read T1, got {other:?}"),
            };

            for _ in 0..4 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            assert_eq!(
                machine.bridge().cpu().architectural_state().f,
                expected_flags
            );
            let write_id = match machine.bridge().cpu().next_action().unwrap() {
                Z80Action::MemoryWrite(pins) if pins.phase == MemoryWritePhase::T1 => {
                    pins.transaction_id
                }
                other => panic!("expected INC/DEC (HL) write T1, got {other:?}"),
            };
            assert_eq!(write_id, read_id + 1);
            assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0));

            for _ in 0..3 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::InstructionBoundary { opcode }
            );
            assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
            assert_eq!(
                machine.memory().read(0xC000),
                BusRead::Driven(expected_data)
            );
            assert_eq!(machine.current_time(), MachineTime::from_ticks(11));

            let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
            assert!(terminal.is_committed(0));
            assert_eq!(terminal.commit_effect_id(0), Some(write_id + 1));
        }
    }

    #[test]
    fn dd_cb_00_46_effective_read_keeps_bus_transaction_pending_until_t4() {
        let mut machine =
            software_mapper_machine(&[0xDD, 0xCB, 0x00, 0x46], Z80Registers::default(), 0xAB);
        machine.begin_instruction().unwrap();

        loop {
            let action = machine.bridge().cpu().next_action().unwrap();
            match action {
                Z80Action::MemoryRead(pins)
                    if pins.address == 0 && pins.phase == sun_z80_core::MemoryReadPhase::T3 =>
                {
                    assert!(
                        !pins.transaction_complete,
                        "indexed-CB effective read must remain pending after its T3 sample"
                    );
                    assert!(machine.bridge().adapter().has_pending_transaction());
                    let transaction_id = pins.transaction_id;

                    assert!(matches!(
                        fixture_step_supported(&mut machine),
                        MachineStepOutcome::TStateCompleted {
                            action: Z80Action::MemoryRead(_),
                            ..
                        }
                    ));

                    let Z80Action::MemoryRead(t4) = machine.bridge().cpu().next_action().unwrap()
                    else {
                        panic!("indexed-CB effective read must continue with T4");
                    };
                    assert_eq!(t4.transaction_id, transaction_id);
                    assert_eq!(t4.address, 0);
                    assert_eq!(t4.phase, sun_z80_core::MemoryReadPhase::T4);
                    assert!(t4.transaction_complete);
                    assert!(machine.bridge().adapter().has_pending_transaction());

                    assert!(matches!(
                        fixture_step_supported(&mut machine),
                        MachineStepOutcome::TStateCompleted {
                            action: Z80Action::MemoryRead(_),
                            ..
                        }
                    ));
                    assert!(!machine.bridge().adapter().has_pending_transaction());
                    break;
                }
                _ => {
                    assert!(matches!(
                        fixture_step_supported(&mut machine),
                        MachineStepOutcome::TStateCompleted { .. }
                    ));
                }
            }
        }

        loop {
            match fixture_step_supported(&mut machine) {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    // Indexed-CB boundaries report the final opcode byte, not DD/FD.
                    assert_eq!(opcode, 0x46);
                    assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                    break;
                }
                other => panic!("DD CB 00 46 did not complete: {other:?}"),
            }
        }

        assert_eq!(machine.bridge().cpu().registers().pc, 4);
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn sms1_runtime_commits_slot_two_sram_write_and_reads_it_back() {
        let program = [
            0x3E, 0x08, // LD A,$08
            0x32, 0xFC, 0xFF, // LD ($FFFC),A: select slot-2 SRAM
            0x3E, 0x5A, // LD A,$5A
            0x32, 0x00, 0x80, // LD ($8000),A
            0x3A, 0x00, 0x80, // LD A,($8000)
        ];
        let mut machine = software_sram_machine(
            &program,
            Z80Registers::default(),
            0xAB,
            sun_sms_memory::CartridgeSramSize::KiB8,
        );

        for expected_opcode in [0x3E, 0x32, 0x3E, 0x32, 0x3A] {
            assert_eq!(run_fixture_instruction(&mut machine), expected_opcode);
        }

        assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
        assert_eq!(machine.memory().read(0x8000), BusRead::Driven(0x5A));
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x08));
    }

    #[test]
    fn sms1_runtime_commits_external_sram_only_when_system_ram_is_disabled() {
        let program = [
            0x3E, 0x10, // LD A,$10
            0x32, 0xFC, 0xFF, // LD ($FFFC),A: map SRAM at $C000-$FFFF
            0x3E, 0x5A, // LD A,$5A
            0x32, 0x00, 0xC0, // LD ($C000),A
            0x3A, 0x00, 0xC0, // LD A,($C000)
        ];
        let mut machine = software_sram_machine(
            &program,
            Z80Registers::default(),
            0xBB,
            sun_sms_memory::CartridgeSramSize::KiB8,
        );

        for expected_opcode in [0x3E, 0x32, 0x3E, 0x32, 0x3A] {
            assert_eq!(run_fixture_instruction(&mut machine), expected_opcode);
        }

        assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x5A));
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x10));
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
        let mut machine = synthetic_machine_with(vec![0x77], 0xBB, registers);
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
    fn psg_io_write_without_fixture_authorization_blocks_before_t1() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        machine.begin_instruction().unwrap();
        for _ in 0..8 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before_time = machine.current_time();
        let before_psg = machine.psg().snapshot();
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins)
                if pins.phase == sun_z80_core::IoCyclePhase::T1
                    && pins.port_address == 0x9F7F
                    && pins.data == 0x9F
        ));

        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.psg().snapshot(), before_psg);
    }

    #[test]
    fn production_resolver_uses_context_and_remains_fail_closed() {
        let machine = synthetic_machine_with_context(
            vec![0x00],
            0,
            Z80Registers::default(),
            context_with_exact_test_device(),
        );
        let result = machine.resolve_io_write_authorization(
            IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
        );
        assert_eq!(result, Err(AuthorizationError::Blocked));

        let unknown_hardware_machine = synthetic_machine();
        let unknown_result = unknown_hardware_machine.resolve_io_write_authorization(
            IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
        );
        assert_eq!(unknown_result, Err(AuthorizationError::Blocked));
    }

    #[test]
    fn mismatched_psg_fixture_authorization_is_rejected_before_t1() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let authorization = n02_test_authorization(
            machine.context(),
            "sms1.psg.n02.tone0-volume-latch",
            0x9F7F,
            machine.context().z80_owner() + 1,
        );
        assert_eq!(
            machine.set_test_io_commit_authorization(authorization),
            Err(SmsMachineError::IoAuthorizationContextMismatch)
        );
        machine.begin_instruction().unwrap();
        for _ in 0..8 {
            fixture_step_supported(&mut machine);
        }
        let before_time = machine.current_time();
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
    }

    #[test]
    fn unknown_structured_hardware_identity_blocks_psg_fixture_before_t1() {
        let mut authority = SmsMachineContextAuthority::new(23).unwrap();
        let context = authority
            .next_context_with_sms_hardware_profile(
                ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms1", DeviceRevision::Exact(1)).unwrap(),
                unknown_sms_hardware_profile(),
            )
            .unwrap();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let authorization = n02_test_authorization(
            machine.context(),
            "sms1.psg.n02.tone0-volume-latch",
            0x9F7F,
            machine.context().z80_owner(),
        );

        assert_eq!(
            machine.set_test_io_commit_authorization(authorization),
            Err(SmsMachineError::IoAuthorizationContextMismatch)
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn mismatched_psg_fixture_structured_hardware_identity_is_rejected_before_t1() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let model = machine
            .context()
            .device_model()
            .contract_identity()
            .unwrap();
        let alternate_profile = test_sms_hardware_profile("test-vdp-other");
        let selector = IoCommitAuthorizationSelector::new(
            machine.context().profile(),
            model,
            machine.context().hardware(),
            IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(
            alternate_profile,
            HardwareIdentityRequirements::new([true; 9]),
        );
        let authorization = fixture_authorization(
            selector,
            machine.context().z80_owner(),
            machine.context().generation(),
        );

        assert_eq!(
            machine.set_test_io_commit_authorization(authorization),
            Err(SmsMachineError::IoAuthorizationContextMismatch)
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn mismatched_hardware_requirements_are_rejected_for_psg_fixture() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let selector = IoCommitAuthorizationSelector::new(
            machine.context().profile(),
            machine
                .context()
                .device_model()
                .contract_identity()
                .unwrap(),
            machine.context().hardware(),
            IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(
            machine.context().sms_hardware_profile().unwrap(),
            HardwareIdentityRequirements::new([
                true, true, true, true, true, true, true, true, false,
            ]),
        );
        let authorization = fixture_authorization(
            selector,
            machine.context().z80_owner(),
            machine.context().generation(),
        );

        assert_eq!(
            machine.set_test_io_commit_authorization(authorization),
            Err(SmsMachineError::IoAuthorizationContextMismatch)
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn missing_structured_hardware_identity_is_rejected_for_psg_fixture() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let selector = IoCommitAuthorizationSelector::new(
            machine.context().profile(),
            machine
                .context()
                .device_model()
                .contract_identity()
                .unwrap(),
            machine.context().hardware(),
            IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap(),
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        );
        let authorization = fixture_authorization(
            selector,
            machine.context().z80_owner(),
            machine.context().generation(),
        );

        assert_eq!(
            machine.set_test_io_commit_authorization(authorization),
            Err(SmsMachineError::IoAuthorizationContextMismatch)
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn mismatched_psg_fixture_generation_is_rejected_before_t1() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let authorization = n02_test_authorization_for_runtime(
            machine.context(),
            "sms1.psg.n02.tone0-volume-latch",
            0x9F7F,
            machine.context().z80_owner(),
            machine.context().generation() + 1,
        );
        assert_eq!(
            machine.set_test_io_commit_authorization(authorization),
            Err(SmsMachineError::IoAuthorizationContextMismatch)
        );
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn mismatched_psg_fixture_profile_device_and_port_are_rejected() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );

        let model = SoftwareDeviceModelIdentity::new(
            machine.context().device_model().id(),
            machine.context().device_model().revision(),
            machine.context().device_model().contract_revision(),
        )
        .unwrap();
        let hardware_profile = machine.context().sms_hardware_profile().unwrap();
        let requirements = HardwareIdentityRequirements::new([true; 9]);
        let operation = IoOperationId::new("sms1.psg.n02.tone0-volume-latch").unwrap();
        let wrong_profile = IoCommitAuthorizationSelector::new(
            ProfileIdentity::new("sms1-export", 1, 1).unwrap(),
            model,
            machine.context().hardware(),
            operation,
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(hardware_profile, requirements);
        let wrong_model = IoCommitAuthorizationSelector::new(
            machine.context().profile(),
            SoftwareDeviceModelIdentity::new("sms1-other-model", 1, 1).unwrap(),
            machine.context().hardware(),
            operation,
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(hardware_profile, requirements);
        let wrong_device = IoCommitAuthorizationSelector::new(
            machine.context().profile(),
            model,
            DeviceIdentity::new("sms1-other", DeviceRevision::Exact(1)).unwrap(),
            operation,
            PortMatch::new(0x9F7F, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(hardware_profile, requirements);
        let wrong_port = IoCommitAuthorizationSelector::new(
            machine.context().profile(),
            model,
            machine.context().hardware(),
            operation,
            PortMatch::new(0x057F, u16::MAX).unwrap(),
            IoDirection::Write,
        )
        .with_sms_hardware_profile(hardware_profile, requirements);

        for selector in [wrong_profile, wrong_model, wrong_device, wrong_port] {
            let authorization = fixture_authorization(
                selector,
                machine.context().z80_owner(),
                machine.context().generation(),
            );
            assert_eq!(
                machine.set_test_io_commit_authorization(authorization),
                Err(SmsMachineError::IoAuthorizationContextMismatch)
            );
        }
        assert_eq!(machine.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn psg_n02_out_c_r_burst_matches_accepted_six_write_fixture() {
        let cases = [
            (0x41, "sms1.psg.n02.tone0-volume-latch", 0x9F, 15),
            (0x51, "sms1.psg.n02.tone0-volume-data", 0x00, 0),
            (0x59, "sms1.psg.n02.tone0-volume-latch", 0x9F, 15),
            (0x61, "sms1.psg.n02.tone0-volume-data", 0x05, 5),
            (0x69, "sms1.psg.n02.tone0-volume-latch", 0x9F, 15),
            (0x79, "sms1.psg.n02.tone0-volume-data", 0x0A, 10),
        ];

        for low_port in [0x7Eu8, 0x7Fu8] {
            let context = context_with_exact_test_device();
            let port = 0x9F00u16 | u16::from(low_port);
            let program = vec![
                0x01, low_port, 0x9F, // LD BC,$9F7E/$9F7F
                0x11, 0x9F, 0x00, // LD DE,$009F
                0x21, 0x9F, 0x05, // LD HL,$059F
                0x3E, 0x0A, // LD A,$0A
                0xED, 0x41, // OUT (C),B = $9F
                0xED, 0x51, // OUT (C),D = $00
                0xED, 0x59, // OUT (C),E = $9F
                0xED, 0x61, // OUT (C),H = $05
                0xED, 0x69, // OUT (C),L = $9F
                0xED, 0x79, // OUT (C),A = $0A
            ];
            let mut machine =
                synthetic_machine_with_context(program, 0, Z80Registers::default(), context);

            assert_eq!(run_fixture_instruction(&mut machine), 0x01);
            assert_eq!(run_fixture_instruction(&mut machine), 0x11);
            assert_eq!(run_fixture_instruction(&mut machine), 0x21);
            assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
            assert_eq!(machine.bridge().cpu().registers().bc, port);
            assert_eq!(machine.bridge().cpu().registers().de, 0x009F);
            assert_eq!(machine.bridge().cpu().registers().hl, 0x059F);
            assert_eq!(machine.bridge().cpu().registers().a, 0x0A);
            assert_eq!(machine.current_time(), MachineTime::from_ticks(37));

            let mut previous_start = None;
            for (opcode, operation, data, expected_volume) in cases {
                let authorization = n02_test_authorization(
                    machine.context(),
                    operation,
                    port,
                    machine.context().z80_owner(),
                );
                let (start, _transaction_id) = run_authorized_psg_out(
                    &mut machine,
                    authorization,
                    port,
                    data,
                    opcode,
                    expected_volume,
                );
                if let Some(previous) = previous_start {
                    assert_eq!(start.checked_duration_since(previous), Some(12));
                }
                previous_start = Some(start);
            }
            assert_eq!(machine.current_time(), MachineTime::from_ticks(109));
            assert_eq!(machine.psg().attenuation()[0], 10);
        }
    }

    #[test]
    fn psg_n02_fixture_token_is_consumed_after_one_operation() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41, 0xED, 0x51],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let authorization = n02_test_authorization(
            machine.context(),
            "sms1.psg.n02.tone0-volume-latch",
            0x9F7F,
            machine.context().z80_owner(),
        );
        run_authorized_psg_out(&mut machine, authorization, 0x9F7F, 0x9F, 0x41, 15);

        machine.begin_instruction().unwrap();
        for _ in 0..8 {
            fixture_step_supported(&mut machine);
        }
        let before_time = machine.current_time();
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins)
                if pins.phase == sun_z80_core::IoCyclePhase::T1
                    && pins.port_address == 0x9F7F
                    && pins.data == 0x00
        ));
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.psg().latched_register(), 1);
        assert_eq!(machine.psg().attenuation()[0], 15);
    }

    #[test]
    fn psg_n02_data_continuation_requires_volume_latch_and_exact_byte_port() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x61],
            0,
            Z80Registers {
                bc: 0x9F7F,
                hl: 0x059F,
                ..Z80Registers::default()
            },
            context,
        );
        let authorization = n02_test_authorization(
            machine.context(),
            "sms1.psg.n02.tone0-volume-data",
            0x9F7F,
            machine.context().z80_owner(),
        );
        machine
            .set_test_io_commit_authorization(authorization)
            .unwrap();
        machine.begin_instruction().unwrap();
        for _ in 0..8 {
            fixture_step_supported(&mut machine);
        }

        let before_time = machine.current_time();
        let before_psg = machine.psg().snapshot();
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins)
                if pins.phase == sun_z80_core::IoCyclePhase::T1
                    && pins.port_address == 0x9F7F
                    && pins.data == 0x05
        ));
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.psg().snapshot(), before_psg);
    }

    #[test]
    fn read_only_stepper_keeps_psg_io_write_blocked_even_with_fixture_token() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41],
            0,
            Z80Registers {
                bc: 0x9F7F,
                ..Z80Registers::default()
            },
            context,
        );
        let authorization = n02_test_authorization(
            machine.context(),
            "sms1.psg.n02.tone0-volume-latch",
            0x9F7F,
            machine.context().z80_owner(),
        );
        machine
            .set_test_io_commit_authorization(authorization)
            .unwrap();
        machine.begin_instruction().unwrap();
        for _ in 0..8 {
            fixture_step_supported(&mut machine);
        }
        let before_time = machine.current_time();

        assert_eq!(
            machine
                .step_read_only_tstate(AdvanceConstraints::new(MachineTime::from_ticks(100)), None,)
                .unwrap(),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.psg().latched_register(), 0);
    }

    #[test]
    fn io_reads_remain_blocked_before_grant_without_mutating_cpu_or_bus() {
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

        let before_time = machine.current_time();
        let before_cpu = machine.bridge().cpu().snapshot();
        let before_adapter = machine.bridge().adapter().snapshot();
        let before_psg = machine.psg().snapshot();
        let before_vdp_address = machine.vdp().address();
        assert_eq!(before_adapter.pending_key, None);
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoRead(pins)
                if pins.phase == sun_z80_core::IoCyclePhase::T1
                    && pins.port_address == 0x66BE
                    && !pins.data_sample
        ));

        let expected = MachineStepOutcome::BlockUnresolved {
            reason: MachineStepBlockReason::IoReadAuthorizationMissing,
        };
        assert_eq!(fixture_step(&mut machine), expected);
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
        assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
        assert_eq!(machine.psg().snapshot(), before_psg);
        assert_eq!(machine.vdp().address(), before_vdp_address);

        // The writable stepping entry point must enforce the same read fence.
        assert_eq!(
            machine
                .step_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                    None
                )
                .unwrap(),
            expected
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
        assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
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
        assert_eq!(machine.memory().memory_control().port_value(), 0xAB);

        let state = machine.bridge().cpu().architectural_state();
        assert_eq!(state.wz, None);
        assert_eq!(state.q, None);
        assert_eq!(state.q_previous, None);
    }
    #[test]
    fn composition_preserves_explicit_z80_architectural_state() {
        let state = Z80ArchitecturalState {
            f: 0xA5,
            alternate: sun_z80_core::Z80AlternateRegisters {
                a: 0x12,
                f: 0x34,
                bc: 0x5678,
                de: 0x9ABC,
                hl: 0xDEF0,
            },
            ix: 0x1357,
            iy: 0x2468,
            iff1: true,
            iff2: true,
            interrupt_mode: sun_z80_core::Z80InterruptMode::Mode1,
            halted: false,
            ei_delay: true,
            interrupt_lines: sun_z80_core::Z80InterruptLines {
                int_level: true,
                nmi_level: true,
                nmi_edge_pending: true,
            },
            int_accept_pending: false,
            wz: Some(0xBEEF),
            q: Some(0x5A),
            q_previous: Some(0xA5),
        };
        let machine = synthetic_machine_with_context_and_architectural_state(
            vec![0x00],
            0,
            Z80Registers::default(),
            context(),
            state,
        );

        assert_eq!(machine.bridge().cpu().architectural_state(), state);
    }

    #[test]
    fn sms_controller_input_encodes_active_low_port_values() {
        let input = SmsControllerInput {
            player1_up: true,
            player1_button_2: true,
            player2_down: true,
            player2_button_1: true,
            ..SmsControllerInput::default()
        };
        assert_eq!(input.port_dc_value(), 0x5E);
        assert_eq!(input.port_dd_value(), 0xFB);
        assert_eq!(SmsControllerInput::default().port_dc_value(), 0xFF);
        assert_eq!(SmsControllerInput::default().port_dd_value(), 0xFF);
    }

    #[test]
    fn z80_reads_live_controller_inputs_from_sms_io_ports() {
        let mut machine = synthetic_machine_with_context(
            vec![0xDB, 0xDC, 0xDB, 0xDD],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let input = SmsControllerInput {
            player1_up: true,
            player1_button_2: true,
            player2_down: true,
            player2_button_1: true,
            ..SmsControllerInput::default()
        };
        machine.set_controller_input(input);

        machine.begin_instruction().unwrap();
        let first_opcode = loop {
            match fixture_step_supported(&mut machine) {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => break opcode,
                other => panic!("IN A,($DC) did not complete: {other:?}"),
            }
        };
        assert_eq!(first_opcode, 0xDB);
        machine.acknowledge_instruction_boundary().unwrap();
        assert_eq!(machine.bridge().cpu().registers().a, 0x5E);

        machine.begin_instruction().unwrap();
        let second_opcode = loop {
            match fixture_step_supported(&mut machine) {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => break opcode,
                other => panic!("IN A,($DD) did not complete: {other:?}"),
            }
        };
        assert_eq!(second_opcode, 0xDB);
        machine.acknowledge_instruction_boundary().unwrap();
        assert_eq!(machine.bridge().cpu().registers().a, 0xFB);
    }

    #[test]
    fn pending_nmi_entry_and_retn_run_through_sms_chronos() {
        let mut rom = vec![0; 0x2000];
        rom[0x0066..0x0068].copy_from_slice(&[0xED, 0x45]); // NMI handler: RETN.

        let architectural_state = Z80ArchitecturalState {
            f: 0xA5,
            iff1: true,
            iff2: true,
            interrupt_lines: sun_z80_core::Z80InterruptLines {
                int_level: false,
                nmi_level: true,
                nmi_edge_pending: true,
            },
            ..Z80ArchitecturalState::synthetic_zeroed()
        };
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            rom,
            0,
            Z80Registers {
                pc: 0x1234,
                sp: 0xD000,
                r: 0x80,
                ..Z80Registers::default()
            },
            context(),
            architectural_state,
        );
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();

        // The pending edge is explicit fixture state. This does not model or
        // authorize host/Pause/VDP line publication into the machine.
        machine.begin_instruction().unwrap();
        let mut nmi_tstates = 0;
        loop {
            let next = match machine.bridge().cpu().next_action() {
                Ok(action) => action,
                Err(sun_z80_core::Z80Error::NoInstructionActive) => {
                    assert_eq!(machine.bridge().cpu().registers().pc, 0x0066);
                    break;
                }
                Err(error) => panic!("unexpected Z80 state during NMI entry: {error:?}"),
            };
            assert!(
                !matches!(next, Z80Action::InstructionBoundary { .. }),
                "NMI entry must reach its vector without a normal instruction boundary"
            );
            match fixture_step_supported(&mut machine) {
                MachineStepOutcome::TStateCompleted { action, .. } => {
                    assert_eq!(action, next);
                    nmi_tstates += 1;
                }
                other => panic!("NMI entry did not complete through CHRONOS: {other:?}"),
            }
        }

        assert_eq!(nmi_tstates, 11);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(11));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0066);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xCFFE);
        assert_eq!(machine.bridge().cpu().registers().r, 0x81);
        assert_eq!(machine.bridge().cpu().architectural_state().f, 0xA5);
        assert!(!machine.bridge().cpu().architectural_state().iff1);
        assert!(machine.bridge().cpu().architectural_state().iff2);
        assert!(
            !machine
                .bridge()
                .cpu()
                .architectural_state()
                .interrupt_lines
                .nmi_edge_pending
        );
        assert_eq!(
            machine.memory().read(0xCFFE),
            sun_sms_memory::BusRead::Driven(0x34)
        );
        assert_eq!(
            machine.memory().read(0xCFFF),
            sun_sms_memory::BusRead::Driven(0x12)
        );

        // NMI entry returns the CPU to Ready at the vector; start the handler fetch.
        machine.begin_instruction().unwrap();
        let mut retn_tstates = 0;
        let handler_opcode = loop {
            match fixture_step_supported(&mut machine) {
                MachineStepOutcome::TStateCompleted { .. } => retn_tstates += 1,
                MachineStepOutcome::InstructionBoundary { opcode } => break opcode,
                other => panic!("RETN handler did not complete through CHRONOS: {other:?}"),
            }
        };
        assert_eq!(handler_opcode, 0x45);
        assert_eq!(retn_tstates, 14);
        assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0x45));
        assert_eq!(machine.current_time(), MachineTime::from_ticks(25));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x1234);
        assert_eq!(machine.bridge().cpu().registers().sp, 0xD000);
        assert_eq!(machine.bridge().cpu().registers().r, 0x83);
        assert_eq!(machine.bridge().cpu().architectural_state().f, 0xA5);
        assert!(machine.bridge().cpu().architectural_state().iff1);
        assert!(machine.bridge().cpu().architectural_state().iff2);
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
    }

    #[test]
    fn high_level_drivers_resume_handler_fetch_after_nmi_entry() {
        fn machine() -> SmsMachine {
            let mut rom = vec![0; 0x2000];
            rom[0x0066..0x0068].copy_from_slice(&[0xED, 0x45]);
            let architectural_state = Z80ArchitecturalState {
                iff1: true,
                iff2: true,
                interrupt_lines: sun_z80_core::Z80InterruptLines {
                    int_level: false,
                    nmi_level: true,
                    nmi_edge_pending: true,
                },
                ..Z80ArchitecturalState::synthetic_zeroed()
            };
            synthetic_machine_with_context_and_architectural_state(
                rom,
                0,
                Z80Registers {
                    pc: 0x1234,
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                context(),
                architectural_state,
            )
        }

        let wait_sample = WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        };
        let mut instruction_driver = machine();
        instruction_driver.begin_instruction().unwrap();
        let mut wait_samples = std::iter::repeat(wait_sample);
        assert_eq!(
            instruction_driver
                .step_instruction(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    &mut wait_samples,
                )
                .unwrap(),
            MachineInstructionOutcome::Completed { opcode: 0x45 }
        );
        assert_eq!(
            instruction_driver.current_time(),
            MachineTime::from_ticks(25)
        );
        assert_eq!(instruction_driver.bridge().cpu().registers().pc, 0x1234);
        assert_eq!(instruction_driver.bridge().cpu().registers().sp, 0xD000);
        assert!(instruction_driver.bridge().cpu().architectural_state().iff1);
        assert!(instruction_driver.bridge().cpu().architectural_state().iff2);

        let mut cpu_driver = machine();
        let report = cpu_driver
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                25,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(wait_sample),
                    Z80Action::MemoryRead(pins) if pins.wait_sample => Some(wait_sample),
                    Z80Action::MemoryWrite(pins) if pins.wait_sample => Some(wait_sample),
                    _ => None,
                },
            )
            .unwrap();
        assert_eq!(report.tstates_completed, 25);
        assert_eq!(report.instructions_completed, 1);
        assert_eq!(report.end_time, MachineTime::from_ticks(25));
        assert_eq!(
            report.stop_reason,
            SmsCpuRunStopReason::TStateBudgetExhausted {
                at: MachineTime::from_ticks(25),
            }
        );
        assert_eq!(report.active_instruction_id, None);
        assert_eq!(cpu_driver.bridge().cpu().registers().pc, 0x1234);
        assert_eq!(cpu_driver.bridge().cpu().registers().sp, 0xD000);
        assert!(cpu_driver.bridge().cpu().architectural_state().iff1);
        assert!(cpu_driver.bridge().cpu().architectural_state().iff2);
    }

    #[test]
    fn cpu_run_loop_executes_supported_program_and_is_chunk_invariant() {
        fn diagnostic_rom() -> Vec<u8> {
            let mut rom = vec![0; 0x2000];
            rom[0x0000..0x0003].copy_from_slice(&[0xCD, 0x10, 0x00]); // CALL 0010
            rom[0x0003..0x0005].copy_from_slice(&[0x18, 0xFE]); // JR -2
            rom[0x0010..0x0012].copy_from_slice(&[0x77, 0xC9]); // LD (HL),A; RET
            rom
        }

        fn machine() -> SmsMachine {
            synthetic_machine_with(
                diagnostic_rom(),
                0,
                Z80Registers {
                    a: 0xA5,
                    hl: 0xC000,
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
            )
        }

        let mut single = machine();
        let mut chunked = machine();
        let single_vdp = single.vdp().snapshot();
        let single_psg = single.psg().snapshot();
        let wait_fixture = |_: Z80Action| {
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        };

        let single_report = single
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(64)),
                128,
                wait_fixture,
            )
            .unwrap();

        let first_chunk = chunked
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(32)),
                128,
                wait_fixture,
            )
            .unwrap();
        let second_chunk = chunked
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(64)),
                128,
                wait_fixture,
            )
            .unwrap();

        assert_eq!(single_report.start_time, MachineTime::ZERO);
        assert_eq!(single_report.end_time, MachineTime::from_ticks(64));
        assert_eq!(single_report.tstates_completed, 64);
        assert!(single_report.instructions_completed >= 5);
        assert!(matches!(
            single_report.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(64)
        ));

        assert_eq!(first_chunk.end_time, MachineTime::from_ticks(32));
        assert_eq!(second_chunk.end_time, MachineTime::from_ticks(64));
        assert_eq!(
            first_chunk.tstates_completed + second_chunk.tstates_completed,
            single_report.tstates_completed
        );
        assert_eq!(
            first_chunk.instructions_completed + second_chunk.instructions_completed,
            single_report.instructions_completed
        );

        assert_eq!(
            single.bridge().cpu().snapshot(),
            chunked.bridge().cpu().snapshot()
        );
        assert_eq!(
            single.bridge().adapter().snapshot(),
            chunked.bridge().adapter().snapshot()
        );
        assert_eq!(single.current_time(), chunked.current_time());
        for address in [0xC000, 0xCFFE, 0xCFFF] {
            assert_eq!(
                single.memory().read(address),
                chunked.memory().read(address)
            );
        }
        assert_eq!(single.memory().read(0xC000), BusRead::Driven(0xA5));
        assert_eq!(single.memory().read(0xCFFE), BusRead::Driven(0x03));
        assert_eq!(single.memory().read(0xCFFF), BusRead::Driven(0x00));
        assert_eq!(single.bridge().cpu().registers().sp, 0xD000);

        // The CPU-only runner must not silently advance device clocks.
        assert_eq!(single.vdp().snapshot(), single_vdp);
        assert_eq!(single.psg().snapshot(), single_psg);
        assert_eq!(single.vdp().snapshot(), chunked.vdp().snapshot());
        assert_eq!(single.psg().snapshot(), chunked.psg().snapshot());
    }

    #[test]
    fn cpu_run_loop_preserves_block_unresolved_for_production_io() {
        let mut rom = vec![0; 0x2000];
        rom[0x0000..0x0002].copy_from_slice(&[0xED, 0x41]); // OUT (C),B
        let mut machine = synthetic_machine_with(
            rom,
            0,
            Z80Registers {
                a: 0x90,
                bc: 0x9F7E,
                sp: 0xD000,
                ..Z80Registers::default()
            },
        );
        let before_vdp = machine.vdp().snapshot();
        let before_psg = machine.psg().snapshot();

        let report = machine
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                64,
                |action| match action {
                    Z80Action::M1(_) => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 8);
        assert_eq!(report.instructions_completed, 0);
        assert_eq!(report.end_time, MachineTime::from_ticks(8));
        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing
            }
        ));
        assert!(report.active_instruction_id.is_some());
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins)
                if pins.port_address == 0x9F7E && pins.data == 0x9F
        ));
        assert_eq!(machine.vdp().snapshot(), before_vdp);
        assert_eq!(machine.psg().snapshot(), before_psg);
    }

    #[test]
    fn cpu_run_loop_preserves_wait_sample_when_horizon_stops_at_m1_t2() {
        use std::cell::Cell;

        let rom = vec![0x00; 0x2000];
        let mut machine = synthetic_machine_with(rom, 0, Z80Registers::default());
        let supplied = Cell::new(0usize);
        let wait_sample_provider = |_: Z80Action| {
            let index = supplied.get();
            supplied.set(index + 1);
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        };

        let first = machine
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(1)),
                64,
                wait_sample_provider,
            )
            .unwrap();
        assert!(matches!(
            first.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(1)
        ));
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T2 && pins.wait_sample
        ));
        assert_eq!(supplied.get(), 1);
        assert_eq!(
            machine.pending_wait_sample,
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        );

        // Resume through the pending sample: the callback must not be invoked
        // again for the same M1 T2 observation.
        let second = machine
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(2)),
                64,
                wait_sample_provider,
            )
            .unwrap();
        assert!(matches!(
            second.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(2)
        ));
        assert_eq!(supplied.get(), 1);
        assert_eq!(machine.pending_wait_sample, None);

        // The next instruction obtains a fresh observation, exactly once.
        let third = machine
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(5)),
                64,
                wait_sample_provider,
            )
            .unwrap();
        assert!(matches!(
            third.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(5)
        ));
        assert_eq!(supplied.get(), 2);
        assert_eq!(
            machine.pending_wait_sample,
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        );
    }

    #[test]
    fn synthetic_program_executes_multiple_instructions_through_machine_driver() {
        let program = vec![
            0x3E, 0x42, // LD A,42
            0x21, 0x00, 0xC0, // LD HL,C000
            0x77, // LD (HL),A
            0x7E, // LD A,(HL)
        ];
        let mut machine = synthetic_machine_with(program, 0, Z80Registers::default());
        let mut waits = std::iter::repeat(WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        });

        for opcode in [0x3E, 0x21, 0x77, 0x7E] {
            machine.begin_instruction().unwrap();
            assert_eq!(
                machine.step_instruction(
                    AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                    &mut waits,
                ),
                Ok(MachineInstructionOutcome::Completed { opcode })
            );
        }

        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x42));
        assert_eq!(machine.bridge().cpu().registers().a, 0x42);
        assert_eq!(machine.bridge().cpu().registers().hl, 0xC000);
        assert_eq!(machine.bridge().cpu().registers().pc, 7);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(31));
    }

    #[test]
    fn instruction_driver_resumes_after_temporal_horizon_without_restarting() {
        let mut machine = synthetic_machine_with(vec![0x3E, 0x42], 0, Z80Registers::default());
        let mut waits = std::iter::repeat(WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        });
        machine.begin_instruction().unwrap();

        assert_eq!(
            machine.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(3)),
                &mut waits,
            ),
            Ok(MachineInstructionOutcome::Stopped(
                MachineStepOutcome::StoppedAtHorizon {
                    at: MachineTime::from_ticks(3),
                }
            ))
        );
        assert_eq!(machine.current_time(), MachineTime::from_ticks(3));

        assert_eq!(
            machine.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(7)),
                &mut waits,
            ),
            Ok(MachineInstructionOutcome::Completed { opcode: 0x3E })
        );
        assert_eq!(machine.bridge().cpu().registers().a, 0x42);
        assert_eq!(machine.bridge().cpu().registers().pc, 2);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(7));
    }

    #[test]
    fn instruction_driver_preserves_wait_sample_when_horizon_stops_at_m1_t2() {
        use std::cell::Cell;

        let mut machine = synthetic_machine_with(vec![0x00, 0x00], 0, Z80Registers::default());
        let supplied = Cell::new(0usize);
        let mut waits = std::iter::from_fn(|| {
            let index = supplied.get();
            supplied.set(index + 1);
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        });

        machine.begin_instruction().unwrap();
        assert_eq!(
            machine.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(1)),
                &mut waits,
            ),
            Ok(MachineInstructionOutcome::Stopped(
                MachineStepOutcome::StoppedAtHorizon {
                    at: MachineTime::from_ticks(1),
                }
            ))
        );
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T2 && pins.wait_sample
        ));
        assert_eq!(supplied.get(), 1);
        assert_eq!(
            machine.pending_wait_sample,
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        );

        // Resume the same instruction: the already supplied sample must be
        // used for the pending M1 T2 grant, not replaced by the next iterator item.
        assert_eq!(
            machine.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(10)),
                &mut waits,
            ),
            Ok(MachineInstructionOutcome::Completed { opcode: 0x00 })
        );
        assert_eq!(supplied.get(), 1);
        assert_eq!(machine.pending_wait_sample, None);

        // The following instruction receives the next observation exactly once.
        machine.begin_instruction().unwrap();
        assert_eq!(
            machine.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(20)),
                &mut waits,
            ),
            Ok(MachineInstructionOutcome::Completed { opcode: 0x00 })
        );
        assert_eq!(supplied.get(), 2);
    }

    #[test]
    fn instruction_and_cpu_run_drivers_share_resumable_machine_state() {
        use std::cell::Cell;

        let mut machine = synthetic_machine_with(vec![0x00; 0x2000], 0, Z80Registers::default());
        machine.begin_instruction().unwrap();

        let supplied = Cell::new(0usize);
        let mut waits = std::iter::from_fn(|| {
            supplied.set(supplied.get() + 1);
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        });

        let first = machine
            .step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(1)),
                &mut waits,
            )
            .unwrap();
        assert!(matches!(
            first,
            MachineInstructionOutcome::Stopped(MachineStepOutcome::StoppedAtHorizon { at })
                if at == MachineTime::from_ticks(1)
        ));
        assert_eq!(supplied.get(), 1);
        assert!(machine.active_instruction_id.is_some());

        // Switch drivers while the same M1 T2 WAIT sample is pending.
        let second = machine
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(2)),
                64,
                |_| {
                    supplied.set(supplied.get() + 1);
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        assert_eq!(second.tstates_completed, 1);
        assert_eq!(second.instructions_completed, 0);
        assert_eq!(second.end_time, MachineTime::from_ticks(2));
        assert_eq!(supplied.get(), 1);
        assert_eq!(machine.pending_wait_sample, None);
        assert!(machine.active_instruction_id.is_some());

        // Switch back: the instruction continues and is acknowledged once.
        assert_eq!(
            machine.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(4)),
                &mut waits,
            ),
            Ok(MachineInstructionOutcome::Completed { opcode: 0x00 })
        );
        assert_eq!(machine.current_time(), MachineTime::from_ticks(4));
        assert_eq!(supplied.get(), 1);
        assert_eq!(machine.active_instruction_id, None);
    }

    #[test]
    fn swl_06_stack_wait_resumes_without_repeating_transaction_or_sp_commit() {
        let make_machine = || {
            let mut rom = vec![0; 0x2000];
            rom[0] = 0xC5; // PUSH BC
            rom[1] = 0xD1; // POP DE
            synthetic_machine_with_context_and_architectural_state(
                rom,
                0,
                Z80Registers {
                    pc: 0,
                    r: 0x80,
                    bc: 0x1234,
                    de: 0x5678,
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                context(),
                Z80ArchitecturalState {
                    f: 0xA5,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            )
        };

        let mut uninterrupted = make_machine();
        assert_eq!(run_fixture_instruction(&mut uninterrupted), 0xC5);
        assert_eq!(run_fixture_instruction(&mut uninterrupted), 0xD1);
        assert_eq!(uninterrupted.current_time(), MachineTime::from_ticks(21));

        let mut waited = make_machine();
        for (opcode, wait_on_write) in [(0xC5, true), (0xD1, false)] {
            waited.begin_instruction().unwrap();
            let mut target_transaction_id = None;
            let mut wait_asserted = false;
            let mut wait_released = false;

            loop {
                let action = waited.bridge().cpu().next_action().unwrap();
                let (wait_input, wait_stage) = match action {
                    Z80Action::M1(pins) if pins.wait_sample => (
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: false,
                        }),
                        0,
                    ),
                    Z80Action::MemoryRead(pins) if pins.wait_sample => {
                        if !wait_on_write && pins.address == 0xCFFF {
                            if let Some(transaction_id) = target_transaction_id {
                                assert_eq!(transaction_id, pins.transaction_id);
                                if !wait_released {
                                    wait_released = true;
                                    (
                                        Some(WaitSampleInput {
                                            source: WaitSource::Fixture,
                                            asserted: false,
                                        }),
                                        2,
                                    )
                                } else {
                                    (
                                        Some(WaitSampleInput {
                                            source: WaitSource::Fixture,
                                            asserted: false,
                                        }),
                                        0,
                                    )
                                }
                            } else {
                                target_transaction_id = Some(pins.transaction_id);
                                wait_asserted = true;
                                (
                                    Some(WaitSampleInput {
                                        source: WaitSource::Fixture,
                                        asserted: true,
                                    }),
                                    1,
                                )
                            }
                        } else {
                            (
                                Some(WaitSampleInput {
                                    source: WaitSource::Fixture,
                                    asserted: false,
                                }),
                                0,
                            )
                        }
                    }
                    Z80Action::MemoryWrite(pins) if pins.wait_sample => {
                        if wait_on_write && pins.address == 0xCFFF {
                            if let Some(transaction_id) = target_transaction_id {
                                assert_eq!(transaction_id, pins.transaction_id);
                                if !wait_released {
                                    wait_released = true;
                                    (
                                        Some(WaitSampleInput {
                                            source: WaitSource::Fixture,
                                            asserted: false,
                                        }),
                                        2,
                                    )
                                } else {
                                    (
                                        Some(WaitSampleInput {
                                            source: WaitSource::Fixture,
                                            asserted: false,
                                        }),
                                        0,
                                    )
                                }
                            } else {
                                target_transaction_id = Some(pins.transaction_id);
                                wait_asserted = true;
                                (
                                    Some(WaitSampleInput {
                                        source: WaitSource::Fixture,
                                        asserted: true,
                                    }),
                                    1,
                                )
                            }
                        } else {
                            (
                                Some(WaitSampleInput {
                                    source: WaitSource::Fixture,
                                    asserted: false,
                                }),
                                0,
                            )
                        }
                    }
                    _ => (None, 0),
                };

                let outcome = waited
                    .step_tstate(
                        AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                        wait_input,
                    )
                    .unwrap();

                if wait_stage != 0 {
                    // Both the PUSH high-byte write and POP high-byte read
                    // must retain SP=CFFF throughout the WAIT assertion/release.
                    assert_eq!(waited.bridge().cpu().registers().sp, 0xCFFF);
                }

                match outcome {
                    MachineStepOutcome::TStateCompleted { .. } => {}
                    MachineStepOutcome::InstructionBoundary { opcode: completed } => {
                        assert_eq!(completed, opcode);
                        assert_eq!(waited.acknowledge_instruction_boundary(), Ok(opcode));
                        break;
                    }
                    other => panic!("unexpected SWL-06 outcome: {other:?}"),
                }
            }

            assert!(
                wait_asserted,
                "WAIT was not asserted for opcode {opcode:02X}"
            );
            assert!(
                wait_released,
                "WAIT was not released for opcode {opcode:02X}"
            );
            assert!(target_transaction_id.is_some());
            let expected_sp = if opcode == 0xC5 { 0xCFFE } else { 0xD000 };
            assert_eq!(waited.bridge().cpu().registers().sp, expected_sp);
        }

        assert_eq!(waited.current_time(), MachineTime::from_ticks(23));
        assert_eq!(
            waited.bridge().cpu().registers(),
            uninterrupted.bridge().cpu().registers()
        );
        assert_eq!(
            waited.bridge().cpu().architectural_state(),
            uninterrupted.bridge().cpu().architectural_state()
        );
        let waited_adapter = waited.bridge().adapter().snapshot();
        let uninterrupted_adapter = uninterrupted.bridge().adapter().snapshot();
        assert_eq!(
            waited_adapter.terminal_through,
            uninterrupted_adapter.terminal_through
        );
        let waited_terminal = waited_adapter
            .terminal
            .expect("completed stack read transaction");
        let uninterrupted_terminal = uninterrupted_adapter
            .terminal
            .expect("completed uninterrupted stack read transaction");
        // Compare the terminal transaction through its public snapshot API.
        assert_eq!(
            waited_terminal.descriptor(),
            uninterrupted_terminal.descriptor()
        );
        assert_eq!(waited_terminal.state(), uninterrupted_terminal.state());
        // The completed stack-read sample must be retained identically. The
        // WAIT assertion/release observations are checked by the loop above;
        // they are not exposed as mutable snapshot internals.
        assert_eq!(
            waited_terminal.sampled_value(0),
            uninterrupted_terminal.sampled_value(0)
        );
        assert_eq!(waited.memory().read(0xCFFE), BusRead::Driven(0x34));
        assert_eq!(waited.memory().read(0xCFFF), BusRead::Driven(0x12));
        assert_eq!(
            waited.memory().read(0xCFFE),
            uninterrupted.memory().read(0xCFFE)
        );
        assert_eq!(
            waited.memory().read(0xCFFF),
            uninterrupted.memory().read(0xCFFF)
        );
        assert_eq!(waited.bridge().cpu().registers().de, 0x1234);
        assert_eq!(waited.bridge().cpu().registers().sp, 0xD000);
        assert_eq!(
            waited.bridge().adapter().snapshot().terminal_through,
            Some(5)
        );
        assert_eq!(waited.vdp().snapshot(), uninterrupted.vdp().snapshot());
        assert_eq!(waited.psg().snapshot(), uninterrupted.psg().snapshot());
    }

    #[test]
    fn swl_08_execution_drivers_and_bounded_partitions_are_equivalent() {
        use std::cell::Cell;

        let program = vec![
            0x3E, 0x42, // LD A,42
            0x21, 0x00, 0xC0, // LD HL,C000
            0x77, // LD (HL),A
            0x7E, // LD A,(HL)
        ];
        let make_machine = || synthetic_machine_with(program.clone(), 0, Z80Registers::default());

        let instruction_waits_supplied = Cell::new(0usize);
        let mut instruction_waits = std::iter::repeat_with(|| {
            instruction_waits_supplied.set(instruction_waits_supplied.get() + 1);
            WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }
        });
        let mut instruction_driver = make_machine();
        for opcode in [0x3E, 0x21, 0x77, 0x7E] {
            instruction_driver.begin_instruction().unwrap();
            assert_eq!(
                instruction_driver.step_instruction(
                    AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                    &mut instruction_waits,
                ),
                Ok(MachineInstructionOutcome::Completed { opcode })
            );
        }

        let whole_waits_supplied = Cell::new(0usize);
        let mut cpu_driver = make_machine();
        let whole = cpu_driver
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                31,
                |_| {
                    whole_waits_supplied.set(whole_waits_supplied.get() + 1);
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        assert_eq!(whole.tstates_completed, 31);
        assert_eq!(whole.instructions_completed, 4);
        assert_eq!(whole.end_time, MachineTime::from_ticks(31));

        let partitioned_waits_supplied = Cell::new(0usize);
        let mut partitioned_driver = make_machine();
        let first = partitioned_driver
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(1)),
                64,
                |_| {
                    partitioned_waits_supplied.set(partitioned_waits_supplied.get() + 1);
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        assert_eq!(first.tstates_completed, 1);
        assert_eq!(first.end_time, MachineTime::from_ticks(1));
        assert!(matches!(
            first.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(1)
        ));
        assert_eq!(partitioned_waits_supplied.get(), 1);
        assert_eq!(
            partitioned_driver.pending_wait_sample,
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        );

        let second = partitioned_driver
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(17)),
                64,
                |_| {
                    partitioned_waits_supplied.set(partitioned_waits_supplied.get() + 1);
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        assert_eq!(second.tstates_completed, 16);
        assert_eq!(second.end_time, MachineTime::from_ticks(17));
        assert!(matches!(
            second.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(17)
        ));
        assert_eq!(partitioned_driver.pending_wait_sample, None);

        let third = partitioned_driver
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                14,
                |_| {
                    partitioned_waits_supplied.set(partitioned_waits_supplied.get() + 1);
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        assert_eq!(third.tstates_completed, 14);
        assert_eq!(third.instructions_completed, 2);
        assert_eq!(third.end_time, MachineTime::from_ticks(31));
        assert!(matches!(
            third.stop_reason,
            SmsCpuRunStopReason::TStateBudgetExhausted { at }
                if at == MachineTime::from_ticks(31)
        ));

        assert_eq!(instruction_waits_supplied.get(), whole_waits_supplied.get());
        assert_eq!(
            instruction_waits_supplied.get(),
            partitioned_waits_supplied.get()
        );

        let assert_equivalent = |left: &SmsMachine, right: &SmsMachine| {
            assert_eq!(left.current_time(), right.current_time());
            assert_eq!(
                left.bridge().cpu().snapshot(),
                right.bridge().cpu().snapshot()
            );
            assert_eq!(
                left.bridge().adapter().snapshot(),
                right.bridge().adapter().snapshot()
            );
            assert_eq!(left.memory().read(0xC000), right.memory().read(0xC000));
            assert_eq!(left.vdp().snapshot(), right.vdp().snapshot());
            assert_eq!(left.psg().snapshot(), right.psg().snapshot());
            assert_eq!(left.active_instruction_id, right.active_instruction_id);
            assert_eq!(left.pending_wait_sample, right.pending_wait_sample);
        };

        assert_equivalent(&instruction_driver, &cpu_driver);
        assert_equivalent(&instruction_driver, &partitioned_driver);
        assert_eq!(
            instruction_driver.memory().read(0xC000),
            BusRead::Driven(0x42)
        );
        assert_eq!(instruction_driver.bridge().cpu().registers().a, 0x42);
        assert_eq!(instruction_driver.bridge().cpu().registers().hl, 0xC000);
        assert_eq!(instruction_driver.bridge().cpu().registers().pc, 7);
    }

    #[test]
    fn swl_00_identical_inputs_produce_identical_execution_state() {
        fn diagnostic_rom() -> Vec<u8> {
            let mut rom = vec![0; 0x2000];
            rom[0x0000..0x0003].copy_from_slice(&[0xCD, 0x10, 0x00]); // CALL 0010
            rom[0x0003..0x0005].copy_from_slice(&[0x18, 0xFE]); // JR -2
            rom[0x0010..0x0012].copy_from_slice(&[0x77, 0xC9]); // LD (HL),A; RET
            rom
        }

        fn machine() -> SmsMachine {
            synthetic_machine_with_context_and_architectural_state(
                diagnostic_rom(),
                0,
                Z80Registers {
                    a: 0xA5,
                    hl: 0xC000,
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                context(),
                Z80ArchitecturalState::synthetic_zeroed(),
            )
        }

        let mut first = machine();
        let mut replay = machine();
        let first_vdp_before = first.vdp().snapshot();
        let first_psg_before = first.psg().snapshot();
        let replay_vdp_before = replay.vdp().snapshot();
        let replay_psg_before = replay.psg().snapshot();
        let wait_fixture = |_: Z80Action| {
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        };
        assert_eq!(
            first.bridge().cpu().snapshot(),
            replay.bridge().cpu().snapshot()
        );
        assert_eq!(
            first.bridge().adapter().snapshot(),
            replay.bridge().adapter().snapshot()
        );
        let constraints = AdvanceConstraints::new(MachineTime::from_ticks(64));

        let first_report = first.run_cpu_until(constraints, 128, wait_fixture).unwrap();
        let replay_report = replay
            .run_cpu_until(constraints, 128, wait_fixture)
            .unwrap();

        assert_eq!(first_report, replay_report);
        assert_eq!(first_report.start_time, MachineTime::ZERO);
        assert_eq!(first_report.end_time, MachineTime::from_ticks(64));
        assert_eq!(first_report.tstates_completed, 64);
        assert!(first_report.instructions_completed >= 5);
        assert!(matches!(
            first_report.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(64)
        ));
        assert_eq!(
            first.bridge().cpu().snapshot(),
            replay.bridge().cpu().snapshot()
        );
        assert_eq!(
            first.bridge().adapter().snapshot(),
            replay.bridge().adapter().snapshot()
        );
        assert_eq!(first.current_time(), replay.current_time());
        for address in [0xC000, 0xCFFE, 0xCFFF] {
            assert_eq!(first.memory().read(address), replay.memory().read(address));
        }
        assert_eq!(first.memory().read(0xC000), BusRead::Driven(0xA5));
        assert_eq!(first.memory().read(0xCFFE), BusRead::Driven(0x03));
        assert_eq!(first.memory().read(0xCFFF), BusRead::Driven(0x00));
        assert_eq!(first.vdp().snapshot(), first_vdp_before);
        assert_eq!(first.psg().snapshot(), first_psg_before);
        assert_eq!(replay.vdp().snapshot(), replay_vdp_before);
        assert_eq!(replay.psg().snapshot(), replay_psg_before);
        assert_eq!(first.vdp().snapshot(), replay.vdp().snapshot());
        assert_eq!(first.psg().snapshot(), replay.psg().snapshot());
    }

    #[test]
    fn swl_01_register_and_immediate_data_path_runs_through_chronos() {
        let mut rom = vec![0; 0x2000];
        rom[0x0000..0x0012].copy_from_slice(&[
            0x3E, 0x12, // LD A,12
            0x06, 0x03, // LD B,03
            0x48, // LD C,B
            0x21, 0x00, 0xC1, // LD HL,C100
            0x11, 0x01, 0x00, // LD DE,0001
            0x80, // ADD A,B
            0x91, // SUB C
            0xC6, 0x05, // ADD A,05
            0x04, // INC B
            0x0D, // DEC C
            0x19, // ADD HL,DE
        ]);

        let mut machine = synthetic_machine_with_context_and_architectural_state(
            rom,
            0,
            Z80Registers::default(),
            context(),
            Z80ArchitecturalState {
                f: 0x28,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();
        let wait_fixture = |_: Z80Action| {
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        };

        let report = machine
            .run_cpu_until(
                AdvanceConstraints::new(MachineTime::from_ticks(72)),
                128,
                wait_fixture,
            )
            .unwrap();

        assert_eq!(report.start_time, MachineTime::ZERO);
        assert_eq!(report.end_time, MachineTime::from_ticks(72));
        assert_eq!(report.tstates_completed, 72);
        assert_eq!(report.instructions_completed, 11);
        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::from_ticks(72)
        ));

        let registers = machine.bridge().cpu().registers();
        assert_eq!(registers.a, 0x17);
        assert_eq!(registers.bc, 0x0402);
        assert_eq!(registers.de, 0x0001);
        assert_eq!(registers.hl, 0xC101);
        assert_eq!(registers.pc, 0x0012);
        assert_eq!(registers.r, 11);
        assert_eq!(machine.bridge().cpu().architectural_state().f, 0x28);

        // The workload only reads its instruction stream; it must not write
        // the selected scratch addresses or access production SMS I/O.
        assert_eq!(machine.memory().read(0xC100), BusRead::Driven(0));
        assert_eq!(machine.memory().read(0xC101), BusRead::Driven(0));
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
    }

    #[test]
    fn swl_02_indirect_memory_path_runs_through_chronos() {
        let registers = Z80Registers {
            a: 0x05,
            hl: 0xC000,
            ..Z80Registers::default()
        };
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            vec![0x77, 0x36, 0x07, 0x46, 0x86, 0x34, 0x35],
            0,
            registers,
            context(),
            Z80ArchitecturalState {
                f: 0x28,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();

        for opcode in [0x77, 0x36, 0x46, 0x86, 0x34, 0x35] {
            assert_eq!(run_fixture_instruction(&mut machine), opcode);
        }

        let final_registers = machine.bridge().cpu().registers();
        assert_eq!(final_registers.a, 0x0C);
        assert_eq!(final_registers.bc >> 8, 0x07);
        assert_eq!(final_registers.hl, 0xC000);
        assert_eq!(final_registers.pc, 0x0007);
        assert_eq!(final_registers.r, 6);
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x07));
        assert!(machine.current_time() > MachineTime::ZERO);

        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
    }

    #[test]
    fn swl_04_absolute_control_flow_sequence_runs_through_chronos() {
        let mut rom = vec![0; 0x2000];
        rom[0x0000..0x0003].copy_from_slice(&[0xC3, 0x06, 0x00]); // JP 0006
        rom[0x0006..0x0009].copy_from_slice(&[0xC2, 0x0C, 0x00]); // JP NZ,000C
        rom[0x000C] = 0xE9; // JP (HL)
        rom[0x0010] = 0x00; // NOP at the indirect target

        let initial_flags = 0xA5; // Z clear: JP NZ is taken.
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            rom,
            0,
            Z80Registers {
                pc: 0,
                hl: 0x0010,
                r: 0x80,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();

        assert_eq!(run_fixture_instruction(&mut machine), 0xC3);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(10));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0006);

        assert_eq!(run_fixture_instruction(&mut machine), 0xC2);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(20));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x000C);

        assert_eq!(run_fixture_instruction(&mut machine), 0xE9);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(24));
        assert_eq!(machine.bridge().cpu().registers().pc, 0x0010);

        assert_eq!(run_fixture_instruction(&mut machine), 0x00);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(28));
        let registers = machine.bridge().cpu().registers();
        assert_eq!(registers.pc, 0x0011);
        assert_eq!(registers.hl, 0x0010);
        assert_eq!(registers.r, 0x84);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );

        let adapter = machine.bridge().adapter().snapshot();
        assert_eq!(adapter.pending_key, None);
        // Four M1 fetches plus four immediate-byte reads consume transaction IDs 1..=8.
        assert_eq!(adapter.terminal_through, Some(8));
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
    }

    #[test]
    fn swl_04_jp_cc_waits_at_both_operand_reads_through_chronos() {
        let initial_flags = 0xA5; // Z clear: JP NZ is taken.
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            vec![0xC2, 0x78, 0x56], // JP NZ,5678
            0,
            Z80Registers {
                pc: 0,
                r: 0x80,
                ..Z80Registers::default()
            },
            context(),
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();
        machine.begin_instruction().unwrap();

        let mut read_ids = [None, None];
        let mut wait_asserted_for = None;
        let mut wait_assertions = 0;
        let mut completed = false;

        for _ in 0..32 {
            let action = machine.bridge().cpu().next_action().unwrap();
            let wait_input = match action {
                Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                Z80Action::MemoryRead(pins) => {
                    if read_ids[0].is_none() {
                        read_ids[0] = Some(pins.transaction_id);
                    } else if read_ids[0] != Some(pins.transaction_id) && read_ids[1].is_none() {
                        read_ids[1] = Some(pins.transaction_id);
                    }

                    if pins.wait_sample {
                        if wait_asserted_for == Some(pins.transaction_id) {
                            wait_asserted_for = None;
                            Some(WaitSampleInput {
                                source: WaitSource::Fixture,
                                asserted: false,
                            })
                        } else {
                            wait_asserted_for = Some(pins.transaction_id);
                            wait_assertions += 1;
                            Some(WaitSampleInput {
                                source: WaitSource::Fixture,
                                asserted: true,
                            })
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };

            match machine
                .step_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    wait_input,
                )
                .unwrap()
            {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    assert_eq!(opcode, 0xC2);
                    assert_eq!(machine.acknowledge_instruction_boundary(), Ok(0xC2));
                    completed = true;
                    break;
                }
                other => panic!("JP NZ WAIT integration stopped unexpectedly: {other:?}"),
            }
        }

        assert!(completed, "JP NZ did not reach its instruction boundary");
        assert!(read_ids[0].is_some());
        assert!(read_ids[1].is_some());
        assert_ne!(read_ids[0], read_ids[1]);
        assert_eq!(wait_assertions, 2);
        assert_eq!(wait_asserted_for, None);

        let registers = machine.bridge().cpu().registers();
        assert_eq!(registers.pc, 0x5678);
        assert_eq!(registers.r, 0x81);
        assert_eq!(
            machine.bridge().cpu().architectural_state().f,
            initial_flags
        );
        assert_eq!(machine.current_time(), MachineTime::from_ticks(12));
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
    }

    #[test]
    fn sms_runtime_driver_advances_psg_for_each_completed_z80_tstate() {
        let mut machine = synthetic_machine_with(vec![0x00; 0x2000], 0, Z80Registers::default());
        let initial_psg = machine.psg().snapshot();
        let initial_vdp = machine.vdp().snapshot();

        let report = machine
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(4)),
                4,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 4);
        assert_eq!(report.end_time, MachineTime::from_ticks(4));
        assert_eq!(
            machine.psg().input_divider_phase(),
            (initial_psg.input_divider_phase + 4) % 16
        );
        assert_eq!(machine.vdp().snapshot(), initial_vdp);
    }

    #[test]
    fn sms_runtime_internal_tstate_batches_preserve_cpu_psg_and_horizon_partition() {
        fn machine() -> SmsMachine {
            let mut rom = vec![0; 0x2000];
            rom[0..3].copy_from_slice(&[0x03, 0x18, 0xFD]); // INC BC; JR -3
            synthetic_machine_with(
                rom,
                0,
                Z80Registers {
                    bc: 0x00FF,
                    ..Z80Registers::default()
                },
            )
        }
        let wait = |action| match action {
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

        let mut whole = machine();
        let mut partitioned = machine();
        let whole_report = whole
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(18)),
                18,
                wait,
            )
            .unwrap();
        let first = partitioned
            .run_sms_until(AdvanceConstraints::new(MachineTime::from_ticks(5)), 5, wait)
            .unwrap();
        let second = partitioned
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(18)),
                13,
                wait,
            )
            .unwrap();

        assert_eq!(whole_report.tstates_completed, 18);
        assert_eq!(whole_report.instructions_completed, 2);
        assert_eq!(first.tstates_completed, 5);
        assert_eq!(second.tstates_completed, 13);
        assert_eq!(whole.bridge().cpu().registers().bc, 0x0100);
        assert_eq!(
            whole.bridge().cpu().snapshot(),
            partitioned.bridge().cpu().snapshot()
        );
        assert_eq!(
            whole.bridge().adapter().snapshot(),
            partitioned.bridge().adapter().snapshot()
        );
        assert_eq!(whole.psg().snapshot(), partitioned.psg().snapshot());
        assert_eq!(whole.current_time(), MachineTime::from_ticks(18));
        assert_eq!(whole.current_time(), partitioned.current_time());
    }

    #[test]
    fn sms_runtime_internal_batch_capture_preserves_each_psg_timestamp() {
        fn machine() -> SmsMachine {
            let mut rom = vec![0; 0x2000];
            rom[0..3].copy_from_slice(&[0x03, 0x18, 0xFD]); // INC BC; JR -3
            synthetic_machine_with(rom, 0, Z80Registers::default())
        }
        let wait = |action| match action {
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
        let empty_output = PsgDigitalOutput {
            channel_logic_levels: [false; 4],
            attenuation: [0; 4],
        };
        let placeholder = SmsPsgCaptureSample::psg_only(MachineTime::ZERO, empty_output);
        let mut whole = machine();
        let mut partitioned = machine();
        let mut whole_samples = [placeholder; 1];
        let mut first_samples = [placeholder; 1];
        let mut second_samples = [placeholder; 1];

        let whole_report = whole
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(18)),
                18,
                &mut whole_samples,
                wait,
            )
            .unwrap();
        let first_report = partitioned
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(5)),
                5,
                &mut first_samples,
                wait,
            )
            .unwrap();
        let second_report = partitioned
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(18)),
                13,
                &mut second_samples,
                wait,
            )
            .unwrap();

        assert_eq!(whole_report.samples_written, 1);
        assert_eq!(first_report.samples_written, 0);
        assert_eq!(second_report.samples_written, 1);
        assert_eq!(whole_samples[0].at, MachineTime::from_ticks(16));
        assert_eq!(whole_samples[0], second_samples[0]);
        assert_eq!(
            whole.bridge().cpu().snapshot(),
            partitioned.bridge().cpu().snapshot()
        );
        assert_eq!(whole.psg().snapshot(), partitioned.psg().snapshot());
        assert_eq!(whole.current_time(), partitioned.current_time());
    }

    #[test]
    fn sms_runtime_batch_falls_back_before_uncaptured_psg_edge() {
        let mut rom = vec![0; 0x2000];
        rom[0..3].copy_from_slice(&[0x03, 0x18, 0xFD]); // INC BC; JR -3
        let mut machine = synthetic_machine_with(rom, 0, Z80Registers::default());
        let mut no_capture: [SmsPsgCaptureSample; 0] = [];
        let report = machine
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(18)),
                18,
                &mut no_capture,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(report.samples_written, 0);
        assert_eq!(
            report.run.stop_reason,
            SmsCpuRunStopReason::PsgCaptureBufferFull {
                at: MachineTime::from_ticks(15),
            }
        );
        assert_eq!(report.run.tstates_completed, 15);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(15));
        assert_eq!(machine.psg().input_divider_phase(), 15);
    }

    #[test]
    fn sms_runtime_driver_is_chunk_invariant_for_psg_state() {
        let rom = vec![0x00; 0x2000];
        let mut whole = synthetic_machine_with(rom.clone(), 0, Z80Registers::default());
        let mut chunked = synthetic_machine_with(rom, 0, Z80Registers::default());
        let wait = |action| match action {
            Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };

        let whole_report = whole
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(32)),
                32,
                wait,
            )
            .unwrap();
        let first = chunked
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(16)),
                16,
                wait,
            )
            .unwrap();
        let second = chunked
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(32)),
                16,
                wait,
            )
            .unwrap();

        assert_eq!(whole_report.tstates_completed, 32);
        assert_eq!(first.tstates_completed + second.tstates_completed, 32);
        assert_eq!(
            whole.bridge().cpu().snapshot(),
            chunked.bridge().cpu().snapshot()
        );
        assert_eq!(
            whole.bridge().adapter().snapshot(),
            chunked.bridge().adapter().snapshot()
        );
        assert_eq!(whole.psg().snapshot(), chunked.psg().snapshot());
        assert_eq!(whole.current_time(), chunked.current_time());
    }

    #[test]
    fn sms_runtime_driver_does_not_clock_a_production_io_tstate_that_is_blocked() {
        let mut rom = vec![0; 0x2000];
        rom[0..2].copy_from_slice(&[0xED, 0x41]); // OUT (C),B
        let mut machine = synthetic_machine_with(
            rom,
            0,
            Z80Registers {
                bc: 0x9F7E,
                ..Z80Registers::default()
            },
        );

        let report = machine
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                64,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 8);
        assert_eq!(report.end_time, MachineTime::from_ticks(8));
        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing
            }
        ));
        assert_eq!(machine.psg().input_divider_phase(), 8);
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins)
                if pins.phase == sun_z80_core::IoCyclePhase::T1
                    && pins.port_address == 0x9F7E
        ));
    }

    #[test]
    fn sms_runtime_driver_advances_psg_when_chronos_reaches_an_endpoint_without_cpu_grant() {
        let mut machine = synthetic_machine_with(vec![0x00; 0x2000], 0, Z80Registers::default());
        let before_phase = machine.psg().input_divider_phase();
        let constraints =
            AdvanceConstraints::new(MachineTime::from_ticks(10)).with_deadline(OwnedDeadline {
                identity: TemporalIdentity {
                    owner: 7,
                    id: 1,
                    generation: 3,
                },
                at: MachineTime::from_ticks(1),
            });

        let report = machine.run_sms_until(constraints, 1, |_| None).unwrap();

        assert_eq!(report.tstates_completed, 0);
        assert_eq!(report.end_time, MachineTime::from_ticks(1));
        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::TemporalEndpoint { at, .. }
                if at == MachineTime::from_ticks(1)
        ));
        let phase_after_endpoint = machine.psg().input_divider_phase();
        assert_eq!(phase_after_endpoint, (before_phase + 1) % 16);
        assert_eq!(machine.bridge().clock().total_cycles(), 1);

        // Releasing the endpoint completes the already-reached CPU edge. It
        // must not consume a second PSG input clock at the same timestamp.
        let released = machine
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(10)),
                1,
                |_| None,
            )
            .unwrap();
        assert_eq!(released.tstates_completed, 1);
        assert_eq!(released.end_time, MachineTime::from_ticks(1));
        assert_eq!(machine.bridge().clock().total_cycles(), 1);
        assert_eq!(machine.psg().input_divider_phase(), phase_after_endpoint);
    }

    #[test]
    fn sms_runtime_driver_blocks_unresolved_tone2_clock_before_chronos_grant() {
        let mut machine = synthetic_machine_with(vec![0x00; 0x2000], 0, Z80Registers::default());
        let mut unresolved = machine.psg().snapshot();
        unresolved.noise_control = 0x03;
        unresolved.tone2_noise_clock_policy = Tone2NoiseClockPolicy::BlockUnresolved;
        machine.psg = SmsPsg::new(unresolved).unwrap();
        let before_cpu = machine.bridge().cpu().snapshot();
        let before_psg = machine.psg().snapshot();

        let report = machine
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(8)),
                8,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 0);
        assert_eq!(report.end_time, MachineTime::ZERO);
        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::BlockUnresolved {
                reason: MachineStepBlockReason::PsgClockUnresolved
            }
        ));
        assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
        assert_eq!(machine.psg().snapshot(), before_psg);
    }

    #[test]
    fn sms_runtime_driver_does_not_block_unresolved_tone2_before_next_chronos_edge() {
        let mut machine = synthetic_machine_with(vec![0x00; 0x2000], 0, Z80Registers::default());
        let mut unresolved = machine.psg().snapshot();
        unresolved.noise_control = 0x03;
        unresolved.tone2_noise_clock_policy = Tone2NoiseClockPolicy::BlockUnresolved;
        machine.psg = SmsPsg::new(unresolved).unwrap();
        let before_psg = machine.psg().snapshot();

        let report = machine
            .run_sms_until(AdvanceConstraints::new(MachineTime::ZERO), 1, |_| None)
            .unwrap();

        assert_eq!(report.tstates_completed, 0);
        assert_eq!(report.end_time, MachineTime::ZERO);
        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::SafeHorizonReached { at }
                if at == MachineTime::ZERO
        ));
        assert_eq!(machine.psg().snapshot(), before_psg);
        assert_eq!(machine.bridge().clock().total_cycles(), 0);
    }

    #[test]
    fn sms_psg_clock_tracks_chronos_through_waited_system_ram_write() {
        let mut machine = synthetic_machine_with(
            vec![0x22, 0x00, 0xC0], // LD (C000),HL
            0,
            Z80Registers {
                hl: 0x1234,
                ..Z80Registers::default()
            },
        );
        let initial_phase = machine.psg().input_divider_phase();
        let mut write_wait_asserted = false;
        let mut write_wait_released = false;

        let report = machine
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                17,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    Z80Action::MemoryWrite(pins) if pins.wait_sample && !write_wait_asserted => {
                        write_wait_asserted = true;
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: true,
                        })
                    }
                    Z80Action::MemoryWrite(pins) if pins.wait_sample => {
                        write_wait_released = true;
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: false,
                        })
                    }
                    _ => None,
                },
            )
            .unwrap();

        let elapsed_cycles = machine.bridge().clock().total_cycles();
        assert!(write_wait_asserted);
        assert!(write_wait_released);
        assert_eq!(report.tstates_completed, 17);
        assert_eq!(report.instructions_completed, 1);
        assert_eq!(elapsed_cycles, 17);
        assert_eq!(
            machine.psg().input_divider_phase(),
            ((u128::from(initial_phase) + elapsed_cycles) % 16) as u8
        );
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x34));
        assert_eq!(machine.memory().read(0xC001), BusRead::Driven(0x12));
        assert_eq!(machine.bridge().adapter().snapshot().pending_key, None);
    }

    #[test]
    fn sms_runtime_driver_does_not_clock_psg_when_chronos_withholds_grant() {
        let mut machine = synthetic_machine_with(vec![0x00; 0x2000], 0, Z80Registers::default());
        let before = machine.psg().snapshot();
        let report = machine
            .run_sms_until(AdvanceConstraints::new(MachineTime::ZERO), 1, |_| None)
            .unwrap();

        assert_eq!(report.tstates_completed, 0);
        assert_eq!(report.end_time, MachineTime::ZERO);
        assert_eq!(machine.psg().snapshot(), before);
    }

    #[test]
    fn swl_10_absolute_data_path_runs_through_chronos() {
        // All absolute data targets are inside explicitly enabled SMS system RAM.
        // The 1:1 clock is a synthetic fixture ratio, not an SMS hardware profile.
        let program = vec![
            0x21, 0x34, 0x12, // LD HL,1234
            0x22, 0x00, 0xC0, // LD (C000),HL
            0x2A, 0x00, 0xC0, // LD HL,(C000)
            0x3A, 0x01, 0xC0, // LD A,(C001)
            0x32, 0x02, 0xC0, // LD (C002),A
        ];
        let mut machine = synthetic_machine_with(program, 0, Z80Registers::default());
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();

        for opcode in [0x21, 0x22, 0x2A, 0x3A, 0x32] {
            assert_eq!(run_fixture_instruction(&mut machine), opcode);
        }

        let registers = machine.bridge().cpu().registers();
        assert_eq!(registers.hl, 0x1234);
        assert_eq!(registers.a, 0x12);
        assert_eq!(registers.pc, 0x000F);
        assert_eq!(registers.r, 5);
        assert_eq!(machine.current_time(), MachineTime::from_ticks(68));
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x34));
        assert_eq!(machine.memory().read(0xC001), BusRead::Driven(0x12));
        assert_eq!(machine.memory().read(0xC002), BusRead::Driven(0x12));

        let adapter = machine.bridge().adapter().snapshot();
        assert_eq!(adapter.pending_key, None);
        assert_eq!(adapter.terminal_through, Some(20));
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
    }

    #[test]
    fn swl_10_absolute_word_store_wait_resumes_same_write_once() {
        let make_machine = || {
            synthetic_machine_with(
                vec![0x22, 0x00, 0xC0], // LD (C000),HL
                0,
                Z80Registers {
                    hl: 0x1234,
                    ..Z80Registers::default()
                },
            )
        };

        let mut uninterrupted = make_machine();
        assert_eq!(run_fixture_instruction(&mut uninterrupted), 0x22);
        assert_eq!(uninterrupted.current_time(), MachineTime::from_ticks(16));

        let mut waited = make_machine();
        let vdp_before = waited.vdp().snapshot();
        let psg_before = waited.psg().snapshot();
        waited.begin_instruction().unwrap();

        let mut target_transaction_id = None;
        let mut wait_asserted = false;
        let mut wait_released = false;
        let mut target_commit_boundaries = 0;
        let mut completed = false;

        for _ in 0..64 {
            let action = waited.bridge().cpu().next_action().unwrap();
            let mut asserted_now = false;
            let wait_input = match action {
                Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                Z80Action::MemoryWrite(pins) => {
                    if pins.address == 0xC000 && pins.commit_boundary {
                        target_commit_boundaries += 1;
                    }
                    if !pins.wait_sample {
                        None
                    } else if pins.address != 0xC000 {
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: false,
                        })
                    } else if let Some(transaction_id) = target_transaction_id {
                        assert_eq!(transaction_id, pins.transaction_id);
                        if !wait_released {
                            wait_released = true;
                        }
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: false,
                        })
                    } else {
                        target_transaction_id = Some(pins.transaction_id);
                        wait_asserted = true;
                        asserted_now = true;
                        Some(WaitSampleInput {
                            source: WaitSource::Fixture,
                            asserted: true,
                        })
                    }
                }
                _ => None,
            };

            let outcome = waited
                .step_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                    wait_input,
                )
                .unwrap();

            if asserted_now {
                // WAIT must not commit the low byte before the release/sample path.
                assert_eq!(waited.memory().read(0xC000), BusRead::Driven(0));
            }

            match outcome {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    assert_eq!(opcode, 0x22);
                    assert_eq!(waited.acknowledge_instruction_boundary(), Ok(0x22));
                    completed = true;
                    break;
                }
                other => panic!("absolute HL store stopped unexpectedly: {other:?}"),
            }
        }

        assert!(
            completed,
            "LD (nn),HL did not reach its instruction boundary"
        );
        assert!(wait_asserted);
        assert!(wait_released);
        assert!(target_transaction_id.is_some());
        assert_eq!(target_commit_boundaries, 1);
        assert_eq!(waited.current_time(), MachineTime::from_ticks(17));
        assert_eq!(
            waited.bridge().cpu().registers(),
            uninterrupted.bridge().cpu().registers()
        );
        assert_eq!(
            waited.bridge().cpu().architectural_state(),
            uninterrupted.bridge().cpu().architectural_state()
        );
        assert_eq!(waited.memory().read(0xC000), BusRead::Driven(0x34));
        assert_eq!(waited.memory().read(0xC001), BusRead::Driven(0x12));
        assert_eq!(
            waited.memory().read(0xC000),
            uninterrupted.memory().read(0xC000)
        );
        assert_eq!(
            waited.memory().read(0xC001),
            uninterrupted.memory().read(0xC001)
        );

        let waited_adapter = waited.bridge().adapter().snapshot();
        let uninterrupted_adapter = uninterrupted.bridge().adapter().snapshot();
        assert_eq!(waited_adapter.pending_key, None);
        assert_eq!(
            waited_adapter.terminal_through,
            uninterrupted_adapter.terminal_through
        );
        let waited_terminal = waited_adapter.terminal.expect("completed high-byte write");
        let uninterrupted_terminal = uninterrupted_adapter
            .terminal
            .expect("uninterrupted high-byte write");
        assert_eq!(
            waited_terminal.descriptor(),
            uninterrupted_terminal.descriptor()
        );
        assert_eq!(waited_terminal.state(), uninterrupted_terminal.state());
        assert_eq!(waited.vdp().snapshot(), vdp_before);
        assert_eq!(waited.psg().snapshot(), psg_before);
    }
    #[test]
    fn integrated_n02_write_commits_after_the_chronos_confirmed_psg_clock() {
        let context = context_with_exact_test_device();
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x41], // OUT (C),B; BC = $9F7E
            0,
            Z80Registers {
                bc: 0x9F7E,
                ..Z80Registers::default()
            },
            context,
        );
        let mut psg_state = machine.psg().snapshot();
        psg_state.input_divider_phase = 12;
        machine.psg = SmsPsg::new(psg_state).unwrap();
        let authorization = n02_test_authorization(
            machine.context(),
            "sms1.psg.n02.tone0-volume-latch",
            0x9F7E,
            machine.context().z80_owner(),
        );
        machine
            .set_test_io_commit_authorization(authorization)
            .unwrap();
        machine.begin_instruction().unwrap();

        // The two M1 cycles reach I/O T1 at T-state 8. This setup is a
        // software fixture; its 1:1 clock is not a physical board timing claim.
        for _ in 0..8 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.current_time(), MachineTime::from_ticks(8));
        assert_eq!(machine.psg().input_divider_phase(), 12);

        let Z80Action::IoWrite(t1) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected N02 I/O T1");
        };
        assert_eq!(t1.phase, sun_z80_core::IoCyclePhase::T1);
        assert!(!t1.wait_sample);
        assert!(matches!(
            machine
                .step_sms_tstate(AdvanceConstraints::new(MachineTime::from_ticks(100)), None,)
                .unwrap(),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(_),
                ..
            }
        ));
        assert_eq!(machine.psg().input_divider_phase(), 13);

        let Z80Action::IoWrite(t2) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected N02 I/O T2");
        };
        assert_eq!(t2.phase, sun_z80_core::IoCyclePhase::T2);
        assert!(t2.wait_sample);
        let before_wait_time = machine.current_time();
        assert_eq!(
            machine
                .step_sms_tstate(AdvanceConstraints::new(MachineTime::from_ticks(100)), None,)
                .unwrap(),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::WaitObservationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_wait_time);
        assert_eq!(machine.psg().input_divider_phase(), 13);
        assert!(machine.pending_io_write_authorization.is_some());
        assert!(matches!(
            machine.bridge().cpu().next_action().unwrap(),
            Z80Action::IoWrite(pins)
                if pins.phase == sun_z80_core::IoCyclePhase::T2
                    && pins.transaction_id == t2.transaction_id
        ));
        assert!(matches!(
            machine
                .step_sms_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false
                    }),
                )
                .unwrap(),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(_),
                ..
            }
        ));

        let Z80Action::IoWrite(tw) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected N02 automatic WAIT phase");
        };
        assert_eq!(tw.phase, sun_z80_core::IoCyclePhase::TwAutomatic);
        let wait_input = tw.wait_sample.then_some(WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        });
        assert!(matches!(
            machine
                .step_sms_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    wait_input,
                )
                .unwrap(),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(_),
                ..
            }
        ));
        assert_eq!(machine.psg().input_divider_phase(), 15);
        assert_eq!(machine.psg().latched_register(), 0);

        let Z80Action::IoWrite(t3) = machine.bridge().cpu().next_action().unwrap() else {
            panic!("expected I/O T3");
        };
        assert_eq!(t3.phase, sun_z80_core::IoCyclePhase::T3);
        assert!(t3.device_commit_pending);
        let wait_input = t3.wait_sample.then_some(WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        });
        assert!(matches!(
            machine
                .step_sms_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                    wait_input,
                )
                .unwrap(),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::IoWrite(_),
                ..
            }
        ));

        // The T3 clock wraps the /16 divider first; the PSG write then commits
        // at the software-visible operation-completion rendezvous exactly once.
        assert_eq!(machine.psg().input_divider_phase(), 0);
        assert_eq!(machine.psg().latched_register(), 1);
        assert_eq!(machine.psg().attenuation()[0], 15);
        assert!(machine.pending_io_write_authorization.is_none());
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert_eq!(terminal.commit_effect_id(0), Some(t3.transaction_id + 1));
    }

    #[test]
    fn integrated_n02_out_is_chunk_invariant_with_psg_clock_and_commit() {
        let make_machine = || {
            let context = context_with_exact_test_device();
            let mut machine = synthetic_machine_with_context(
                vec![0xED, 0x41], // OUT (C),B; BC = $9F7E
                0,
                Z80Registers {
                    bc: 0x9F7E,
                    ..Z80Registers::default()
                },
                context,
            );
            let mut psg_state = machine.psg().snapshot();
            psg_state.input_divider_phase = 4;
            machine.psg = SmsPsg::new(psg_state).unwrap();
            let authorization = n02_test_authorization(
                machine.context(),
                "sms1.psg.n02.tone0-volume-latch",
                0x9F7E,
                machine.context().z80_owner(),
            );
            machine
                .set_test_io_commit_authorization(authorization)
                .unwrap();
            machine
        };
        let wait_sample = |action| match action {
            Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::IoWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };

        let mut whole = make_machine();
        let whole_report = whole
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                12,
                wait_sample,
            )
            .unwrap();

        let mut chunked = make_machine();
        let first = chunked
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                8,
                wait_sample,
            )
            .unwrap();
        let second = chunked
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                4,
                wait_sample,
            )
            .unwrap();

        assert_eq!(whole_report.tstates_completed, 12);
        assert_eq!(whole_report.instructions_completed, 1);
        assert_eq!(first.tstates_completed, 8);
        assert_eq!(second.tstates_completed, 4);
        assert_eq!(second.instructions_completed, 1);
        assert_eq!(
            whole.bridge().cpu().snapshot(),
            chunked.bridge().cpu().snapshot()
        );
        assert_eq!(
            whole.bridge().adapter().snapshot(),
            chunked.bridge().adapter().snapshot()
        );
        assert_eq!(whole.psg().snapshot(), chunked.psg().snapshot());
        assert_eq!(whole.current_time(), chunked.current_time());
        assert_eq!(whole.current_time(), MachineTime::from_ticks(12));
        assert_eq!(whole.psg().input_divider_phase(), 0);
        assert_eq!(whole.psg().latched_register(), 1);
        assert_eq!(whole.psg().attenuation()[0], 15);
        let terminal = whole.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert_eq!(terminal.commit_effect_id(0), Some(3));
    }

    #[test]
    fn every_regional_profile_resolves_ordinary_io_and_intack() {
        let profiles = [
            SMS1_NTSC_JAPAN,
            SMS1_NTSC_EXPORT,
            SMS1_PAL_EUROPE,
            SMS1_PAL_M_BRAZIL,
            SMS2_NTSC_EXPORT,
            SMS2_PAL_EUROPE,
            SMS2_PAL_M_BRAZIL,
        ];
        let writes: [(&str, u16, u16); 11] = [
            ("sms1.psg.data-write", 0x0040, 0x00C0),
            ("sms1.io.high-port-write-no-effect", 0x00C0, 0x00E0),
            ("sms1.vdp.data-write", 0x0080, 0x00C1),
            ("sms1.vdp.control-write", 0x0081, 0x00C1),
            ("sms1.memory-control.ram-and-io-enable", 0x0000, 0x00C1),
            ("sms1.controller.port-control-write", 0x0001, 0x00C1),
            ("sms1.sdsc.control-write", 0x00FC, 0x00FF),
            ("sms1.sdsc.data-write", 0x00FD, 0x00FF),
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
        for profile in profiles {
            let machine = synthetic_machine_with_context(
                vec![0x00],
                0,
                Z80Registers::default(),
                software_context_for(profile),
            );
            assert!(
                machine.is_sms1_software_compatibility_context(),
                "{} must be admitted software context",
                profile.id()
            );
            for (operation, value, mask) in writes {
                let authorization = machine
                    .resolve_io_write_authorization(
                        IoOperationId::new(operation).unwrap(),
                        PortMatch::new(value, mask).unwrap(),
                    )
                    .unwrap_or_else(|error| {
                        panic!("{} write {operation} must resolve: {error:?}", profile.id())
                    });
                assert_eq!(authorization.profile().id(), profile.id());
                assert_eq!(
                    authorization.basis(),
                    IoAuthorizationBasis::SoftwareCompatibility
                );
            }
            // Mirrors: $50BE is VDP data, $50BF is VDP control (reported failure).
            let data_auth = machine
                .resolve_io_write_authorization(
                    IoOperationId::new("sms1.vdp.data-write").unwrap(),
                    PortMatch::new(0x0080, 0x00C1).unwrap(),
                )
                .unwrap();
            assert!(data_auth.authorizes_port_write(0x50BE));
            assert!(!data_auth.authorizes_port_write(0x50BF));
            let control_auth = machine
                .resolve_io_write_authorization(
                    IoOperationId::new("sms1.vdp.control-write").unwrap(),
                    PortMatch::new(0x0081, 0x00C1).unwrap(),
                )
                .unwrap();
            assert!(control_auth.authorizes_port_write(0x50BF));
            // SDSC mirrors: $02FC is control, $02FD is data; siblings closed.
            let sdsc_control_auth = machine
                .resolve_io_write_authorization(
                    IoOperationId::new("sms1.sdsc.control-write").unwrap(),
                    PortMatch::new(0x00FC, 0x00FF).unwrap(),
                )
                .unwrap();
            assert!(sdsc_control_auth.authorizes_port_write(0x02FC));
            assert!(!sdsc_control_auth.authorizes_port_write(0x02FD));
            // Reads via public resolver use StatefulSample effect; status-read
            // requires SoftwareCompatibilityByte drive, exercised through the
            // full execution test in sms-runtime. Here data-read must resolve.
            let read = machine
                .resolve_io_read_authorization(
                    IoOperationId::new("sms1.vdp.data-read").unwrap(),
                    PortMatch::new(0x0080, 0x00C1).unwrap(),
                )
                .unwrap();
            assert!(read.authorizes_port_read(0x50BE));
            // INTACK IM1 for every admitted profile.
            let intack = machine
                .resolve_interrupt_acknowledge_authorization(1)
                .unwrap();
            assert!(intack.authorizes_mode(1));
        }
    }

    #[test]
    fn software_profile_resolves_vdp_ram_control_and_psg_io_without_physical_identity() {
        let machine = synthetic_machine_with_context(
            vec![0x00],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let write = machine
            .resolve_io_write_authorization(
                IoOperationId::new("sms1.vdp.data-write").unwrap(),
                PortMatch::new(0x0080, 0x00C1).unwrap(),
            )
            .unwrap();
        assert_eq!(write.basis(), IoAuthorizationBasis::SoftwareCompatibility);
        assert_eq!(write.sms_hardware_profile(), None);
        assert_eq!(write.hardware_requirements(), None);
        assert_eq!(write.device().revision(), DeviceRevision::Unknown);
        assert!(write.authorizes_port_write(0x12BE));

        let ram_control = machine
            .resolve_io_write_authorization(
                IoOperationId::new("sms1.memory-control.ram-and-io-enable").unwrap(),
                PortMatch::new(0x0000, 0x00C1).unwrap(),
            )
            .unwrap();
        assert_eq!(
            ram_control.basis(),
            IoAuthorizationBasis::SoftwareCompatibility
        );
        assert_eq!(ram_control.sms_hardware_profile(), None);
        assert_eq!(ram_control.hardware_requirements(), None);
        assert_eq!(ram_control.device().revision(), DeviceRevision::Unknown);
        assert!(ram_control.authorizes_port_write(0xA13E));
        assert_eq!(
            machine.resolve_io_write_authorization(
                IoOperationId::new("sms1.memory-control.ram-and-io-enable").unwrap(),
                PortMatch::new(0x0001, 0x00C1).unwrap(),
            ),
            Err(AuthorizationError::Blocked)
        );

        let psg = machine
            .resolve_io_write_authorization(
                IoOperationId::new("sms1.psg.data-write").unwrap(),
                PortMatch::new(0x0040, 0x00C0).unwrap(),
            )
            .unwrap();
        assert_eq!(psg.basis(), IoAuthorizationBasis::SoftwareCompatibility);
        assert_eq!(psg.sms_hardware_profile(), None);
        assert_eq!(psg.hardware_requirements(), None);
        assert!(psg.authorizes_port_write(0x907E));
        assert!(psg.authorizes_port_write(0x017F));
        assert!(!psg.authorizes_port_write(0x90BE));

        let read = machine
            .resolve_io_read_authorization(
                IoOperationId::new("sms1.vdp.data-read").unwrap(),
                PortMatch::new(0x0080, 0x00C1).unwrap(),
            )
            .unwrap();
        assert_eq!(read.basis(), IoAuthorizationBasis::SoftwareCompatibility);
        assert_eq!(
            read.drive_disposition(),
            IoReadDriveDisposition::FullByteDriven
        );
        assert!(read.authorizes_port_read(0xAABE));
        assert_eq!(
            machine.resolve_io_read_authorization(
                IoOperationId::new("sms1.vdp.status-read").unwrap(),
                PortMatch::new(0x0081, 0x00C1).unwrap(),
            ),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn sms1_software_psg_writes_commit_latch_data_and_volume_through_chronos() {
        let program = [
            0x3E, 0x9F, // LD A,$9F: volume-0 latch, mute
            0xD3, 0x7E, // OUT ($7E),A: mirror; overlaps the exact N02 fixture
            0x3E, 0x80, // LD A,$80: latch tone 0, low nibble 0
            0xD3, 0x7F, // OUT ($7F),A: canonical PSG write
            0x3E, 0x01, // LD A,$01: tone 0 high six bits
            0xD3, 0x7F, // OUT ($7F),A
            0x3E, 0x90, // LD A,$90: latch tone 0 volume, attenuation 0
            0xD3, 0x7F, // OUT ($7F),A
            0x00,
        ];
        let make_machine = || {
            synthetic_machine_with_context(
                program.to_vec(),
                0,
                Z80Registers::default(),
                software_compatibility_context(),
            )
        };
        let run_profiled = |machine: &mut SmsMachine, max_tstates| {
            let mut capture_written = 0usize;
            machine
                .run_until_internal_with_wait_mode::<_, false, true>(
                    AdvanceConstraints::new(MachineTime::from_ticks(10_000)),
                    max_tstates,
                    |_| None,
                    true,
                    None,
                    &mut capture_written,
                )
                .unwrap()
        };

        let mut whole = make_machine();
        let whole_report = run_profiled(&mut whole, 72);

        let mut chunked = make_machine();
        let first = run_profiled(&mut chunked, 17);
        let second = run_profiled(&mut chunked, 55);

        assert!(whole_report.tstates_completed >= 72);
        assert_eq!(
            first.tstates_completed + second.tstates_completed,
            whole_report.tstates_completed
        );
        assert_eq!(whole.current_time(), chunked.current_time());
        assert_eq!(
            whole.bridge().cpu().registers(),
            chunked.bridge().cpu().registers()
        );
        assert_eq!(
            whole.bridge().cpu().architectural_state(),
            chunked.bridge().cpu().architectural_state()
        );
        assert_eq!(
            whole.bridge().adapter().snapshot(),
            chunked.bridge().adapter().snapshot()
        );
        assert_eq!(whole.psg().snapshot(), chunked.psg().snapshot());
        assert_eq!(whole.psg().snapshot().tone_periods[0], 0x10);
        assert_eq!(whole.psg().attenuation()[0], 0);
        assert_eq!(
            whole.psg().input_divider_phase(),
            (whole_report.tstates_completed % 16) as u8
        );
        assert!(whole.pending_io_write_authorization.is_none());
        assert!(chunked.pending_io_write_authorization.is_none());
        assert_eq!(
            whole.context().hardware().revision(),
            DeviceRevision::Unknown
        );
    }

    #[test]
    fn sms1_software_profile_keeps_unadmitted_output_windows_fail_closed() {
        let program = [0xD3, 0xE0];
        let mut machine = synthetic_machine_with_context(
            program.to_vec(),
            0,
            Z80Registers {
                a: 0xE0,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let mut capture_written = 0usize;
        let report = machine
            .run_until_internal_with_wait_mode::<_, false, true>(
                AdvanceConstraints::new(MachineTime::from_ticks(1_000)),
                32,
                |_| None,
                true,
                None,
                &mut capture_written,
            )
            .unwrap();

        assert!(matches!(
            report.stop_reason,
            SmsCpuRunStopReason::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteDecodeUnresolved
            }
        ));
        assert_eq!(machine.current_time(), MachineTime::from_ticks(7));
        assert!(machine.pending_io_write_authorization.is_none());
    }

    #[test]
    fn sms1_psg_only_profile_commits_optional_fm_ports_as_no_effect() {
        for port in [0xF0_u8, 0xF1, 0xF2] {
            let mut machine = synthetic_machine_with_context(
                vec![0xD3, port],
                0,
                Z80Registers {
                    a: 0x5A,
                    ..Z80Registers::default()
                },
                software_compatibility_context(),
            );
            let vdp_before = machine.vdp().snapshot();
            let psg_before = machine.psg().snapshot();
            let memory_control_before = machine.memory().memory_control().port_value();

            assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
            assert_eq!(machine.vdp().snapshot(), vdp_before, "port={port:#04X}");
            assert_eq!(machine.psg().snapshot(), psg_before, "port={port:#04X}");
            assert_eq!(
                machine.memory().memory_control().port_value(),
                memory_control_before,
                "port={port:#04X}"
            );
            assert!(!machine.bridge().adapter().has_pending_transaction());
            let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
            assert!(terminal.is_committed(0), "port={port:#04X}");
            assert!(terminal.commit_effect_id(0).is_some(), "port={port:#04X}");
        }
    }

    #[test]
    fn sms1_high_port_write_completes_once_without_mutating_devices() {
        let mut machine = synthetic_machine_with_context(
            vec![0xD3, 0xDF], // OUT ($DF),A ÔÇö admitted no-effect high-port write.
            0,
            Z80Registers {
                a: 0x5A,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let vdp_before = machine.vdp().snapshot();
        let psg_attenuation_before = machine.psg().attenuation();
        let psg_tone_periods_before = machine.psg().tone_periods();
        let psg_latch_before = machine.psg().latched_register();
        let memory_control_before = machine.memory().memory_control().port_value();

        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);

        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().attenuation(), psg_attenuation_before);
        assert_eq!(machine.psg().tone_periods(), psg_tone_periods_before);
        assert_eq!(machine.psg().latched_register(), psg_latch_before);
        assert_eq!(
            machine.memory().memory_control().port_value(),
            memory_control_before
        );
        assert!(!machine.bridge().adapter().has_pending_transaction());
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
    }

    #[test]
    fn software_compatibility_requires_unresolved_physical_identity_sentinel() {
        let context = SmsMachineContext::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms1", DeviceRevision::Unknown).unwrap(),
            7,
            3,
        )
        .unwrap();
        let machine =
            synthetic_machine_with_context(vec![0x00], 0, Z80Registers::default(), context);

        assert!(!machine.is_sms1_software_compatibility_context());
        assert_eq!(
            machine.resolve_io_write_authorization(
                IoOperationId::new("sms1.vdp.data-write").unwrap(),
                PortMatch::new(0x0080, 0x00C1).unwrap(),
            ),
            Err(AuthorizationError::Blocked)
        );
        assert_eq!(
            machine.resolve_io_write_authorization(
                IoOperationId::new("sms1.memory-control.ram-and-io-enable").unwrap(),
                PortMatch::new(0x0000, 0x00C1).unwrap(),
            ),
            Err(AuthorizationError::Blocked)
        );
    }

    #[test]
    fn standard_sega_mapper_write_commits_one_effect_and_updates_ram_mirror() {
        let mut rom = vec![0; 8 * 0x4000];
        rom[..3].copy_from_slice(&[0x32, 0xFE, 0xFF]); // LD ($FFFE),A
        rom[3 * 0x4000..4 * 0x4000].fill(3);
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xA9),
            [0; SYSTEM_RAM_BYTES],
        );
        let mut machine = synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            Z80Registers {
                a: 3,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        );

        assert_eq!(run_fixture_instruction(&mut machine), 0x32);
        assert_eq!(machine.memory().cartridge().sega_bank(1), Some(3));
        assert_eq!(machine.memory().read(0x4000), BusRead::Driven(3));
        assert_eq!(machine.memory().read(0xFFFE), BusRead::Driven(3));
        let receipt = machine.last_mapper_write_receipt().unwrap();
        assert_eq!(receipt.address(), 0xFFFE);
        assert_eq!(receipt.value(), 3);
        assert_eq!(receipt.previous_banks(), [0, 1, 2]);
        assert_eq!(receipt.next_banks(), [0, 3, 2]);
        assert!(receipt.system_ram_mirror_written());
        assert_eq!(receipt.generation_after(), receipt.generation_before() + 1);
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn unsupported_fffc_control_bits_block_before_chronos_advances() {
        for value in [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x7F] {
            let mut machine = software_mapper_machine(
                &[0x32, 0xFC, 0xFF], // LD ($FFFC),A
                Z80Registers {
                    a: value,
                    ..Z80Registers::default()
                },
                0xA9,
            );
            machine.begin_instruction().unwrap();
            for _ in 0..10 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            let before_time = machine.current_time();
            let before_cpu = machine.bridge().cpu().snapshot();
            let before_adapter = machine.bridge().adapter().snapshot();
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
                },
                "unsupported FFFC value {value:#04X} must fail closed"
            );
            assert_eq!(machine.current_time(), before_time);
            assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
            assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
            assert_eq!(machine.last_mapper_write_receipt(), None);
            assert_eq!(machine.memory().cartridge().sega_control(), Some(0));
            assert_eq!(machine.memory().read(0xFFFC), BusRead::Driven(0));
        }
    }

    #[test]
    fn rom_write_enable_bit_allows_kenseiden_mapper_initialization_sequence() {
        let mut rom = vec![0; 8 * 0x4000];
        rom[..8].copy_from_slice(&[
            0x32, 0xFC, 0xFF, // LD ($FFFC),A ÔÇö enable ROM writes (bit 7)
            0x3E, 0x03, // LD A,$03
            0x32, 0xFD, 0xFF, // LD ($FFFD),A ÔÇö select slot 0 bank 3
        ]);
        rom[3 * 0x4000..4 * 0x4000].fill(0xA3);
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xA9),
            [0; SYSTEM_RAM_BYTES],
        );
        let mut machine = synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            Z80Registers {
                a: 0x80,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        );

        assert_eq!(run_fixture_instruction(&mut machine), 0x32);
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x80));
        assert_eq!(machine.memory().read(0xFFFC), BusRead::Driven(0x80));

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0x32);
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x80));
        assert_eq!(machine.memory().cartridge().sega_bank(0), Some(3));
        assert_eq!(machine.memory().read(0x0400), BusRead::Driven(0xA3));
        assert_eq!(machine.memory().read(0xFFFD), BusRead::Driven(3));
        assert_eq!(
            machine.last_mapper_write_receipt().unwrap().next_banks(),
            [3, 1, 2]
        );
    }

    #[test]
    fn sram_selected_slot_two_read_blocks_before_cpu_grant() {
        let mut machine = software_mapper_machine_with_mapper_control(
            &[0x7E], // LD A,(HL)
            Z80Registers {
                a: 0x5A,
                hl: 0x8000,
                ..Z80Registers::default()
            },
            0x08,
        );
        machine.begin_instruction().unwrap();
        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }

        let before_time = machine.current_time();
        let before_cpu = machine.bridge().cpu().snapshot();
        let before_adapter = machine.bridge().adapter().snapshot();
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::UnmappedMemory { address: 0x8000 },
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
        assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
        assert_eq!(machine.bridge().cpu().registers().a, 0x5A);
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x08));
        assert_eq!(machine.memory().cartridge().sega_bank(2), Some(2));
        assert_eq!(machine.memory().read(0x8000), BusRead::Unmapped);
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn sram_selected_slot_two_write_blocks_before_cpu_grant() {
        let mut machine = software_mapper_machine_with_mapper_control(
            &[0x77], // LD (HL),A
            Z80Registers {
                a: 0xA5,
                hl: 0x8000,
                ..Z80Registers::default()
            },
            0x08,
        );
        machine.begin_instruction().unwrap();
        for _ in 0..4 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }

        let before_time = machine.current_time();
        let before_cpu = machine.bridge().cpu().snapshot();
        let before_adapter = machine.bridge().adapter().snapshot();
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::MapperWriteAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
        assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x08));
        assert_eq!(machine.memory().cartridge().sega_bank(2), Some(2));
        assert_eq!(machine.memory().read(0x8000), BusRead::Unmapped);
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn rom_write_enable_latch_keeps_rom_immutable_on_rom_window_write() {
        let mut machine = software_mapper_machine_with_mapper_control(
            &[0x77], // LD (HL),A
            Z80Registers {
                a: 0xA5,
                hl: 0x0400,
                ..Z80Registers::default()
            },
            0x80,
        );
        assert_eq!(run_fixture_instruction(&mut machine), 0x77);
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x80));
        assert_eq!(machine.memory().read(0x0400), BusRead::Driven(0));
        assert_eq!(machine.last_mapper_write_receipt(), None);
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn software_port_3e_toggles_system_ram_and_commits_once_at_io_completion() {
        let program = vec![
            0x3E, 0xAF, 0xD3, 0x3E, 0x3E, 0xBB, 0xD3, 0x3E, 0x3E, 0xAB, 0xD3, 0x3E,
        ];
        let cartridge = Cartridge::new_linear(program).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0x5A; SYSTEM_RAM_BYTES],
        );
        let mut machine = synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            Z80Registers::default(),
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        );

        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x5A));
        assert_eq!(run_fixture_instruction(&mut machine), 0x3E); // LD A,$AF: disable I/O
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3); // OUT mirror, A
        assert_eq!(machine.memory().memory_control().port_value(), 0xAF);
        assert!(machine.memory().memory_control().system_ram_enabled());
        assert!(!machine.memory().memory_control().io_enabled());
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x5A));
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
        assert!(!machine.bridge().adapter().has_pending_transaction());

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E); // LD A,$BB: disable RAM
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3); // OUT mirror, A
        assert_eq!(machine.memory().memory_control().port_value(), 0xBB);
        assert!(!machine.memory().memory_control().system_ram_enabled());
        assert!(machine.memory().memory_control().io_enabled());
        assert_eq!(machine.memory().read(0xC000), BusRead::Unmapped);
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
        assert!(!machine.bridge().adapter().has_pending_transaction());

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E); // LD A,$AB: re-enable both
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3); // OUT mirror, A
        assert_eq!(machine.memory().memory_control().port_value(), 0xAB);
        assert!(machine.memory().memory_control().system_ram_enabled());
        assert!(machine.memory().memory_control().io_enabled());
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x5A));
        let terminal = machine.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn software_port_3e_joy_bit_disables_and_restores_controller_reads() {
        let program = vec![
            0x3E, 0xAF, 0xD3, 0x3E, // LD A,$AF; OUT ($3E),A ÔÇö disable I/O
            0xDB, 0xDC, // IN A,($DC) ÔÇö disabled port reads as $FF
            0x3E, 0xAB, 0xD3, 0x3E, // LD A,$AB; OUT ($3E),A ÔÇö re-enable I/O
            0xDB, 0xDC, // IN A,($DC) ÔÇö controller input visible again
        ];
        let mut machine = synthetic_machine_with_context(
            program,
            0xAB,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        machine.set_controller_input(SmsControllerInput {
            player1_up: true,
            ..SmsControllerInput::default()
        });

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
        assert!(!machine.memory().memory_control().io_enabled());
        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFF);

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
        assert!(machine.memory().memory_control().io_enabled());
        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFE);
    }

    #[test]
    fn z80_controller_port_3f_maps_each_tr_th_direction_and_japanese_th_readback() {
        fn execute(machine: &mut SmsMachine) -> u8 {
            run_fixture_instruction(machine)
        }

        let program = vec![
            0x3E, 0xFE, 0xD3, 0x3F, 0xDB, 0xDC, // P1 TR output high.
            0x3E, 0xEE, 0xD3, 0x3F, 0xDB, 0xDC, // P1 TR output low.
            0x3E, 0xFB, 0xD3, 0x3F, 0xDB, 0xDD, // P2 TR output high.
            0x3E, 0xBB, 0xD3, 0x3F, 0xDB, 0xDD, // P2 TR output low.
            0x3E, 0xFD, 0xD3, 0x3F, 0xDB, 0xDD, // P1 TH output high; Japan reads low.
            0x3E, 0xDD, 0xD3, 0x3F, 0xDB, 0xDD, // P1 TH output low; same readback.
            0x3E, 0xF7, 0xD3, 0x3F, 0xDB, 0xDD, // P2 TH output high; Japan reads low.
            0x3E, 0x77, 0xD3, 0x3F, 0xDB, 0xDD, // P2 TH output low; same readback.
        ];
        let mut machine = synthetic_machine_with_context(
            program,
            0xAB,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        machine.set_controller_input(SmsControllerInput {
            player1_button_2: true,
            player2_button_2: true,
            ..SmsControllerInput::default()
        });

        // P1 TR: $3F bit 0 is direction; bit 4 is output level; $DC bit 5 is readback.
        assert_eq!(execute(&mut machine), 0x3E);
        assert_eq!(execute(&mut machine), 0xD3);
        assert_eq!(machine.controller_port_3f(), 0xFE);
        assert_eq!(execute(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFF);
        assert_eq!(execute(&mut machine), 0x3E);
        assert_eq!(execute(&mut machine), 0xD3);
        assert_eq!(execute(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xDF);

        // P2 TR: $3F bit 2 is direction; bit 6 is output level; $DD bit 3 is readback.
        assert_eq!(execute(&mut machine), 0x3E);
        assert_eq!(execute(&mut machine), 0xD3);
        assert_eq!(execute(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFF);
        assert_eq!(execute(&mut machine), 0x3E);
        assert_eq!(execute(&mut machine), 0xD3);
        assert_eq!(execute(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xF7);

        // Japanese SMS1 TH output readback is low regardless of $3F output data.
        for (expected_port_value, expected_read) in
            [(0xFD, 0xB7), (0xDD, 0xB7), (0xF7, 0x77), (0x77, 0x77)]
        {
            assert_eq!(execute(&mut machine), 0x3E);
            assert_eq!(execute(&mut machine), 0xD3);
            assert_eq!(machine.controller_port_3f(), expected_port_value);
            assert_eq!(execute(&mut machine), 0xDB);
            assert_eq!(machine.bridge().cpu().registers().a, expected_read);
        }
    }

    #[test]
    fn z80_v_counter_read_uses_current_raster_line_and_port_mirrors() {
        for (next_scanline, frame_index, has_boundary, port, expected) in [
            (0, 0, false, 0x40, 0x00),
            (219, 0, true, 0x7C, 0xDA),
            (220, 0, true, 0x7E, 0xD5),
            (0, 1, true, 0x40, 0xFF),
        ] {
            let mut machine = synthetic_machine_with_context(
                vec![0xDB, port], // IN A,(n)
                0,
                Z80Registers::default(),
                software_compatibility_context(),
            );
            let identity = TemporalIdentity {
                owner: machine.context.z80_owner(),
                id: 1,
                generation: machine.context.generation(),
            };
            machine.vdp_raster_cursor = Some(
                SmsVdpRasterCursor::new(
                    identity,
                    VdpRegion::Ntsc,
                    DisplayHeight::Lines192,
                    frame_index,
                    next_scanline,
                )
                .unwrap(),
            );
            machine.last_vdp_boundary_at = has_boundary.then_some(machine.current_time());

            assert_eq!(machine.current_v_counter_value().unwrap(), expected);
            assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
            assert_eq!(machine.bridge().cpu().registers().a, expected);
        }
    }

    #[test]
    fn v_counter_position_survives_machine_snapshot_restore() {
        let mut machine = synthetic_machine_with_context(
            vec![0xDB, 0x7E], // IN A,($7E)
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let identity = TemporalIdentity {
            owner: machine.context.z80_owner(),
            id: 1,
            generation: machine.context.generation(),
        };
        machine.vdp_raster_cursor = Some(
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 220)
                .unwrap(),
        );
        machine.last_vdp_boundary_at = Some(machine.current_time());

        let snapshot = machine.snapshot().unwrap();
        machine.vdp_raster_cursor = Some(
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 1, 0)
                .unwrap(),
        );
        machine.last_vdp_boundary_at = None;
        machine.restore_snapshot(&snapshot).unwrap();

        assert_eq!(machine.current_v_counter_value().unwrap(), 0xD5);
        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xD5);
    }

    #[test]
    fn v_counter_read_without_raster_cursor_remains_blocked() {
        let mut machine = synthetic_machine_with_context(
            vec![0xDB, 0x7E],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let read = Z80Action::IoRead(IoReadPins {
            transaction_id: 1,
            phase: IoCyclePhase::T1,
            port_address: 0x007E,
            iorq_n: false,
            rd_n: false,
            wait_sample: true,
            data_sample: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(read), None);

        let identity = TemporalIdentity {
            owner: machine.context.z80_owner(),
            id: 1,
            generation: machine.context.generation(),
        };
        machine.vdp_raster_cursor = Some(
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 220)
                .unwrap(),
        );
        machine.last_vdp_boundary_at = Some(machine.current_time());
        let hcounter_read = Z80Action::IoRead(IoReadPins {
            transaction_id: 2,
            phase: IoCyclePhase::T1,
            port_address: 0x007F,
            iorq_n: false,
            rd_n: false,
            wait_sample: true,
            data_sample: false,
        });
        // H-counter ($7F) is admitted under SMS1 software compatibility (Light Phaser / TH latch).
        assert_eq!(
            machine.software_modeled_wait_sample(hcounter_read),
            Some(WaitSampleInput {
                source: WaitSource::SoftwareProfile,
                asserted: false,
            })
        );
    }

    #[test]
    fn v_counter_read_with_foreign_raster_identity_fails_closed() {
        let mut machine = synthetic_machine_with_context(
            vec![0xDB, 0x7E],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        machine.vdp_raster_cursor = Some(
            SmsVdpRasterCursor::new(
                TemporalIdentity {
                    owner: 999,
                    id: 999,
                    generation: 999,
                },
                VdpRegion::Ntsc,
                DisplayHeight::Lines192,
                0,
                220,
            )
            .unwrap(),
        );
        machine.last_vdp_boundary_at = Some(machine.current_time());

        assert_eq!(
            machine.current_v_counter_value(),
            Err(VdpRasterDispatchError::IdentityMismatch)
        );
        let read = Z80Action::IoRead(IoReadPins {
            transaction_id: 3,
            phase: IoCyclePhase::T1,
            port_address: 0x007E,
            iorq_n: false,
            rd_n: false,
            wait_sample: true,
            data_sample: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(read), None);
    }

    #[test]
    fn z80_vdp_data_and_control_mirror_writes_commit_to_vram() {
        let program = vec![
            0x3E, 0x00, // LD A,$00: first VDP control byte.
            0xD3, 0x81, // OUT ($81),A: odd VDP control mirror.
            0x3E, 0x40, // LD A,$40: VRAM write command, address $0000.
            0xD3, 0x81, // OUT ($81),A: second control byte.
            0x3E, 0x5A, // LD A,$5A.
            0xD3, 0x80, // OUT ($80),A: even VDP data mirror.
        ];
        let mut machine = synthetic_machine_with_context(
            program,
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );

        for expected_opcode in [0x3E, 0xD3, 0x3E, 0xD3, 0x3E, 0xD3] {
            assert_eq!(run_fixture_instruction(&mut machine), expected_opcode);
        }
        assert_eq!(machine.vdp.vram()[0], 0x5A);
    }

    #[test]
    fn z80_controller_port_3f_write_survives_machine_snapshot_restore() {
        let program = vec![
            0x3E, 0xFE, // LD A,$FE: P1 TR output, high level.
            0xD3, 0x3F, // OUT ($3F),A.
            0xDB, 0xDC, // IN A,($DC): read P1 TR output level.
        ];
        let mut machine = synthetic_machine_with_context(
            program,
            0xAB,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        machine.set_controller_input(SmsControllerInput {
            player1_button_2: true,
            ..SmsControllerInput::default()
        });

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
        assert_eq!(machine.controller_port_3f(), 0xFE);

        let snapshot = machine.snapshot().unwrap();
        machine.controller_port_3f = 0xFF;
        machine.set_controller_input(SmsControllerInput::default());
        machine.restore_snapshot(&snapshot).unwrap();

        assert_eq!(machine.controller_port_3f(), 0xFE);
        assert!(machine.controller_input().player1_button_2);
        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFF);
    }

    #[test]
    fn unsupported_memory_control_slot_bits_block_before_chronos_advances() {
        let mut machine = synthetic_machine_with_context(
            vec![0x3E, 0xEB, 0xD3, 0x3E], // LD A,$EB; OUT ($3E),A ÔÇö unsupported bit 6
            0xAB,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        machine.begin_instruction().unwrap();
        loop {
            let before = machine.current_time();
            match fixture_step_supported(&mut machine) {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                } => {
                    assert_eq!(machine.current_time(), before);
                    break;
                }
                other => panic!("unsupported memory-control bits must block: {other:?}"),
            }
        }
        assert_eq!(machine.memory().memory_control().port_value(), 0xAB);
    }

    #[test]
    fn software_port_3e_toggle_is_identical_under_partitioned_chronos_advances() {
        let make_machine = || {
            let cartridge = Cartridge::new_linear(vec![0xD3, 0x3E]).unwrap(); // OUT ($3E),A
            let memory = SmsMemory::new(
                cartridge,
                MemoryControl::from_port_value(0xAB),
                [0x5A; SYSTEM_RAM_BYTES],
            );
            synthetic_machine_with_memory_and_context_and_architectural_state(
                memory,
                Z80Registers {
                    a: 0xBB,
                    ..Z80Registers::default()
                },
                software_compatibility_context(),
                Z80ArchitecturalState::synthetic_zeroed(),
            )
        };
        let wait_sample = |action| match action {
            Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::MemoryRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            Z80Action::IoWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            }),
            _ => None,
        };

        let mut whole = make_machine();
        let whole_report = whole
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                11,
                wait_sample,
            )
            .unwrap();
        let mut chunked = make_machine();
        let first = chunked
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                6,
                wait_sample,
            )
            .unwrap();
        let second = chunked
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                5,
                wait_sample,
            )
            .unwrap();

        assert_eq!(whole_report.tstates_completed, 11);
        assert_eq!(whole_report.instructions_completed, 1);
        assert_eq!(first.tstates_completed, 6);
        assert_eq!(second.tstates_completed, 5);
        assert_eq!(second.instructions_completed, 1);
        assert_eq!(
            whole.bridge().cpu().snapshot(),
            chunked.bridge().cpu().snapshot()
        );
        assert_eq!(
            whole.bridge().adapter().snapshot(),
            chunked.bridge().adapter().snapshot()
        );
        assert_eq!(
            whole.memory().memory_control(),
            chunked.memory().memory_control()
        );
        assert_eq!(whole.memory().read(0xC000), chunked.memory().read(0xC000));
        assert_eq!(whole.current_time(), chunked.current_time());
        assert_eq!(whole.current_time(), MachineTime::from_ticks(11));
        assert_eq!(whole.memory().memory_control().port_value(), 0xBB);
        assert_eq!(whole.memory().read(0xC000), BusRead::Unmapped);
        let terminal = whole.bridge().adapter().snapshot().terminal.unwrap();
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
    }

    #[test]
    fn software_port_3e_allows_unused_low_bits_and_io_ram_toggles() {
        let program = vec![
            0x3E, 0xA8, 0xD3, 0x3E, // LD A,$A8; OUT ($3E),A ÔÇö clear unused bits 1:0
            0x3E, 0xAC, 0xD3,
            0x3E, // LD A,$AC; OUT ($3E),A ÔÇö unused bits 1:0 clear + I/O disabled
            0xDB, 0xDC, // IN A,($DC) ÔÇö I/O disabled reads as $FF
            0x3E, 0xA8, 0xD3,
            0x3E, // LD A,$A8; OUT ($3E),A ÔÇö re-enable I/O with bits 1:0 clear
            0xDB, 0xDC, // IN A,($DC) ÔÇö controller input visible again
        ];
        let mut machine = synthetic_machine_with_context(
            program,
            0xAB,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        machine.set_controller_input(SmsControllerInput {
            player1_up: true,
            ..SmsControllerInput::default()
        });

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
        assert_eq!(machine.memory().memory_control().port_value(), 0xA8);
        assert!(machine.memory().memory_control().system_ram_enabled());
        assert!(machine.memory().memory_control().io_enabled());

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
        assert_eq!(machine.memory().memory_control().port_value(), 0xAC);
        assert!(machine.memory().memory_control().system_ram_enabled());
        assert!(!machine.memory().memory_control().io_enabled());
        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFF);

        assert_eq!(run_fixture_instruction(&mut machine), 0x3E);
        assert_eq!(run_fixture_instruction(&mut machine), 0xD3);
        assert_eq!(machine.memory().memory_control().port_value(), 0xA8);
        assert!(machine.memory().memory_control().io_enabled());
        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0xFE);
    }

    #[test]
    fn software_cartridge_rom_window_write_is_no_op_and_preserves_state() {
        let mut program = vec![0x00; 0x0400];
        // LD ($0003),A ; LD ($02C2),A ; LD ($8000),A ; NOP
        let code = [
            0x3E, 0xFF, // LD A,$FF
            0x32, 0x03, 0x00, // LD ($0003),A
            0x32, 0xC2, 0x02, // LD ($02C2),A
            0x32, 0x00, 0x80, // LD ($8000),A
            0x00, // NOP
        ];
        program[..code.len()].copy_from_slice(&code);
        let original_0003 = program[0x0003];
        let original_02c2 = program[0x02C2];

        let mut machine =
            software_mapper_machine_with_mapper_control(&program, Z80Registers::default(), 0x00);
        let vdp_before = machine.vdp().snapshot();
        let psg_before = machine.psg().snapshot();

        let report = machine
            .run_sms_until_with_audio_policy_and_software_wait(
                AdvanceConstraints::new(MachineTime::from_ticks(50)),
                50,
                sun_audio_policy::AudioProcessingMode::Disabled,
            )
            .unwrap();
        assert_eq!(report.instructions_completed, 5);
        assert_eq!(
            machine.memory().read(0x0003),
            BusRead::Driven(original_0003)
        );
        assert_eq!(
            machine.memory().read(0x02C2),
            BusRead::Driven(original_02c2)
        );
        assert_eq!(machine.memory().cartridge().sega_control(), Some(0x00));
        assert_eq!(machine.last_mapper_write_receipt(), None);
        assert_eq!(machine.vdp().snapshot(), vdp_before);
        assert_eq!(machine.psg().snapshot(), psg_before);
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn software_port_3e_blocks_changes_to_any_other_memory_control_bit_before_advance() {
        // Every slot-selection bit (bit 3 BIOS, bit 5 Card, bit 6 Cartridge, bit 7 Expansion)
        // must remain fail-closed before CHRONOS advances.
        for unsupported_value in [0xA3u8, 0x8B, 0xEB, 0x2B] {
            let mut machine = synthetic_machine_with_context(
                vec![0xD3, 0x3E], // OUT ($3E),A
                0,
                Z80Registers {
                    a: unsupported_value,
                    ..Z80Registers::default()
                },
                software_compatibility_context(),
            );
            machine.begin_instruction().unwrap();
            for _ in 0..7 {
                assert!(matches!(
                    fixture_step_supported(&mut machine),
                    MachineStepOutcome::TStateCompleted { .. }
                ));
            }
            let before_time = machine.current_time();
            let before_cpu = machine.bridge().cpu().snapshot();
            let before_adapter = machine.bridge().adapter().snapshot();
            assert_eq!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::BlockUnresolved {
                    reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
                }
            );
            assert_eq!(machine.current_time(), before_time);
            assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
            assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
            assert_eq!(machine.memory().memory_control().port_value(), 0xAB);
        }
    }

    #[test]
    fn vdp_data_write_commits_at_io_completion_boundary() {
        let mut machine = synthetic_machine_with_context(
            vec![0xED, 0x79], // OUT (C),A
            0,
            Z80Registers {
                a: 0x5A,
                bc: 0x12BE,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let _ = run_fixture_instruction(&mut machine);
        let snapshot = machine.vdp().snapshot();
        assert_eq!(snapshot.vram[0], 0x5A);
        assert_eq!(snapshot.address, 1);
        assert!(!machine.bridge().adapter().has_pending_transaction());
        assert!(
            machine
                .bridge()
                .adapter()
                .snapshot()
                .terminal
                .unwrap()
                .is_committed(0)
        );
    }

    #[test]
    fn vdp_control_write_admits_supported_register_commands_and_blocks_unsupported_indices() {
        let mut supported = synthetic_machine_with_context(
            vec![0xED, 0x79], // OUT (C),A
            0,
            Z80Registers {
                a: 0x40,
                bc: 0x12BF,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let mut state = supported.vdp().snapshot();
        state.control_pending = true;
        state.first_control_byte = 0;
        supported.vdp.restore(state).unwrap();
        let _ = run_fixture_instruction(&mut supported);
        let after = supported.vdp().snapshot();
        assert_eq!(after.address, 0);
        assert_eq!(after.code, 1);
        assert!(!after.control_pending);

        let mut unsupported = synthetic_machine_with_context(
            vec![0xED, 0x79], // OUT (C),A
            0,
            Z80Registers {
                a: 0x8B, // register index 11
                bc: 0x12BF,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let mut state = unsupported.vdp().snapshot();
        state.control_pending = true;
        state.first_control_byte = 0;
        unsupported.vdp.restore(state).unwrap();
        unsupported.begin_instruction().unwrap();
        for _ in 0..8 {
            assert!(matches!(
                fixture_step_supported(&mut unsupported),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before = unsupported.current_time();
        let vdp_before = unsupported.vdp().snapshot();
        assert_eq!(
            fixture_step_supported(&mut unsupported),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoWriteAuthorizationMissing,
            }
        );
        assert_eq!(unsupported.current_time(), before);
        assert_eq!(unsupported.vdp().snapshot(), vdp_before);
    }

    #[test]
    fn vdp_data_read_samples_and_mutates_the_vdp_exactly_once() {
        let mut machine = synthetic_machine_with_context(
            vec![0xDB, 0xBE], // IN A,(n), port high byte comes from A
            0,
            Z80Registers {
                a: 0x77,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let mut state = machine.vdp().snapshot();
        state.address = 0;
        state.code = 0;
        state.read_buffer = 0xA5;
        state.vram[0] = 0x3C;
        machine.vdp.restore(state).unwrap();

        let _ = run_fixture_instruction(&mut machine);
        assert_eq!(machine.bridge().cpu().registers().a, 0xA5);
        let after = machine.vdp().snapshot();
        assert_eq!(after.address, 1);
        assert_eq!(after.read_buffer, 0x3C);
        assert!(!machine.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn vdp_status_read_executes_as_profile_compatibility_byte_and_clears_sticky_state() {
        let mut machine = synthetic_machine_with_context(
            vec![0xDB, 0xBF], // IN A,(n), port high byte comes from A
            0,
            Z80Registers {
                a: 0x12,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
        );
        let observation = sun_sms_vdp::VdpComposedScanline {
            palette_indices: [0; 256],
            backdrop: [true; 256],
            sprite_indices: [u8::MAX; 256],
            sprite_collision: true,
            sprite_overflow: true,
            sprite_overflow_index: Some(10),
            sprites_on_line: 8,
        };
        machine.latch_vdp_sprite_scanline_status(&observation);

        assert_eq!(run_fixture_instruction(&mut machine), 0xDB);
        assert_eq!(machine.bridge().cpu().registers().a, 0x6A);
        let vdp = machine.vdp().snapshot();
        assert!(!vdp.sprite_overflow);
        assert_eq!(vdp.sprite_overflow_index, 0);
        assert!(!vdp.sprite_collision);
        assert!(!vdp.frame_interrupt_pending);
        assert!(!vdp.line_interrupt_pending);
        assert!(!vdp.control_pending);
        assert!(!machine.vdp().irq_line_asserted());
    }

    #[test]
    fn vdp_status_read_remains_blocked_outside_sms1_profile_before_chronos_advance() {
        let mut machine =
            synthetic_machine_with_context(vec![0xDB, 0xBF], 0, Z80Registers::default(), context());
        machine.begin_instruction().unwrap();
        for _ in 0..7 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        let before_time = machine.current_time();
        let before_cpu = machine.bridge().cpu().snapshot();
        let before_vdp = machine.vdp().snapshot();
        let before_adapter = machine.bridge().adapter().snapshot();
        assert_eq!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::IoReadAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.bridge().cpu().snapshot(), before_cpu);
        assert_eq!(machine.vdp().snapshot(), before_vdp);
        assert_eq!(machine.bridge().adapter().snapshot(), before_adapter);
    }

    #[test]
    fn software_modeled_wait_policy_admits_only_profile_operations_and_stays_fail_closed() {
        use sun_z80_core::{
            IoCyclePhase, IoReadPins, IoWritePins, M1Phase, M1Pins, MemoryWritePins,
        };

        let mut machine = synthetic_machine_with_context(
            vec![0x00; 0x4000],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let expected = Some(WaitSampleInput {
            source: WaitSource::SoftwareProfile,
            asserted: false,
        });

        let m1_rom = Z80Action::M1(M1Pins {
            transaction_id: 1,
            phase: M1Phase::T2,
            address: 0x0000,
            m1_n: false,
            mreq_n: false,
            rd_n: false,
            rfsh_n: true,
            wait_sample: true,
            opcode_sample: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(m1_rom), expected);

        let ram_write = Z80Action::MemoryWrite(MemoryWritePins {
            transaction_id: 2,
            phase: MemoryWritePhase::T1,
            address: 0xC000,
            data: 0x42,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            wr_n: true,
            rfsh_n: true,
            wait_sample: true,
            commit_boundary: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(ram_write), expected);

        let rom_write = Z80Action::MemoryWrite(MemoryWritePins {
            transaction_id: 3,
            phase: MemoryWritePhase::T1,
            address: 0x0000,
            data: 0x42,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            wr_n: true,
            rfsh_n: true,
            wait_sample: true,
            commit_boundary: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(rom_write), expected);

        let fffc_nonzero = Z80Action::MemoryWrite(MemoryWritePins {
            transaction_id: 4,
            phase: MemoryWritePhase::T1,
            address: 0xFFFC,
            data: 0x08,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            wr_n: true,
            rfsh_n: true,
            wait_sample: true,
            commit_boundary: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(fffc_nonzero), None);

        let vdp_data_read = Z80Action::IoRead(IoReadPins {
            transaction_id: 5,
            phase: IoCyclePhase::T1,
            port_address: 0x1280,
            iorq_n: false,
            rd_n: false,
            wait_sample: true,
            data_sample: false,
        });
        assert_eq!(
            machine.software_modeled_wait_sample(vdp_data_read),
            expected
        );

        let vdp_status_read = Z80Action::IoRead(IoReadPins {
            transaction_id: 6,
            phase: IoCyclePhase::T1,
            port_address: 0x12BD,
            iorq_n: false,
            rd_n: false,
            wait_sample: true,
            data_sample: false,
        });
        assert_eq!(
            machine.software_modeled_wait_sample(vdp_status_read),
            expected
        );

        // Controller reads use the same accepted read capability at WAIT
        // sampling and at the later data-sample phase. Both documented mirror
        // families are covered.
        for (transaction_id, port_address) in
            [(11, 0x12C0), (12, 0x12C2), (13, 0x12C1), (14, 0x12C3)]
        {
            let controller_read = Z80Action::IoRead(IoReadPins {
                transaction_id,
                phase: IoCyclePhase::T1,
                port_address,
                iorq_n: false,
                rd_n: false,
                wait_sample: true,
                data_sample: false,
            });
            assert_eq!(
                machine.software_modeled_wait_sample(controller_read),
                expected,
                "controller port {port_address:#06X} must use its accepted WAIT authorization"
            );
        }

        let vdp_data_write = Z80Action::IoWrite(IoWritePins {
            transaction_id: 7,
            phase: IoCyclePhase::T1,
            port_address: 0x12BE,
            data: 0x5A,
            iorq_n: false,
            wr_n: false,
            wait_sample: true,
            device_commit_pending: false,
        });
        assert_eq!(
            machine.software_modeled_wait_sample(vdp_data_write),
            expected
        );

        let vdp_ctrl_write = Z80Action::IoWrite(IoWritePins {
            transaction_id: 8,
            phase: IoCyclePhase::T1,
            port_address: 0x1281,
            data: 0x06,
            iorq_n: false,
            wr_n: false,
            wait_sample: true,
            device_commit_pending: false,
        });
        assert_eq!(
            machine.software_modeled_wait_sample(vdp_ctrl_write),
            expected
        );

        let psg_write = Z80Action::IoWrite(IoWritePins {
            transaction_id: 9,
            phase: IoCyclePhase::T1,
            port_address: 0x9F7E,
            data: 0x9F,
            iorq_n: false,
            wr_n: false,
            wait_sample: true,
            device_commit_pending: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(psg_write), expected);

        for blocked_port in [0x9FE0_u16, 0x9FE1, 0x00E0, 0x00E1] {
            let blocked = Z80Action::IoWrite(IoWritePins {
                transaction_id: 9,
                phase: IoCyclePhase::T1,
                port_address: blocked_port,
                data: 0x9F,
                iorq_n: false,
                wr_n: false,
                wait_sample: true,
                device_commit_pending: false,
            });
            assert_eq!(
                machine.software_modeled_wait_sample(blocked),
                None,
                "port {blocked_port:#06X} must stay fail-closed"
            );
        }

        // Unsupported VDP register index (R#11) must stay fail-closed.
        let mut state = machine.vdp().snapshot();
        state.control_pending = true;
        state.first_control_byte = 0;
        machine.vdp.restore(state).unwrap();
        let bad_reg = Z80Action::IoWrite(IoWritePins {
            transaction_id: 10,
            phase: IoCyclePhase::T1,
            port_address: 0x12BF,
            data: 0x8B,
            iorq_n: false,
            wr_n: false,
            wait_sample: true,
            device_commit_pending: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(bad_reg), None);

        // Non-compatibility context must never synthesize SoftwareProfile /WAIT,
        // including for the newly admitted status operation.
        let non_compat = synthetic_machine();
        assert_eq!(non_compat.software_modeled_wait_sample(m1_rom), None);
        let non_compat_status = Z80Action::IoRead(IoReadPins {
            transaction_id: 15,
            phase: IoCyclePhase::T1,
            port_address: 0x00BF,
            iorq_n: false,
            rd_n: false,
            wait_sample: true,
            data_sample: false,
        });
        assert_eq!(
            non_compat.software_modeled_wait_sample(non_compat_status),
            None
        );
    }

    #[test]
    fn software_modeled_wait_rejects_unmapped_open_bus_memory_reads() {
        use sun_z80_core::{M1Phase, M1Pins, MemoryReadPhase, MemoryReadPins};

        let memory = SmsMemory::with_bios_and_cartridge(
            None,
            None,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let machine = synthetic_machine_with_memory_and_context_and_architectural_state(
            memory,
            Z80Registers::default(),
            software_compatibility_context(),
            Z80ArchitecturalState::synthetic_zeroed(),
        );

        assert_eq!(machine.memory().read(0x0000), BusRead::OpenBus);

        let unmapped_m1 = Z80Action::M1(M1Pins {
            transaction_id: 101,
            phase: M1Phase::T2,
            address: 0x0000,
            m1_n: false,
            mreq_n: false,
            rd_n: false,
            rfsh_n: true,
            wait_sample: true,
            opcode_sample: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(unmapped_m1), None);

        let unmapped_read = Z80Action::MemoryRead(MemoryReadPins {
            transaction_id: 102,
            phase: MemoryReadPhase::T2,
            address: 0x0000,
            m1_n: true,
            mreq_n: false,
            rd_n: false,
            rfsh_n: true,
            wait_sample: true,
            data_sample: false,
            transaction_complete: false,
        });
        assert_eq!(machine.software_modeled_wait_sample(unmapped_read), None);
    }

    #[test]
    fn software_modeled_wait_preserves_transaction_identity_across_horizon_resume() {
        let mut machine = synthetic_machine_with_context(
            vec![0x3E, 0x5A, 0x32, 0x00, 0xC0], // LD A,$5A; LD ($C000),A
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let mut written = 0usize;

        // Complete M1 T1, leaving the CPU at the WAIT-sampling phase.
        let first = machine
            .run_until_internal_with_wait_mode::<_, false, true>(
                AdvanceConstraints::new(MachineTime::from_ticks(1)),
                20,
                |_| None,
                false,
                None,
                &mut written,
            )
            .unwrap();

        assert_eq!(first.tstates_completed, 1);

        let pending_action = machine.bridge().cpu().next_action().unwrap();
        let transaction_id = match pending_action {
            Z80Action::M1(pins) if pins.phase == M1Phase::T2 && pins.wait_sample => {
                pins.transaction_id
            }
            other => panic!("expected M1 T2 WAIT sampling action, got {other:?}"),
        };

        // The safe horizon is an absolute machine-time coordinate. The first
        // run ended at tick 1, so tick 2 permits exactly one additional T-state.
        // Inspect the cursor before the M1 transaction completes and clears it.
        let resumed = machine
            .run_until_internal_with_wait_mode::<_, false, true>(
                AdvanceConstraints::new(MachineTime::from_ticks(2)),
                20,
                |_| None,
                false,
                None,
                &mut written,
            )
            .unwrap();

        assert_eq!(resumed.tstates_completed, 1);

        let cursor = machine
            .wait_sample_cursor
            .expect("WAIT cursor must be recorded after the sampled T-state");

        assert_eq!(cursor.transaction_id, transaction_id);
        assert_eq!(cursor.source, WaitSource::SoftwareProfile);
        assert_eq!(cursor.next_sample_id, 1);

        // Finish execution only after validating the resumable transaction state.
        let completed = machine
            .run_until_internal_with_wait_mode::<_, false, true>(
                AdvanceConstraints::new(MachineTime::from_ticks(20)),
                20,
                |_| None,
                false,
                None,
                &mut written,
            )
            .unwrap();

        assert!(completed.tstates_completed > 0);
        assert_eq!(machine.memory().read(0xC000), BusRead::Driven(0x5A));
    }
    #[test]
    fn software_modeled_wait_admits_bf_status_read_but_keeps_unsupported_fffc_bits_blocked() {
        // IN A, ($BF) is admitted by the SMS1 software-compatibility registry.
        let mut bf_machine = synthetic_machine_with_context(
            vec![0xDB, 0xBF],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        assert_eq!(run_fixture_instruction(&mut bf_machine), 0xDB);
        assert_eq!(bf_machine.bridge().cpu().registers().a, 0);

        // LD A, 8; LD ($FFFC), A fails closed because bit 3 selects unsupported SRAM.
        let mut written = 0usize;
        let mut fffc_machine = synthetic_machine_with_context(
            vec![0x3E, 0x08, 0x32, 0xFC, 0xFF],
            0,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        let fffc_report = fffc_machine
            .run_until_internal_with_wait_mode::<_, false, true>(
                AdvanceConstraints::new(MachineTime::from_ticks(100)),
                30,
                |_| None,
                false,
                None,
                &mut written,
            )
            .unwrap();
        assert!(matches!(
            fffc_report.stop_reason,
            SmsCpuRunStopReason::BlockUnresolved {
                reason: MachineStepBlockReason::MapperWriteAuthorizationMissing
            }
        ));
    }
    #[test]
    fn sms1_profile_executes_im1_intack_without_clearing_external_int_level() {
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.iff1 = true;
        architectural_state.iff2 = true;
        architectural_state.interrupt_mode = Z80InterruptMode::Mode1;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            vec![0x00],
            0,
            Z80Registers {
                pc: 0x0000,
                sp: 0xD000,
                r: 0xFE,
                i: 0x12,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
            architectural_state,
        );
        let authorization = machine
            .resolve_interrupt_acknowledge_authorization(1)
            .unwrap();
        assert_eq!(
            authorization.effect_disposition(),
            sun_device_contracts::InterruptAcknowledgeEffectDisposition::None
        );
        assert!(
            machine
                .resolve_interrupt_acknowledge_authorization(0)
                .is_err()
        );
        machine.bridge.set_interrupt_lines(true, false);

        assert_eq!(run_fixture_instruction(&mut machine), 0x00);
        assert!(
            machine
                .bridge
                .cpu()
                .architectural_state()
                .int_accept_pending
        );
        let pc_after_instruction = machine.bridge.cpu().registers().pc;
        let r_after_instruction = machine.bridge.cpu().registers().r;
        machine.begin_instruction().unwrap();

        for _ in 0..6 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted { .. }
            ));
        }
        assert_eq!(machine.bridge.cpu().registers().pc, pc_after_instruction);
        assert_eq!(
            machine.bridge.cpu().registers().r,
            (r_after_instruction & 0x80) | (r_after_instruction.wrapping_add(1) & 0x7F)
        );
        assert!(
            machine
                .bridge
                .cpu()
                .architectural_state()
                .interrupt_lines
                .int_level
        );
        assert_eq!(
            machine.bridge.cpu().next_action().unwrap(),
            Z80Action::InternalTState {
                opcode: 0xFF,
                phase: sun_z80_core::InternalTStatePhase::T5,
            }
        );
        assert!(matches!(
            fixture_step_supported(&mut machine),
            MachineStepOutcome::TStateCompleted {
                action: Z80Action::InternalTState { .. },
                ..
            }
        ));
        for _ in 0..6 {
            assert!(matches!(
                fixture_step_supported(&mut machine),
                MachineStepOutcome::TStateCompleted {
                    action: Z80Action::MemoryWrite(_),
                    ..
                }
            ));
        }
        assert_eq!(machine.bridge.cpu().registers().pc, 0x0038);
        assert_eq!(machine.bridge.cpu().registers().sp, 0xCFFE);
        assert_eq!(
            machine.memory().read(0xCFFF),
            BusRead::Driven((pc_after_instruction >> 8) as u8)
        );
        assert_eq!(
            machine.memory().read(0xCFFE),
            BusRead::Driven(pc_after_instruction as u8)
        );
        assert_eq!(
            machine.bridge.cpu().next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0xFF }
        );
    }

    #[test]
    fn sms1_profile_blocks_im0_intack_before_chronos_grant_without_mutation() {
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.iff1 = true;
        architectural_state.iff2 = true;
        architectural_state.interrupt_mode = Z80InterruptMode::Mode0;
        let mut machine = synthetic_machine_with_context_and_architectural_state(
            vec![0x00],
            0,
            Z80Registers {
                pc: 0x0000,
                sp: 0xD000,
                r: 0xFE,
                ..Z80Registers::default()
            },
            software_compatibility_context(),
            architectural_state,
        );
        assert!(
            machine
                .resolve_interrupt_acknowledge_authorization(0)
                .is_err()
        );
        machine.bridge.set_interrupt_lines(true, false);
        assert_eq!(run_fixture_instruction(&mut machine), 0x00);
        assert!(
            machine
                .bridge
                .cpu()
                .architectural_state()
                .int_accept_pending
        );

        machine.begin_instruction().unwrap();
        let before_cpu = machine.bridge.cpu().snapshot();
        let before_time = machine.current_time();
        let outcome = fixture_step_supported(&mut machine);

        assert_eq!(
            outcome,
            MachineStepOutcome::BlockUnresolved {
                reason: MachineStepBlockReason::InterruptAcknowledgeAuthorizationMissing,
            }
        );
        assert_eq!(machine.current_time(), before_time);
        assert_eq!(machine.bridge.cpu().snapshot(), before_cpu);
        assert!(matches!(
            machine.bridge.cpu().next_action(),
            Ok(Z80Action::InterruptAcknowledge(pins))
                if pins.interrupt_mode == Z80InterruptMode::Mode0
                    && pins.phase == InterruptAcknowledgePhase::T1
        ));
    }

    fn run_instruction_one_tstate_horizons(machine: &mut SmsMachine) -> u8 {
        machine.begin_instruction().unwrap();
        loop {
            let action = machine.bridge().cpu().next_action().unwrap();
            if let Z80Action::InstructionBoundary { opcode } = action {
                assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                return opcode;
            }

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
                Z80Action::IoRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                Z80Action::IoWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                Z80Action::InterruptAcknowledge(pins) if pins.wait_sample => {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                }
                _ => None,
            };
            let next_tick = machine.current_time().ticks() + 1;
            let outcome = machine
                .step_tstate(
                    AdvanceConstraints::new(MachineTime::from_ticks(next_tick)),
                    wait_input,
                )
                .unwrap();
            assert!(
                matches!(outcome, MachineStepOutcome::TStateCompleted { .. }),
                "one-T-state horizon did not complete exactly one action: {outcome:?}"
            );

            if matches!(
                action,
                Z80Action::MemoryRead(_)
                    | Z80Action::MemoryWrite(_)
                    | Z80Action::IoRead(_)
                    | Z80Action::IoWrite(_)
            ) {
                let snapshot = machine.bridge().snapshot();
                let restored = Z80ChronosBridge::restore(snapshot)
                    .expect("in-flight CPU/bus cursor must restore atomically");
                assert_eq!(restored.snapshot(), snapshot);
            }
        }
    }

    #[test]
    fn ed_in_a_c_uses_real_sms_controller_io_across_one_tstate_horizons() {
        let make_machine = || {
            synthetic_machine_with_context(
                vec![0xED, 0x78], // IN A,(C)
                0,
                Z80Registers {
                    bc: 0x00DC,
                    ..Z80Registers::default()
                },
                software_compatibility_context(),
            )
        };
        let input = SmsControllerInput {
            player1_up: true,
            player1_button_2: true,
            player2_down: true,
            player2_button_1: true,
            ..SmsControllerInput::default()
        };

        let mut continuous = make_machine();
        continuous.set_controller_input(input);
        assert_eq!(run_fixture_instruction(&mut continuous), 0x78);

        let mut partitioned = make_machine();
        partitioned.set_controller_input(input);
        assert_eq!(run_instruction_one_tstate_horizons(&mut partitioned), 0x78);

        assert_eq!(partitioned.current_time(), continuous.current_time());
        assert_eq!(
            partitioned.bridge().cpu().snapshot(),
            continuous.bridge().cpu().snapshot()
        );
        assert_eq!(
            partitioned.bridge().adapter().snapshot(),
            continuous.bridge().adapter().snapshot()
        );
        assert_eq!(partitioned.psg().snapshot(), continuous.psg().snapshot());
        assert_eq!(partitioned.bridge().cpu().registers().a, 0x5E);

        let terminal = partitioned
            .bridge()
            .adapter()
            .snapshot()
            .terminal
            .expect("ED IN must leave a terminal bus receipt");
        assert_eq!(terminal.operation(), sun_bus_core::BusOperation::IoRead);
        assert_eq!(terminal.sampled_value(0), Some(0x5E));
        assert!(!partitioned.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn ed_out_c_a_commits_real_sms_psg_write_exactly_once_across_horizons() {
        let make_machine = || {
            synthetic_machine_with_context(
                vec![0xED, 0x79], // OUT (C),A
                0,
                Z80Registers {
                    a: 0x90,
                    bc: 0x007F,
                    ..Z80Registers::default()
                },
                software_compatibility_context(),
            )
        };

        let mut continuous = make_machine();
        assert_eq!(run_fixture_instruction(&mut continuous), 0x79);

        let mut partitioned = make_machine();
        assert_eq!(run_instruction_one_tstate_horizons(&mut partitioned), 0x79);

        assert_eq!(partitioned.current_time(), continuous.current_time());
        assert_eq!(
            partitioned.bridge().cpu().snapshot(),
            continuous.bridge().cpu().snapshot()
        );
        assert_eq!(
            partitioned.bridge().adapter().snapshot(),
            continuous.bridge().adapter().snapshot()
        );
        assert_eq!(partitioned.psg().snapshot(), continuous.psg().snapshot());
        assert_eq!(partitioned.psg().attenuation()[0], 0);

        let terminal = partitioned
            .bridge()
            .adapter()
            .snapshot()
            .terminal
            .expect("ED OUT must leave a terminal bus receipt");
        assert_eq!(terminal.operation(), sun_bus_core::BusOperation::IoWrite);
        assert!(terminal.is_committed(0));
        assert!(terminal.commit_effect_id(0).is_some());
        assert!(!partitioned.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn memory_read_and_write_use_real_sms_bus_across_one_tstate_horizons() {
        let registers = Z80Registers {
            a: 0x5A,
            bc: 0x7F00,
            hl: 0xC000,
            ..Z80Registers::default()
        };
        let make_machine = || synthetic_machine_with(vec![0x04, 0x77, 0x7E], 0, registers);

        let mut continuous = make_machine();
        let mut partitioned = make_machine();

        // INC B: execute a register-only BASE operation through the real
        // SmsMachine/CHRONOS path before exercising memory transactions.
        assert_eq!(run_fixture_instruction(&mut continuous), 0x04);
        assert_eq!(run_instruction_one_tstate_horizons(&mut partitioned), 0x04);
        assert_eq!(continuous.bridge().cpu().registers().bc >> 8, 0x80);
        assert_eq!(partitioned.bridge().cpu().registers().bc >> 8, 0x80);
        assert_eq!(
            partitioned.bridge().cpu().snapshot(),
            continuous.bridge().cpu().snapshot()
        );
        assert_eq!(partitioned.current_time(), continuous.current_time());

        // LD (HL),A: the RAM mutation must occur once, at the authorized
        // write commit, even when every CHRONOS horizon ends after one T-state.
        assert_eq!(run_fixture_instruction(&mut continuous), 0x77);
        assert_eq!(run_instruction_one_tstate_horizons(&mut partitioned), 0x77);
        assert_eq!(continuous.memory().read(0xC000), BusRead::Driven(0x5A));
        assert_eq!(partitioned.memory().read(0xC000), BusRead::Driven(0x5A));

        let continuous_write_receipt = continuous
            .bridge()
            .adapter()
            .snapshot()
            .terminal
            .expect("continuous memory write must produce a terminal receipt");
        let partitioned_write_receipt = partitioned
            .bridge()
            .adapter()
            .snapshot()
            .terminal
            .expect("partitioned memory write must produce a terminal receipt");
        assert!(continuous_write_receipt.is_committed(0));
        assert!(partitioned_write_receipt.is_committed(0));
        assert_eq!(continuous_write_receipt, partitioned_write_receipt);

        // LD A,(HL): sample the value through the same real adapter path and
        // compare the final CPU, bus, memory, PSG and CHRONOS states.
        assert_eq!(run_fixture_instruction(&mut continuous), 0x7E);
        assert_eq!(run_instruction_one_tstate_horizons(&mut partitioned), 0x7E);
        assert_eq!(continuous.bridge().cpu().registers().a, 0x5A);
        assert_eq!(partitioned.bridge().cpu().registers().a, 0x5A);
        assert_eq!(continuous.memory().read(0xC000), BusRead::Driven(0x5A));
        assert_eq!(partitioned.memory().read(0xC000), BusRead::Driven(0x5A));
        assert_eq!(partitioned.current_time(), continuous.current_time());
        assert_eq!(
            partitioned.bridge().cpu().snapshot(),
            continuous.bridge().cpu().snapshot()
        );
        assert_eq!(
            partitioned.bridge().adapter().snapshot(),
            continuous.bridge().adapter().snapshot()
        );
        assert_eq!(partitioned.psg().snapshot(), continuous.psg().snapshot());

        let read_receipt = partitioned
            .bridge()
            .adapter()
            .snapshot()
            .terminal
            .expect("memory read must leave a terminal bus receipt");
        assert_eq!(
            read_receipt.operation(),
            sun_bus_core::BusOperation::MemoryRead
        );
        assert_eq!(read_receipt.sampled_value(0), Some(0x5A));
        assert!(!partitioned.bridge().adapter().has_pending_transaction());
    }

    #[test]
    fn chronos_m_cycle_fast_path_matches_single_tstate_stepping_bit_for_bit() {
        // Exercises M1 (4T), 3T MemoryRead (LD A,n / LD HL,nn / LD A,(HL)),
        // enabled System RAM MemoryWrite (LD (HL),A), 4T MemoryRead (INC (HL)),
        // and InternalTState (DJNZ) under sms1-ntsc-japan software WAIT + PSG.
        let program: &[u8] = &[
            0x21, 0x00, 0xC0, // LD HL,$C000
            0x3E, 0x41, // LD A,$41
            0x77, // LD (HL),A
            0x34, // INC (HL) -> 4T MemoryRead + MemoryWrite
            0x7E, // LD A,(HL)
            0x06, 0x03, // LD B,3
            0x10, 0xFE, // DJNZ -2 (taken twice, not taken once)
            0x00, // NOP
        ];
        let make_machine = || {
            let mut rom = vec![0; 8 * 0x4000];
            rom[..program.len()].copy_from_slice(program);
            let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
            let memory = SmsMemory::new(
                cartridge,
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
            );
            let vdp = SmsVdp::new(sun_sms_vdp::SmsVdpInitialState {
                part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
                registers: [0; sun_sms_vdp::REGISTER_COUNT],
                vram: Box::new([0; sun_sms_vdp::VRAM_BYTES]),
                cram: [0; sun_sms_vdp::CRAM_BYTES],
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
            let psg = SmsPsg::new(sun_sms_psg::SmsPsgSnapshotV1 {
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
                noise_clock_model: sun_sms_psg::NoiseClockModel::SmsPowerCounterObservation,
                tone_counter_write_policy:
                    sun_sms_psg::ToneCounterWritePolicy::PreserveCurrentCounter,
                noise_divider_write_policy:
                    sun_sms_psg::NoiseDividerWritePolicy::PreserveCurrentPhase,
                tone2_noise_clock_policy: sun_sms_psg::Tone2NoiseClockPolicy::BlockUnresolved,
            })
            .unwrap();
            SmsMachine::new_with_architectural_state(
                software_compatibility_context(),
                ClockDomain::new(ClockRatio::new(1, 3).unwrap(), MachineTime::ZERO),
                Z80Registers::default(),
                Z80ArchitecturalState::synthetic_zeroed(),
                memory,
                vdp,
                psg,
            )
        };

        let total_tstates: u64 = 96;
        let mut fast = make_machine();
        let fast_target = MachineTime::from_ticks(u128::from(total_tstates) * 3);
        let fast_report = fast
            .run_sms_until_with_audio_policy_and_software_wait(
                AdvanceConstraints::new(fast_target),
                total_tstates,
                sun_audio_policy::AudioProcessingMode::Enabled,
            )
            .unwrap();
        assert_eq!(fast_report.tstates_completed, total_tstates);
        assert_eq!(fast.current_time(), fast_target);
        assert_eq!(fast.bridge().cpu().registers().a, 0x42);
        assert_eq!(fast.memory().read(0xC000), BusRead::Driven(0x42));

        // Compare against chunked stepping where every chunk is 1, 2, 3, 5, or 7
        // T-states (forcing single-T-state fallback at every phase boundary).
        for chunk_tstates in [1_u64, 2, 3, 5, 7] {
            let mut stepped = make_machine();
            let mut done = 0_u64;
            while done < total_tstates {
                let step = chunk_tstates.min(total_tstates - done);
                let target = MachineTime::from_ticks(u128::from(done + step) * 3);
                let report = stepped
                    .run_sms_until_with_audio_policy_and_software_wait(
                        AdvanceConstraints::new(target),
                        step,
                        sun_audio_policy::AudioProcessingMode::Enabled,
                    )
                    .unwrap();
                assert_eq!(report.tstates_completed, step);
                done += step;
            }
            assert_eq!(
                stepped.bridge().snapshot(),
                fast.bridge().snapshot(),
                "bridge snapshot diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.psg().snapshot(),
                fast.psg().snapshot(),
                "psg snapshot diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.vdp().snapshot(),
                fast.vdp().snapshot(),
                "vdp snapshot diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.memory().read(0xC000),
                fast.memory().read(0xC000),
                "memory diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.performance_counters(),
                fast.performance_counters(),
                "performance counters diverged for chunk_tstates={chunk_tstates}"
            );
        }
    }

    #[test]
    fn chronos_io_write_fast_path_matches_single_tstate_stepping_bit_for_bit() {
        // Exercises uninterrupted 4T IoWrite fast path for VdpControl ($BF) and
        // VdpData ($BE), including OUT (n),A and OTIR block transfers to VRAM.
        let program: &[u8] = &[
            0x3E, 0x00, // LD A,$00 (VRAM address low)
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0x40, // LD A,$40 (VRAM write command, addr $0000)
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0x5A, // LD A,$5A
            0xD3, 0xBE, // OUT ($BE),A -> VRAM[$0000] = $5A
            0x21, 0x00, 0x00, // LD HL,$0000
            0x0E, 0xBE, // LD C,$BE (VdpData)
            0x06, 0x04, // LD B,4
            0xED, 0xB3, // OTIR -> writes 4 bytes to VRAM[$0001..=$0004]
            0x00, // NOP
        ];
        let make_machine = || {
            let mut rom = vec![0; 8 * 0x4000];
            rom[..program.len()].copy_from_slice(program);
            let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
            let memory = SmsMemory::new(
                cartridge,
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
            );
            let vdp = SmsVdp::new(sun_sms_vdp::SmsVdpInitialState {
                part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
                registers: [0; sun_sms_vdp::REGISTER_COUNT],
                vram: Box::new([0; sun_sms_vdp::VRAM_BYTES]),
                cram: [0; sun_sms_vdp::CRAM_BYTES],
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
            let psg = SmsPsg::new(sun_sms_psg::SmsPsgSnapshotV1 {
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
                noise_clock_model: sun_sms_psg::NoiseClockModel::SmsPowerCounterObservation,
                tone_counter_write_policy:
                    sun_sms_psg::ToneCounterWritePolicy::PreserveCurrentCounter,
                noise_divider_write_policy:
                    sun_sms_psg::NoiseDividerWritePolicy::PreserveCurrentPhase,
                tone2_noise_clock_policy: sun_sms_psg::Tone2NoiseClockPolicy::BlockUnresolved,
            })
            .unwrap();
            SmsMachine::new_with_architectural_state(
                software_compatibility_context(),
                ClockDomain::new(ClockRatio::new(1, 3).unwrap(), MachineTime::ZERO),
                Z80Registers::default(),
                Z80ArchitecturalState::synthetic_zeroed(),
                memory,
                vdp,
                psg,
            )
        };

        let total_tstates: u64 = 160;
        let mut fast = make_machine();
        let fast_target = MachineTime::from_ticks(u128::from(total_tstates) * 3);
        let fast_report = fast
            .run_sms_until_with_audio_policy_and_software_wait(
                AdvanceConstraints::new(fast_target),
                total_tstates,
                sun_audio_policy::AudioProcessingMode::Enabled,
            )
            .unwrap();
        assert_eq!(fast_report.tstates_completed, total_tstates);
        assert_eq!(fast.vdp().vram()[0], 0x5A);
        assert_eq!(&fast.vdp().vram()[1..5], &program[0..4]);
        assert_eq!(fast.performance_counters().io_write_transactions, 7);

        for chunk_tstates in [1_u64, 2, 3, 5, 7] {
            let mut stepped = make_machine();
            let mut done = 0_u64;
            while done < total_tstates {
                let step = chunk_tstates.min(total_tstates - done);
                let target = MachineTime::from_ticks(u128::from(done + step) * 3);
                let report = stepped
                    .run_sms_until_with_audio_policy_and_software_wait(
                        AdvanceConstraints::new(target),
                        step,
                        sun_audio_policy::AudioProcessingMode::Enabled,
                    )
                    .unwrap();
                assert_eq!(report.tstates_completed, step);
                done += step;
            }
            assert_eq!(
                stepped.bridge().snapshot(),
                fast.bridge().snapshot(),
                "bridge snapshot diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.psg().snapshot(),
                fast.psg().snapshot(),
                "psg snapshot diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.vdp().snapshot(),
                fast.vdp().snapshot(),
                "vdp snapshot diverged for chunk_tstates={chunk_tstates}"
            );
            assert_eq!(
                stepped.performance_counters(),
                fast.performance_counters(),
                "performance counters diverged for chunk_tstates={chunk_tstates}"
            );
        }
    }

    #[test]
    fn sega_scope_3d_shutter_latches_fff8_to_fffb_and_survives_snapshot() {
        // LD A,$01; LD ($FFF8),A; LD A,$00; LD ($FFFB),A; LD A,$01; LD ($FFF9),A; HALT
        let program: &[u8] = &[
            0x3E, 0x01, 0x32, 0xF8, 0xFF, 0x3E, 0x00, 0x32, 0xFB, 0xFF, 0x3E, 0x01, 0x32, 0xF9,
            0xFF, 0x76,
        ];
        let mut rom = vec![0x00; 0x8000];
        rom[..program.len()].copy_from_slice(program);
        let mut machine = synthetic_machine_with_context(
            rom,
            0x00,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        assert_eq!(machine.sega_scope_eye(), SegaScopeEye::Right);
        assert_eq!(machine.sega_scope_shutter_writes(), 0);

        machine
            .run_sms_until_with_audio_policy(
                AdvanceConstraints::new(MachineTime::from_ticks(10_000)),
                128,
                sun_audio_policy::AudioProcessingMode::Disabled,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::External,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        assert_eq!(machine.sega_scope_eye(), SegaScopeEye::Left);
        assert_eq!(machine.sega_scope_shutter_writes(), 3);
        // System RAM mirror $DFF8/$DFF9/$DFFB must still preserve the written bytes.
        assert_eq!(machine.memory().system_ram()[0x1FF8], 0x01);
        assert_eq!(machine.memory().system_ram()[0x1FFB], 0x00);
        assert_eq!(machine.memory().system_ram()[0x1FF9], 0x01);

        let snap = machine.snapshot().unwrap();
        let mut restored = synthetic_machine_with_context(
            {
                let mut r = vec![0x00; 0x8000];
                r[..program.len()].copy_from_slice(program);
                r
            },
            0x00,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        restored.restore_snapshot(&snap).unwrap();
        assert_eq!(restored.sega_scope_eye(), SegaScopeEye::Left);
        assert_eq!(restored.sega_scope_shutter_writes(), 3);
    }

    #[test]
    fn light_phaser_detects_bright_scanline_drives_th_latches_h_counter_and_survives_snapshot() {
        // IN A,($DC); LD ($C000),A; IN A,($DD); LD ($C001),A; IN A,($7F); LD ($C002),A; HALT
        let program: &[u8] = &[
            0xDB, 0xDC, 0x32, 0x00, 0xC0, 0xDB, 0xDD, 0x32, 0x01, 0xC0, 0xDB, 0x7F, 0x32, 0x02,
            0xC0, 0x76,
        ];
        let mut rom = vec![0x00; 0x8000];
        rom[..program.len()].copy_from_slice(program);
        let mut machine = synthetic_machine_with_context(
            rom.clone(),
            0x00,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        machine.set_light_phaser_input(SmsLightPhaserInput {
            enabled: true,
            x: 100,
            y: 60,
            trigger: true,
        });

        // Dark scanline at aimed Y must NOT trigger TH low or latch H-counter.
        let dark_line = [sun_sms_vdp::Sms1RgbColor {
            red: 0,
            green: 0,
            blue: 0,
        }; 256];
        machine.evaluate_light_phaser_scanline(60, &dark_line);
        assert!(!machine.light_phaser_th_low());
        assert_eq!(machine.latched_h_counter(), 0);

        // Bright pixel at aimed (100, 60) must pull TH low and latch H-counter = (100 + 28) >> 1 = 64.
        let mut bright_line = [sun_sms_vdp::Sms1RgbColor {
            red: 0,
            green: 0,
            blue: 0,
        }; 256];
        bright_line[100] = sun_sms_vdp::Sms1RgbColor {
            red: 255,
            green: 255,
            blue: 255,
        };
        machine.evaluate_light_phaser_scanline(60, &bright_line);
        assert!(machine.light_phaser_th_low());
        assert_eq!(machine.latched_h_counter(), 64);

        machine
            .run_sms_until_with_audio_policy(
                AdvanceConstraints::new(MachineTime::from_ticks(10_000)),
                128,
                sun_audio_policy::AudioProcessingMode::Disabled,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::External,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        // Port $DC bit 4 (TL trigger) is cleared (active-low).
        assert_eq!(machine.memory().system_ram()[0] & 0x10, 0x00);
        // Port $DD bit 6 (TH light sensor) is cleared (active-low).
        assert_eq!(machine.memory().system_ram()[1] & 0x40, 0x00);
        // Port $7F (H-counter) returns latched 64 and increments dynamic read counter.
        assert_eq!(machine.memory().system_ram()[2], 64);
        assert_eq!(machine.light_phaser_h_counter_reads(), 1);

        // Snapshot/restore preserves Light Phaser optical and latched H-counter state.
        let snap = machine.snapshot().unwrap();
        let mut restored = synthetic_machine_with_context(
            rom,
            0x00,
            Z80Registers::default(),
            software_compatibility_context(),
        );
        restored.restore_snapshot(&snap).unwrap();
        assert_eq!(restored.latched_h_counter(), 64);
        // After executing the 128-T-state block above, the 64-T-state per-scanline TH
        // pulse has cleanly returned HIGH (1), matching real CRT beam behavior so
        // multi-sample Light Phaser polling loops can sample every lit scanline.
        assert!(!restored.light_phaser_th_low());
        assert_eq!(restored.light_phaser_input().x, 100);
        assert_eq!(restored.light_phaser_input().y, 60);
        assert!(restored.light_phaser_input().trigger);
        restored.evaluate_light_phaser_scanline(61, &bright_line);
        assert!(restored.light_phaser_th_low());
        restored.clear_light_phaser_th();
        assert!(!restored.light_phaser_th_low());
    }
}
