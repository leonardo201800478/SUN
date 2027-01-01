//! Versioned, composed snapshot/restore for SMS machine-owned state.
//!
//! The snapshot is process-local and intentionally retains opaque I/O
//! authorizations. Mapper authorizations are represented by their transaction
//! intent and reissued after memory-generation fencing during restore.

use super::*;
use sun_bus_core::BusOperation;
use sun_sms_memory::{SmsMemorySnapshot, SmsMemorySnapshotError};
use sun_sms_psg::SmsPsgSnapshotV1;
use sun_sms_vdp::SmsVdpSnapshotV3;
use sun_sms_ym2413::{SmsYm2413, SmsYm2413SnapshotV1, Ym2413Error};
use sun_z80_chronos_bridge::Z80ChronosBridgeSnapshot;

pub const SMS_MACHINE_SNAPSHOT_VERSION: u16 = 3;
pub const SMS_MACHINE_CONTEXT_AUTHORITY_SNAPSHOT_VERSION: u16 = 1;

/// Snapshot of the reset-generation allocator owned by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsMachineContextAuthoritySnapshot {
    version: u16,
    z80_owner: u64,
    next_generation: Option<u64>,
}

impl SmsMachineContextAuthoritySnapshot {
    pub const fn version(self) -> u16 {
        self.version
    }

    pub const fn z80_owner(self) -> u64 {
        self.z80_owner
    }

    pub const fn next_generation(self) -> Option<u64> {
        self.next_generation
    }
}

impl SmsMachineContextAuthority {
    /// Capture the owner and monotonic generation allocator without exposing
    /// mutable authority state.
    pub const fn snapshot(&self) -> SmsMachineContextAuthoritySnapshot {
        SmsMachineContextAuthoritySnapshot {
            version: SMS_MACHINE_CONTEXT_AUTHORITY_SNAPSHOT_VERSION,
            z80_owner: self.z80_owner,
            next_generation: self.next_generation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SmsMachineContextSnapshot {
    profile: ProfileIdentity,
    device_model: DeviceModelIdentity,
    hardware: DeviceIdentity,
    sms_hardware_profile: Option<SmsHardwareProfileIdentity>,
    z80_owner: u64,
    generation: u64,
}

impl From<&SmsMachineContext> for SmsMachineContextSnapshot {
    fn from(context: &SmsMachineContext) -> Self {
        Self {
            profile: context.profile,
            device_model: context.device_model,
            hardware: context.hardware,
            sms_hardware_profile: context.sms_hardware_profile,
            z80_owner: context.z80_owner,
            generation: context.generation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingMapperWriteSnapshot {
    transaction_id: u64,
    address: u16,
    value: u8,
    effect_id: u64,
    authorization_generation: u64,
}

/// Complete mutable state owned by one SMS machine, composed from the local
/// CPU/bridge, memory, VDP and PSG snapshot contracts.
#[derive(Debug, Clone)]
pub struct SmsMachineSnapshotV3 {
    version: u16,
    context: SmsMachineContextSnapshot,
    bridge: Z80ChronosBridgeSnapshot,
    memory: SmsMemorySnapshot,
    vdp: SmsVdpSnapshotV3,
    psg: SmsPsgSnapshotV1,
    ym2413: Option<SmsYm2413SnapshotV1>,
    fm_mode: FmDeviceMode,
    fm_audio_control: u8,
    fm_usage: FmUsageObservation,
    controller_port_3f: u8,
    sdsc_data_capture: Vec<u8>,
    sdsc_last_control: u8,
    sdsc_finished: bool,
    last_memory_sampled_byte: u8,
    controller_input: SmsControllerInput,
    light_phaser: SmsLightPhaserState,
    active_instruction_id: Option<u64>,
    pending_wait_sample: Option<WaitSampleInput>,
    wait_sample_cursor: Option<WaitSampleCursor>,
    vdp_raster_cursor: Option<SmsVdpRasterCursor>,
    last_vdp_boundary_at: Option<MachineTime>,
    software_raster_driver: Option<SmsSoftwareRasterDriver>,
    pending_io_write_authorization: Option<PendingIoWriteAuthorization>,
    pending_io_read_authorization: Option<PendingIoReadAuthorization>,
    pending_mapper_write: Option<PendingMapperWriteSnapshot>,
    last_mapper_write_receipt: Option<SegaMapperWriteReceipt>,
    #[cfg(test)]
    io_commit_authorization: Option<IoCommitAuthorization>,
}

impl SmsMachineSnapshotV3 {
    pub const fn version(&self) -> u16 {
        self.version
    }

    pub const fn active_instruction_id(&self) -> Option<u64> {
        self.active_instruction_id
    }

    pub const fn context_owner(&self) -> u64 {
        self.context.z80_owner
    }

    pub const fn context_generation(&self) -> u64 {
        self.context.generation
    }

    pub const fn vdp_raster_cursor(&self) -> Option<SmsVdpRasterCursor> {
        self.vdp_raster_cursor
    }

    pub const fn memory(&self) -> &SmsMemorySnapshot {
        &self.memory
    }

    pub const fn vdp(&self) -> &SmsVdpSnapshotV3 {
        &self.vdp
    }

    pub const fn psg(&self) -> &SmsPsgSnapshotV1 {
        &self.psg
    }

    pub const fn ym2413(&self) -> Option<&SmsYm2413SnapshotV1> {
        self.ym2413.as_ref()
    }

    pub const fn fm_audio_control(&self) -> u8 {
        self.fm_audio_control
    }

    pub const fn fm_mode(&self) -> FmDeviceMode {
        self.fm_mode
    }

    pub const fn fm_usage_observation(&self) -> FmUsageObservation {
        self.fm_usage
    }

    pub const fn controller_input(&self) -> SmsControllerInput {
        self.controller_input
    }

    pub fn sdsc_data_capture(&self) -> &[u8] {
        &self.sdsc_data_capture
    }

    pub const fn sdsc_last_control(&self) -> u8 {
        self.sdsc_last_control
    }

    pub const fn sdsc_finished(&self) -> bool {
        self.sdsc_finished
    }

    pub const fn last_memory_sampled_byte(&self) -> u8 {
        self.last_memory_sampled_byte
    }

    pub const fn bridge(&self) -> Z80ChronosBridgeSnapshot {
        self.bridge
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsMachineSnapshotError {
    UnsupportedVersion { found: u16 },
    ContextMismatch,
    Bridge(BridgeError),
    Memory(SmsMemorySnapshotError),
    Vdp(sun_sms_vdp::VdpError),
    Psg(sun_sms_psg::PsgError),
    Ym2413(Ym2413Error),
    PendingIoAuthorizationMismatch,
    PendingMapperAuthorizationMismatch,
    WaitCursorMismatch,
    RasterStateMismatch,
}

impl core::fmt::Display for SmsMachineSnapshotError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsMachineSnapshotError {}

impl From<BridgeError> for SmsMachineSnapshotError {
    fn from(value: BridgeError) -> Self {
        Self::Bridge(value)
    }
}

impl From<SmsMemorySnapshotError> for SmsMachineSnapshotError {
    fn from(value: SmsMemorySnapshotError) -> Self {
        Self::Memory(value)
    }
}

impl SmsMachine {
    /// Capture all machine-owned state. The returned value is versioned and
    /// process-local; immutable ROM/BIOS images remain external and media-bound.
    pub fn snapshot(&self) -> Result<SmsMachineSnapshotV3, SmsMachineSnapshotError> {
        let pending_mapper_write =
            self.pending_mapper_write_authorization
                .map(|pending| PendingMapperWriteSnapshot {
                    transaction_id: pending.transaction_id,
                    address: pending.address,
                    value: pending.value,
                    effect_id: pending.effect_id,
                    authorization_generation: pending.authorization.generation(),
                });
        let snapshot = SmsMachineSnapshotV3 {
            version: SMS_MACHINE_SNAPSHOT_VERSION,
            context: SmsMachineContextSnapshot::from(&self.context),
            bridge: self.bridge.snapshot(),
            memory: self.memory.snapshot(),
            vdp: self.vdp.snapshot(),
            psg: self.psg.snapshot(),
            ym2413: self.ym2413.map(|ym| ym.snapshot()),
            fm_mode: self.fm_mode,
            fm_audio_control: self.fm_audio_control,
            fm_usage: self.fm_usage,
            controller_port_3f: self.controller_port_3f,
            sdsc_data_capture: self.sdsc_data_capture.clone(),
            sdsc_last_control: self.sdsc_last_control,
            sdsc_finished: self.sdsc_finished,
            last_memory_sampled_byte: self.last_memory_sampled_byte,
            controller_input: self.controller_input,
            light_phaser: self.light_phaser,
            active_instruction_id: self.active_instruction_id,
            pending_wait_sample: self.pending_wait_sample,
            wait_sample_cursor: self.wait_sample_cursor,
            vdp_raster_cursor: self.vdp_raster_cursor,
            last_vdp_boundary_at: self.last_vdp_boundary_at,
            software_raster_driver: self.software_raster_driver,
            pending_io_write_authorization: self.pending_io_write_authorization,
            pending_io_read_authorization: self.pending_io_read_authorization,
            pending_mapper_write,
            last_mapper_write_receipt: self.last_mapper_write_receipt,
            #[cfg(test)]
            io_commit_authorization: self.io_commit_authorization,
        };
        self.validate_snapshot(&snapshot)?;
        Ok(snapshot)
    }

    /// Validate every participant and cross-ledger relation without mutation.
    /// Runtime restore calls this before validating its own frame assembler.
    pub fn validate_snapshot(
        &self,
        snapshot: &SmsMachineSnapshotV3,
    ) -> Result<(), SmsMachineSnapshotError> {
        if snapshot.version != SMS_MACHINE_SNAPSHOT_VERSION {
            return Err(SmsMachineSnapshotError::UnsupportedVersion {
                found: snapshot.version,
            });
        }
        if snapshot.context != SmsMachineContextSnapshot::from(&self.context) {
            return Err(SmsMachineSnapshotError::ContextMismatch);
        }

        let staged_bridge = Z80ChronosBridge::restore(snapshot.bridge)?;
        let bridge_state = staged_bridge.snapshot();
        if bridge_state.cpu().owner != snapshot.context.z80_owner
            || bridge_state.cpu().generation != snapshot.context.generation
            || bridge_state.adapter().owner != snapshot.context.z80_owner
            || bridge_state.adapter().generation != snapshot.context.generation
        {
            return Err(SmsMachineSnapshotError::ContextMismatch);
        }

        self.memory.validate_snapshot(&snapshot.memory)?;
        if let Some(pending) = snapshot.pending_mapper_write {
            if pending.authorization_generation != snapshot.memory.mapper_write_generation() {
                return Err(SmsMachineSnapshotError::PendingMapperAuthorizationMismatch);
            }
            self.memory.validate_snapshot_mapper_write(
                &snapshot.memory,
                pending.address,
                pending.value,
            )?;
            if !adapter_matches(
                &bridge_state.adapter(),
                pending.transaction_id,
                BusOperation::MemoryWrite,
                pending.address,
                Some(pending.value),
            ) {
                return Err(SmsMachineSnapshotError::PendingMapperAuthorizationMismatch);
            }
        }

        if let Some(pending) = snapshot.pending_io_write_authorization
            && !adapter_matches(
                &bridge_state.adapter(),
                pending.transaction_id,
                BusOperation::IoWrite,
                pending.port_address,
                Some(pending.data),
            )
        {
            return Err(SmsMachineSnapshotError::PendingIoAuthorizationMismatch);
        }
        if let Some(pending) = snapshot.pending_io_read_authorization
            && !adapter_matches(
                &bridge_state.adapter(),
                pending.transaction_id,
                BusOperation::IoRead,
                pending.port_address,
                None,
            )
        {
            return Err(SmsMachineSnapshotError::PendingIoAuthorizationMismatch);
        }

        if let Some(cursor) = snapshot.wait_sample_cursor
            && bridge_state
                .adapter()
                .pending_key
                .is_none_or(|key| key.id != cursor.transaction_id)
        {
            return Err(SmsMachineSnapshotError::WaitCursorMismatch);
        }

        if snapshot.software_raster_driver.is_some() && snapshot.vdp_raster_cursor.is_none()
            || snapshot.last_vdp_boundary_at.is_some() && snapshot.vdp_raster_cursor.is_none()
        {
            return Err(SmsMachineSnapshotError::RasterStateMismatch);
        }

        let mut staged_vdp = self.vdp.clone();
        staged_vdp
            .restore(snapshot.vdp.clone())
            .map_err(SmsMachineSnapshotError::Vdp)?;
        let mut staged_psg = self.psg;
        staged_psg
            .restore(snapshot.psg)
            .map_err(SmsMachineSnapshotError::Psg)?;
        if let Some(ym_snap) = snapshot.ym2413 {
            SmsYm2413::restore(ym_snap).map_err(SmsMachineSnapshotError::Ym2413)?;
        }
        Ok(())
    }

    /// Restore atomically after preflighting all device snapshots and ledgers.
    /// Pending mapper writes receive a fresh authorization bound to the
    /// post-restore memory generation; old opaque credentials are never revived.
    pub fn restore_snapshot(
        &mut self,
        snapshot: &SmsMachineSnapshotV3,
    ) -> Result<(), SmsMachineSnapshotError> {
        self.validate_snapshot(snapshot)?;

        let bridge = Z80ChronosBridge::restore(snapshot.bridge)?;
        let mut vdp = self.vdp.clone();
        vdp.restore(snapshot.vdp.clone())
            .map_err(SmsMachineSnapshotError::Vdp)?;
        let mut psg = self.psg;
        psg.restore(snapshot.psg)
            .map_err(SmsMachineSnapshotError::Psg)?;
        let ym2413 = match snapshot.ym2413 {
            Some(ym_snap) => {
                Some(SmsYm2413::restore(ym_snap).map_err(SmsMachineSnapshotError::Ym2413)?)
            }
            None => None,
        };

        let pending_mapper_write_authorization = self
            .memory
            .restore_snapshot_with_mapper_write(
                &snapshot.memory,
                snapshot
                    .pending_mapper_write
                    .map(|pending| (pending.address, pending.value)),
            )?
            .zip(snapshot.pending_mapper_write)
            .map(|(authorization, pending)| PendingMapperWriteAuthorization {
                transaction_id: pending.transaction_id,
                address: pending.address,
                value: pending.value,
                effect_id: pending.effect_id,
                authorization,
            });

        // All fallible operations are complete. Commit the staged participants
        // and the remaining scalar/opaque machine state together.
        self.bridge = bridge;
        self.vdp = vdp;
        self.psg = psg;
        self.ym2413 = ym2413;
        self.fm_mode = snapshot.fm_mode;
        self.fm_audio_control = snapshot.fm_audio_control;
        self.fm_usage = snapshot.fm_usage;
        self.controller_port_3f = snapshot.controller_port_3f;
        self.sdsc_data_capture = snapshot.sdsc_data_capture.clone();
        self.sdsc_last_control = snapshot.sdsc_last_control;
        self.sdsc_finished = snapshot.sdsc_finished;
        self.last_memory_sampled_byte = snapshot.last_memory_sampled_byte;
        self.controller_input = snapshot.controller_input;
        self.light_phaser = snapshot.light_phaser;
        self.active_instruction_id = snapshot.active_instruction_id;
        self.pending_wait_sample = snapshot.pending_wait_sample;
        self.wait_sample_cursor = snapshot.wait_sample_cursor;
        self.vdp_raster_cursor = snapshot.vdp_raster_cursor;
        self.last_vdp_boundary_at = snapshot.last_vdp_boundary_at;
        self.software_raster_driver = snapshot.software_raster_driver;
        self.pending_io_write_authorization = snapshot.pending_io_write_authorization;
        self.pending_io_read_authorization = snapshot.pending_io_read_authorization;
        self.pending_mapper_write_authorization = pending_mapper_write_authorization;
        self.last_mapper_write_receipt = snapshot.last_mapper_write_receipt;
        // Prefix-family attribution is diagnostic-only and is not snapshotted.
        // Skip the first restored instruction rather than inventing its prefix family.
        self.deep_prefix_state = if self.profile_mode() == ProfileMode::Deep {
            u8::MAX
        } else {
            0
        };
        #[cfg(test)]
        {
            self.io_commit_authorization = snapshot.io_commit_authorization;
        }
        Ok(())
    }
}

fn adapter_matches(
    adapter: &sun_z80_bus_adapter::Z80BusAdapterSnapshot,
    transaction_id: u64,
    operation: BusOperation,
    address: u16,
    write_data: Option<u8>,
) -> bool {
    adapter
        .pending_key
        .is_some_and(|key| key.id == transaction_id)
        && adapter.pending_operation == Some(operation)
        && adapter.pending_address == Some(address)
        && adapter.pending_write_data == write_data
}

#[cfg(test)]
mod tests {
    use super::*;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::DeviceRevision;
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, Tone2NoiseClockPolicy, ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{CRAM_BYTES, REGISTER_COUNT, SmsVdpInitialState, VRAM_BYTES, VdpPartNumber};
    use sun_z80_core::{M1Prefix, Z80ArchitecturalState, Z80ExecutionSnapshot, Z80Registers};

    fn machine(context: SmsMachineContext, memory: SmsMemory) -> SmsMachine {
        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: VdpPartNumber::Sms3155124,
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
            context,
            ClockDomain::new(ClockRatio::new(1, 1).unwrap(), MachineTime::ZERO),
            Z80Registers::default(),
            Z80ArchitecturalState::synthetic_zeroed(),
            memory,
            vdp,
            psg,
        )
    }

    fn context(owner: u64, generation: u64) -> SmsMachineContext {
        SmsMachineContext::new(
            ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms1", DeviceRevision::Unknown).unwrap(),
            owner,
            generation,
        )
        .unwrap()
    }

    fn software_context(owner: u64, generation: u64) -> SmsMachineContext {
        SmsMachineContext::new(
            SMS1_NTSC_JAPAN.profile_identity().unwrap(),
            DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            owner,
            generation,
        )
        .unwrap()
    }

    fn linear_memory(program: &[u8]) -> SmsMemory {
        let mut rom = vec![0; 0x8000];
        rom[..program.len()].copy_from_slice(program);
        SmsMemory::new(
            Cartridge::new_linear(rom).unwrap(),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        )
    }

    fn assert_machine_matches_snapshot(machine: &SmsMachine, snapshot: &SmsMachineSnapshotV3) {
        assert_eq!(
            SmsMachineContextSnapshot::from(&machine.context),
            snapshot.context
        );
        assert_eq!(machine.bridge.snapshot(), snapshot.bridge);
        assert_eq!(machine.memory.snapshot(), snapshot.memory);
        assert_eq!(machine.vdp.snapshot(), snapshot.vdp);
        assert_eq!(machine.psg.snapshot(), snapshot.psg);
        assert_eq!(machine.controller_port_3f, snapshot.controller_port_3f);
        assert_eq!(machine.controller_input, snapshot.controller_input);
        assert_eq!(
            machine.active_instruction_id,
            snapshot.active_instruction_id
        );
        assert_eq!(machine.pending_wait_sample, snapshot.pending_wait_sample);
        assert_eq!(machine.wait_sample_cursor, snapshot.wait_sample_cursor);
        assert_eq!(machine.vdp_raster_cursor, snapshot.vdp_raster_cursor);
        assert_eq!(machine.last_vdp_boundary_at, snapshot.last_vdp_boundary_at);
        assert_eq!(
            machine.software_raster_driver.is_some(),
            snapshot.software_raster_driver.is_some()
        );
        assert_eq!(
            machine.pending_io_write_authorization.is_some(),
            snapshot.pending_io_write_authorization.is_some()
        );
        assert_eq!(
            machine.pending_io_read_authorization.is_some(),
            snapshot.pending_io_read_authorization.is_some()
        );
        assert_eq!(
            machine.pending_mapper_write_authorization.is_some(),
            snapshot.pending_mapper_write.is_some()
        );
        #[cfg(test)]
        assert_eq!(
            machine.io_commit_authorization.is_some(),
            snapshot.io_commit_authorization.is_some()
        );
    }

    #[test]
    fn machine_snapshot_round_trips_all_local_devices_and_controller_state() {
        let mut machine = machine(context(7, 3), linear_memory(&[0x00]));
        machine.controller_port_3f = 0x5A;
        machine.set_controller_input(SmsControllerInput {
            player1_left: true,
            player1_button_1: true,
            player2_right: true,
            ..SmsControllerInput::default()
        });
        machine.memory.write(0xC123, 0x34);
        let snapshot = machine.snapshot().unwrap();
        machine.controller_port_3f = 0xFF;
        machine.set_controller_input(SmsControllerInput::default());
        machine.memory.write(0xC123, 0x99);
        machine.restore_snapshot(&snapshot).unwrap();
        assert_eq!(machine.controller_port_3f, 0x5A);
        assert_eq!(machine.memory.read(0xC123), BusRead::Driven(0x34));
        assert_eq!(machine.bridge.snapshot(), snapshot.bridge());
        assert_eq!(machine.vdp.snapshot(), snapshot.vdp);
        assert_eq!(machine.psg.snapshot(), snapshot.psg);
    }

    #[test]
    fn deep_profile_prefix_attribution_is_invalidated_by_snapshot_restore() {
        let mut source = machine(context(7, 3), linear_memory(&[0x00]));
        source.set_profile_mode(ProfileMode::Deep);
        source.deep_prefix_state = 3;
        let snapshot = source.snapshot().unwrap();

        let mut target = machine(context(7, 3), linear_memory(&[0x00]));
        target.set_profile_mode(ProfileMode::Deep);
        target.deep_prefix_state = 4;
        target.restore_snapshot(&snapshot).unwrap();

        assert_eq!(target.profile_mode(), ProfileMode::Deep);
        assert_eq!(target.deep_prefix_state, u8::MAX);
        target.observe_deep_opcode_sample(0xCB);
        assert_eq!(target.deep_prefix_state, u8::MAX);
    }

    #[test]
    fn incompatible_context_or_media_rejects_machine_restore_without_mutation() {
        let source = machine(context(7, 3), linear_memory(&[0x00]));
        let snapshot = source.snapshot().unwrap();
        let mut target = machine(context(7, 4), linear_memory(&[0x00]));
        let before = target.snapshot().unwrap();
        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMachineSnapshotError::ContextMismatch)
        );
        assert_machine_matches_snapshot(&target, &before);

        let mut different_rom = vec![0; 0x8000];
        different_rom[0] = 0xAA;
        let mut media_target = machine(
            context(7, 3),
            SmsMemory::new(
                Cartridge::new_linear(different_rom).unwrap(),
                MemoryControl::from_port_value(0xAB),
                [0; SYSTEM_RAM_BYTES],
            ),
        );
        let before = media_target.snapshot().unwrap();
        assert!(matches!(
            media_target.restore_snapshot(&snapshot),
            Err(SmsMachineSnapshotError::Memory(
                SmsMemorySnapshotError::CartridgeIdentityMismatch
            ))
        ));
        assert_machine_matches_snapshot(&media_target, &before);
    }

    #[test]
    fn machine_snapshot_preserves_index_prefix_continuation_and_replay() {
        let mut machine = machine(
            software_context(7, 3),
            linear_memory(&[0xDD, 0x21, 0x34, 0x12, 0x00]),
        );
        machine.begin_instruction().unwrap();
        let mut prefix_cut_reached = false;
        for _ in 0..32 {
            if let MachineStepOutcome::InstructionBoundary { opcode } =
                snapshot_fixture_step(&mut machine)
            {
                assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                machine.begin_instruction().unwrap();
            }
            if matches!(
                machine.bridge.snapshot().cpu().execution,
                Z80ExecutionSnapshot::M1(m1) if m1.prefix == M1Prefix::IndexIx
            ) {
                prefix_cut_reached = true;
                break;
            }
        }
        assert!(
            prefix_cut_reached,
            "Z80 did not expose the expected DD-prefix continuation"
        );

        let snapshot = machine.snapshot().unwrap();
        assert!(matches!(
            snapshot.bridge().cpu().execution,
            Z80ExecutionSnapshot::M1(m1) if m1.prefix == M1Prefix::IndexIx
        ));

        for _ in 0..32 {
            snapshot_fixture_step(&mut machine);
        }
        let uninterrupted = machine.bridge.snapshot();

        machine.restore_snapshot(&snapshot).unwrap();
        for _ in 0..32 {
            snapshot_fixture_step(&mut machine);
        }
        assert_eq!(machine.bridge.snapshot(), uninterrupted);
    }

    #[test]
    fn pending_mapper_write_is_reauthorized_after_restore_and_commits_once() {
        let mut rom = vec![0; 8 * 0x4000];
        rom[0..5].copy_from_slice(&[0x3E, 0x03, 0x32, 0xFD, 0xFF]); // LD A,3; LD (0xFFFD),A
        let cartridge = Cartridge::new_sega(rom, [0, 1, 2], 0).unwrap();
        let memory = SmsMemory::new(
            cartridge,
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
        let mut machine = machine(software_context(7, 3), memory);
        let constraints = AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX));
        machine.begin_instruction().unwrap();
        for _ in 0..64 {
            let action = machine.bridge.cpu().next_action().unwrap();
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
                    asserted: true,
                }),
                Z80Action::IoRead(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                Z80Action::IoWrite(pins) if pins.wait_sample => Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
                _ => None,
            };
            if let MachineStepOutcome::InstructionBoundary { opcode } =
                machine.step_tstate(constraints, wait_input).unwrap()
            {
                assert_eq!(machine.acknowledge_instruction_boundary(), Ok(opcode));
                machine.begin_instruction().unwrap();
            }
            if machine.pending_mapper_write_authorization.is_some() {
                break;
            }
        }
        let pending_before = machine.pending_mapper_write_authorization.unwrap();
        assert_eq!(pending_before.address, 0xFFFD);
        assert_eq!(pending_before.value, 3);

        let snapshot = machine.snapshot().unwrap();
        machine.restore_snapshot(&snapshot).unwrap();
        let pending_after = machine.pending_mapper_write_authorization.unwrap();
        assert!(
            pending_after.authorization.generation() > pending_before.authorization.generation()
        );

        for _ in 0..8 {
            snapshot_fixture_step(&mut machine);
            if machine.pending_mapper_write_authorization.is_none() {
                break;
            }
        }
        assert!(machine.pending_mapper_write_authorization.is_none());
        assert_eq!(machine.memory.cartridge().sega_bank(0), Some(3));
        assert_eq!(
            machine.last_mapper_write_receipt.unwrap().next_banks()[0],
            3
        );
    }

    fn snapshot_fixture_step(machine: &mut SmsMachine) -> MachineStepOutcome {
        let action = machine.bridge.cpu().next_action().unwrap();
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
            _ => None,
        };
        machine
            .step_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
                wait_input,
            )
            .unwrap()
    }

    fn finish_snapshot_fixture_instruction(machine: &mut SmsMachine, expected_opcode: u8) {
        for _ in 0..64 {
            match snapshot_fixture_step(machine) {
                MachineStepOutcome::TStateCompleted { .. } => {}
                MachineStepOutcome::InstructionBoundary { opcode } => {
                    assert_eq!(opcode, expected_opcode);
                    assert_eq!(
                        machine.acknowledge_instruction_boundary(),
                        Ok(expected_opcode)
                    );
                    return;
                }
                other => panic!("snapshot fixture instruction did not complete: {other:?}"),
            }
        }
        panic!("snapshot fixture instruction exceeded its T-state budget");
    }

    #[test]
    fn machine_snapshot_preserves_pending_wait_sample_and_resumes_identically() {
        let mut source = machine(software_context(7, 3), linear_memory(&[0x00, 0x00]));
        source.begin_instruction().unwrap();
        assert!(matches!(
            source.step_tstate(AdvanceConstraints::new(MachineTime::from_ticks(1)), None,),
            Ok(MachineStepOutcome::TStateCompleted { .. })
        ));

        let mut wait_samples = std::iter::once(WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        });
        assert!(matches!(
            source.step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(1)),
                &mut wait_samples,
            ),
            Ok(MachineInstructionOutcome::Stopped(
                MachineStepOutcome::StoppedAtHorizon { .. }
            ))
        ));
        assert_eq!(
            source.pending_wait_sample,
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        );

        let snapshot = source.snapshot().unwrap();
        let mut restored = machine(software_context(7, 3), linear_memory(&[0x00, 0x00]));
        restored.restore_snapshot(&snapshot).unwrap();
        assert_eq!(restored.pending_wait_sample, source.pending_wait_sample);
        assert_eq!(restored.wait_sample_cursor, source.wait_sample_cursor);
        assert_eq!(restored.bridge.snapshot(), source.bridge.snapshot());

        let mut no_more_waits = std::iter::empty::<WaitSampleInput>();
        let source_result = source
            .step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(20)),
                &mut no_more_waits,
            )
            .unwrap();
        let mut no_more_waits = std::iter::empty::<WaitSampleInput>();
        let restored_result = restored
            .step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(20)),
                &mut no_more_waits,
            )
            .unwrap();
        assert_eq!(source_result, restored_result);
        assert_eq!(source.bridge.snapshot(), restored.bridge.snapshot());
        assert_eq!(source.current_time(), restored.current_time());
    }

    #[test]
    fn machine_snapshot_preserves_wait_sample_cursor_for_pending_bus_transaction() {
        let mut source = machine(software_context(7, 3), linear_memory(&[0x00, 0x00]));
        source.begin_instruction().unwrap();
        assert!(matches!(
            source.step_tstate(AdvanceConstraints::new(MachineTime::from_ticks(1)), None,),
            Ok(MachineStepOutcome::TStateCompleted { .. })
        ));
        assert!(matches!(
            source.step_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(2)),
                Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
            ),
            Ok(MachineStepOutcome::TStateCompleted { .. })
        ));
        let cursor = source
            .wait_sample_cursor
            .expect("sample cursor must be retained");
        assert_eq!(cursor.source, WaitSource::Fixture);
        assert_eq!(cursor.next_sample_id, 1);

        let snapshot = source.snapshot().unwrap();
        let mut restored = machine(software_context(7, 3), linear_memory(&[0x00, 0x00]));
        restored.restore_snapshot(&snapshot).unwrap();
        assert_eq!(restored.wait_sample_cursor, Some(cursor));
        assert_eq!(restored.bridge.snapshot(), source.bridge.snapshot());

        let mut no_more_waits = std::iter::empty::<WaitSampleInput>();
        let source_result = source
            .step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(20)),
                &mut no_more_waits,
            )
            .unwrap();
        let mut no_more_waits = std::iter::empty::<WaitSampleInput>();
        let restored_result = restored
            .step_instruction(
                AdvanceConstraints::new(MachineTime::from_ticks(20)),
                &mut no_more_waits,
            )
            .unwrap();
        assert_eq!(source_result, restored_result);
        assert_eq!(source.bridge.snapshot(), restored.bridge.snapshot());
        assert_eq!(source.current_time(), restored.current_time());
    }

    #[test]
    fn machine_snapshot_preserves_pending_io_write_authorization_and_commits_once() {
        let mut source = machine(software_context(7, 3), linear_memory(&[0xD3, 0xBE])); // OUT ($BE), A
        source.begin_instruction().unwrap();
        for _ in 0..32 {
            snapshot_fixture_step(&mut source);
            if source.pending_io_write_authorization.is_some() {
                break;
            }
        }
        let pending = source
            .pending_io_write_authorization
            .expect("VDP data write authorization should be pending at its transaction cut");
        assert_eq!(pending.port_address as u8, 0xBE);

        let snapshot = source.snapshot().unwrap();
        let mut restored = machine(software_context(7, 3), linear_memory(&[0xD3, 0xBE]));
        restored.restore_snapshot(&snapshot).unwrap();
        assert_eq!(
            restored
                .pending_io_write_authorization
                .map(|value| value.transaction_id),
            Some(pending.transaction_id)
        );
        assert_eq!(restored.bridge.snapshot(), source.bridge.snapshot());

        finish_snapshot_fixture_instruction(&mut source, 0xD3);
        finish_snapshot_fixture_instruction(&mut restored, 0xD3);
        assert_eq!(source.vdp.snapshot(), restored.vdp.snapshot());
        assert_eq!(source.bridge.snapshot(), restored.bridge.snapshot());
    }

    #[test]
    fn machine_snapshot_preserves_pending_io_read_authorization_and_commits_once() {
        let mut source = machine(software_context(7, 3), linear_memory(&[0xDB, 0xBE])); // IN A, ($BE)
        source.begin_instruction().unwrap();
        for _ in 0..32 {
            snapshot_fixture_step(&mut source);
            if source.pending_io_read_authorization.is_some() {
                break;
            }
        }
        let pending = source
            .pending_io_read_authorization
            .expect("VDP data read authorization should be pending at its transaction cut");
        assert_eq!(pending.port_address as u8, 0xBE);

        let snapshot = source.snapshot().unwrap();
        let mut restored = machine(software_context(7, 3), linear_memory(&[0xDB, 0xBE]));
        restored.restore_snapshot(&snapshot).unwrap();
        assert_eq!(
            restored
                .pending_io_read_authorization
                .map(|value| value.transaction_id),
            Some(pending.transaction_id)
        );
        assert_eq!(restored.bridge.snapshot(), source.bridge.snapshot());

        finish_snapshot_fixture_instruction(&mut source, 0xDB);
        finish_snapshot_fixture_instruction(&mut restored, 0xDB);
        assert_eq!(source.vdp.snapshot(), restored.vdp.snapshot());
        assert_eq!(source.bridge.snapshot(), restored.bridge.snapshot());
        assert_eq!(
            source.bridge.cpu().registers(),
            restored.bridge.cpu().registers()
        );
    }

    #[test]
    fn machine_snapshot_rejects_mismatched_wait_cursor_without_mutation() {
        let mut source = machine(software_context(7, 3), linear_memory(&[0x00, 0x00]));
        source.begin_instruction().unwrap();
        source
            .step_tstate(AdvanceConstraints::new(MachineTime::from_ticks(1)), None)
            .unwrap();
        source
            .step_tstate(
                AdvanceConstraints::new(MachineTime::from_ticks(2)),
                Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                }),
            )
            .unwrap();
        let mut snapshot = source.snapshot().unwrap();
        snapshot
            .wait_sample_cursor
            .as_mut()
            .expect("WAIT cursor should be captured")
            .transaction_id += 1;

        let mut target = machine(software_context(7, 3), linear_memory(&[0x00, 0x00]));
        let before = target.snapshot().unwrap();
        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMachineSnapshotError::WaitCursorMismatch)
        );
        assert_machine_matches_snapshot(&target, &before);
    }

    #[test]
    fn machine_snapshot_rejects_mismatched_pending_io_authorization_without_mutation() {
        let mut source = machine(software_context(7, 3), linear_memory(&[0xD3, 0xBE])); // OUT ($BE), A
        source.begin_instruction().unwrap();
        for _ in 0..32 {
            snapshot_fixture_step(&mut source);
            if source.pending_io_write_authorization.is_some() {
                break;
            }
        }
        let mut snapshot = source.snapshot().unwrap();
        snapshot
            .pending_io_write_authorization
            .as_mut()
            .expect("pending I/O authorization should be captured")
            .transaction_id += 1;

        let mut target = machine(software_context(7, 3), linear_memory(&[0xD3, 0xBE]));
        let before = target.snapshot().unwrap();
        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsMachineSnapshotError::PendingIoAuthorizationMismatch)
        );
        assert_machine_matches_snapshot(&target, &before);
    }
}
