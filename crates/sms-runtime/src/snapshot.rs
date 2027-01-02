//! Versioned runtime snapshot composition, including partial frame assembly.
//!
//! External replay/event sources remain owned by their coordinator/caller. This
//! snapshot captures the runtime-owned raster cursor, machine state, frame
//! assembler and pending completed frame; it does not invent a coordinator log.

use super::*;
use sun_sms_machine::{
    SMS_MACHINE_CONTEXT_AUTHORITY_SNAPSHOT_VERSION, SmsMachineContextAuthoritySnapshot,
    SmsMachineSnapshotError, SmsMachineSnapshotV3,
};
use sun_sms_vdp::VdpRgbScanline;

pub const SMS_RUNTIME_SNAPSHOT_VERSION: u16 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
struct SmsRuntimeFrameAssemblerSnapshot {
    temporal_identity: (u64, u64, u64),
    next_frame_index: Option<u64>,
    next_scanline_index: u16,
    expected_display_height: DisplayHeight,
    scanlines: Vec<VdpRgbScanline>,
    scanline_buffer_available: bool,
    mode4_lines: u16,
    unconfigured_lines: u16,
    poisoned: bool,
}

impl From<&SmsRuntimeFrameAssembler> for SmsRuntimeFrameAssemblerSnapshot {
    fn from(assembler: &SmsRuntimeFrameAssembler) -> Self {
        Self {
            temporal_identity: assembler.temporal_identity,
            next_frame_index: assembler.next_frame_index,
            next_scanline_index: assembler.next_scanline_index,
            expected_display_height: assembler.expected_display_height,
            scanlines: assembler.scanlines.clone(),
            scanline_buffer_available: assembler.scanlines.capacity() != 0,
            mode4_lines: assembler.mode4_lines,
            unconfigured_lines: assembler.unconfigured_lines,
            poisoned: assembler.poisoned,
        }
    }
}

impl SmsRuntimeFrameAssemblerSnapshot {
    fn validate(&self) -> Result<(), SmsRuntimeSnapshotError> {
        let expected_lines = self.expected_display_height.lines();
        if self.temporal_identity.0 == 0
            || self.temporal_identity.1 == 0
            || self.temporal_identity.2 == 0
            || self.next_scanline_index > expected_lines
            || self.mode4_lines.saturating_add(self.unconfigured_lines) != self.next_scanline_index
            || self.scanlines.len() > usize::from(expected_lines)
            || (!self.scanline_buffer_available && !self.scanlines.is_empty())
            || (self.unconfigured_lines != 0 && !self.scanlines.is_empty())
            || (self.unconfigured_lines == 0
                && self.scanlines.len() != usize::from(self.mode4_lines))
        {
            return Err(SmsRuntimeSnapshotError::FrameAssemblerStateInvalid);
        }
        if self.next_frame_index.is_none()
            && (self.next_scanline_index != 0
                || self.mode4_lines != 0
                || self.unconfigured_lines != 0
                || !self.scanlines.is_empty())
        {
            return Err(SmsRuntimeSnapshotError::FrameAssemblerStateInvalid);
        }
        Ok(())
    }

    fn into_assembler(self) -> Result<SmsRuntimeFrameAssembler, SmsRuntimeSnapshotError> {
        self.validate()?;
        let mut scanlines = if self.scanline_buffer_available {
            Vec::with_capacity(usize::from(self.expected_display_height.lines()))
        } else {
            Vec::new()
        };
        scanlines.extend(self.scanlines);
        Ok(SmsRuntimeFrameAssembler {
            temporal_identity: self.temporal_identity,
            next_frame_index: self.next_frame_index,
            next_scanline_index: self.next_scanline_index,
            expected_display_height: self.expected_display_height,
            scanlines,
            mode4_lines: self.mode4_lines,
            unconfigured_lines: self.unconfigured_lines,
            poisoned: self.poisoned,
        })
    }
}

/// Versioned composition of machine state and runtime-owned frame assembly.
#[derive(Debug, Clone)]
pub struct SmsRuntimeSnapshotV3 {
    version: u16,
    machine: SmsMachineSnapshotV3,
    context_authority: Option<SmsMachineContextAuthoritySnapshot>,
    sprite_limit_mode: SpriteLimitMode,
    frame_assembler: Option<SmsRuntimeFrameAssemblerSnapshot>,
    pending_completed_frame: Option<SmsRuntimeFrame>,
}

impl SmsRuntimeSnapshotV3 {
    pub const fn version(&self) -> u16 {
        self.version
    }

    pub const fn machine(&self) -> &SmsMachineSnapshotV3 {
        &self.machine
    }

    pub const fn context_authority(&self) -> Option<SmsMachineContextAuthoritySnapshot> {
        self.context_authority
    }

    pub const fn has_pending_completed_frame(&self) -> bool {
        self.pending_completed_frame.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsRuntimeSnapshotError {
    UnsupportedVersion { found: u16 },
    Machine(SmsMachineSnapshotError),
    ContextAuthorityMismatch,
    FrameAssemblerStateInvalid,
    RasterCursorMismatch,
    PendingFrameMismatch,
}

impl From<SmsMachineSnapshotError> for SmsRuntimeSnapshotError {
    fn from(value: SmsMachineSnapshotError) -> Self {
        Self::Machine(value)
    }
}

impl SmsRuntime {
    /// Capture machine, context-authority, raster and frame-assembly state.
    pub fn snapshot(&self) -> Result<SmsRuntimeSnapshotV3, SmsRuntimeSnapshotError> {
        let snapshot = SmsRuntimeSnapshotV3 {
            version: SMS_RUNTIME_SNAPSHOT_VERSION,
            machine: self.machine.snapshot()?,
            context_authority: self
                .context_authority
                .as_ref()
                .map(SmsMachineContextAuthority::snapshot),
            sprite_limit_mode: self.sprite_limit_mode,
            frame_assembler: self
                .frame_assembler
                .as_ref()
                .map(SmsRuntimeFrameAssemblerSnapshot::from),
            pending_completed_frame: self.pending_completed_frame.clone(),
        };
        self.validate_snapshot(&snapshot)?;
        Ok(snapshot)
    }

    /// Validate the entire runtime snapshot without changing machine or
    /// presentation state.
    pub fn validate_snapshot(
        &self,
        snapshot: &SmsRuntimeSnapshotV3,
    ) -> Result<(), SmsRuntimeSnapshotError> {
        if snapshot.version != SMS_RUNTIME_SNAPSHOT_VERSION {
            return Err(SmsRuntimeSnapshotError::UnsupportedVersion {
                found: snapshot.version,
            });
        }
        self.machine.validate_snapshot(&snapshot.machine)?;

        let current_authority = self
            .context_authority
            .as_ref()
            .map(SmsMachineContextAuthority::snapshot);
        if current_authority != snapshot.context_authority {
            return Err(SmsRuntimeSnapshotError::ContextAuthorityMismatch);
        }
        if snapshot.context_authority.is_some_and(|authority| {
            authority.version() != SMS_MACHINE_CONTEXT_AUTHORITY_SNAPSHOT_VERSION
                || authority.z80_owner() != snapshot.machine.context_owner()
                || authority.next_generation()
                    != snapshot.machine.context_generation().checked_add(1)
        }) {
            return Err(SmsRuntimeSnapshotError::ContextAuthorityMismatch);
        }

        let staged_assembler = snapshot
            .frame_assembler
            .clone()
            .map(SmsRuntimeFrameAssemblerSnapshot::into_assembler)
            .transpose()?;
        if let Some(assembler) = staged_assembler.as_ref() {
            let Some(cursor) = snapshot.machine.vdp_raster_cursor() else {
                return Err(SmsRuntimeSnapshotError::RasterCursorMismatch);
            };
            let identity = cursor.identity();
            if assembler.temporal_identity != (identity.owner, identity.id, identity.generation) {
                return Err(SmsRuntimeSnapshotError::RasterCursorMismatch);
            }
            if !assembler.poisoned
                && assembler.next_position() != expected_assembler_position(cursor, assembler)
            {
                return Err(SmsRuntimeSnapshotError::RasterCursorMismatch);
            }
        }

        if let Some(frame) = snapshot.pending_completed_frame.as_ref() {
            let Some(assembler) = staged_assembler.as_ref() else {
                return Err(SmsRuntimeSnapshotError::PendingFrameMismatch);
            };
            if assembler.next_scanline_index != 0
                || assembler.mode4_lines != 0
                || assembler.unconfigured_lines != 0
                || !assembler.scanlines.is_empty()
                || assembler.scanlines.capacity() != 0
                || assembler.next_frame_index != frame.frame_index().checked_add(1)
            {
                return Err(SmsRuntimeSnapshotError::PendingFrameMismatch);
            }
        }
        Ok(())
    }

    /// Restore the runtime as one transaction. The frame assembler is staged
    /// before machine mutation; machine restore itself preflights all devices.
    pub fn restore_snapshot(
        &mut self,
        snapshot: &SmsRuntimeSnapshotV3,
    ) -> Result<(), SmsRuntimeSnapshotError> {
        self.validate_snapshot(snapshot)?;
        let staged_assembler = snapshot
            .frame_assembler
            .clone()
            .map(SmsRuntimeFrameAssemblerSnapshot::into_assembler)
            .transpose()?;

        self.machine.restore_snapshot(&snapshot.machine)?;
        self.sprite_limit_mode = snapshot.sprite_limit_mode;
        self.frame_assembler = staged_assembler;
        self.pending_completed_frame = snapshot.pending_completed_frame.clone();
        Ok(())
    }
}

fn expected_assembler_position(
    cursor: SmsVdpRasterCursor,
    assembler: &SmsRuntimeFrameAssembler,
) -> Option<(u64, u16)> {
    let (frame_index, scanline_index) = cursor.next_position();
    if assembler.unconfigured_lines != 0
        && assembler.next_scanline_index == VDP_MODE4_STATIC_FRAME_LINES as u16
    {
        return (scanline_index == VDP_MODE4_STATIC_FRAME_LINES as u16)
            .then_some((frame_index, VDP_MODE4_STATIC_FRAME_LINES as u16));
    }
    if scanline_index < VDP_MODE4_STATIC_FRAME_LINES as u16 {
        return Some((frame_index, scanline_index));
    }
    frame_index.checked_add(1).map(|next_frame| (next_frame, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sun_chronos_coordinator::TemporalIdentity;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
    use sun_sms_machine::{
        SMS1_NTSC_JAPAN, SmsMachine, SmsMachineContext, SmsMachineContextAuthority,
        SmsVdpLineBoundary, SmsVdpRasterCursor,
    };
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{
        CRAM_BYTES, DisplayHeight, REGISTER_COUNT, Sms1RgbColor, SmsVdp, SmsVdpInitialState,
        VDP_SCANLINE_WIDTH, VRAM_BYTES, VdpPartNumber, VdpRegion,
    };
    use sun_z80_core::{Z80ArchitecturalState, Z80Registers};

    fn machine(context: SmsMachineContext, ratio: ClockRatio) -> SmsMachine {
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x8000]).unwrap(),
            MemoryControl::from_port_value(0xAB),
            [0; SYSTEM_RAM_BYTES],
        );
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
            ClockDomain::new(ratio, MachineTime::ZERO),
            Z80Registers::default(),
            Z80ArchitecturalState::synthetic_zeroed(),
            memory,
            vdp,
            psg,
        )
    }

    fn context(owner: u64, generation: u64) -> SmsMachineContext {
        let mut authority = SmsMachineContextAuthority::new(owner).unwrap();
        let mut context = None;
        for _ in 0..generation {
            context = Some(
                authority
                    .next_context(
                        ProfileIdentity::new("sms1-japan", 1, 1).unwrap(),
                        DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap(),
                        DeviceIdentity::new("sms1", DeviceRevision::Unknown).unwrap(),
                    )
                    .unwrap(),
            );
        }
        context.unwrap()
    }

    fn software_context(owner: u64, generation: u64) -> SmsMachineContext {
        let mut authority = SmsMachineContextAuthority::new(owner).unwrap();
        let mut context = None;
        for _ in 0..generation {
            context = Some(
                authority
                    .next_context(
                        SMS1_NTSC_JAPAN.profile_identity().unwrap(),
                        DeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
                        DeviceIdentity::new(
                            "sms-physical-identity-unresolved",
                            DeviceRevision::Unknown,
                        )
                        .unwrap(),
                    )
                    .unwrap(),
            );
        }
        context.unwrap()
    }

    fn identity(owner: u64, generation: u64) -> TemporalIdentity {
        TemporalIdentity {
            owner,
            id: 1,
            generation,
        }
    }

    fn cursor(owner: u64, generation: u64, frame: u64, line: u16) -> SmsVdpRasterCursor {
        SmsVdpRasterCursor::new(
            identity(owner, generation),
            VdpRegion::Ntsc,
            DisplayHeight::Lines192,
            frame,
            line,
        )
        .unwrap()
    }

    fn line() -> VdpRgbScanline {
        VdpRgbScanline {
            pixels: [Sms1RgbColor {
                red: 0,
                green: 0,
                blue: 0,
            }; VDP_SCANLINE_WIDTH],
            backdrop: [true; VDP_SCANLINE_WIDTH],
            sprite_indices: [u8::MAX; VDP_SCANLINE_WIDTH],
            sprite_collision: false,
            sprite_overflow: false,
            sprite_overflow_index: None,
            sprites_on_line: 0,
        }
    }

    fn runtime(next_line: u16) -> SmsRuntime {
        let machine = machine(context(7, 3), ClockRatio::new(1, 1).unwrap());
        SmsRuntime::new(machine, cursor(7, 3, 0, next_line)).unwrap()
    }

    fn append_frame_lines(
        assembler: &mut SmsRuntimeFrameAssembler,
        identity: TemporalIdentity,
        start: u16,
        end_exclusive: u16,
    ) -> Option<SmsRuntimeFrame> {
        let mut completed = None;
        for scanline in start..end_exclusive {
            let boundary = SmsVdpLineBoundary::new(
                identity,
                MachineTime::from_ticks(u128::from(scanline)),
                0,
                scanline,
            )
            .unwrap();
            completed = assembler.accept_dispatched_line(boundary, line()).unwrap();
        }
        completed
    }

    fn assert_machine_snapshot_components_unchanged(
        machine: &SmsMachine,
        before: &SmsMachineSnapshotV3,
    ) {
        let after = machine.snapshot().unwrap();
        assert_eq!(after.bridge(), before.bridge());
        assert_eq!(after.memory(), before.memory());
        assert_eq!(after.vdp(), before.vdp());
        assert_eq!(after.psg(), before.psg());
    }

    #[test]
    fn runtime_snapshot_restores_partial_frame_assembly_and_continues_identically() {
        let mut source = runtime(1);
        let temporal_identity = identity(7, 3);
        let first_boundary =
            SmsVdpLineBoundary::new(temporal_identity, MachineTime::ZERO, 0, 0).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first_boundary).unwrap();
        assembler
            .accept_dispatched_line(first_boundary, line())
            .unwrap();
        source.frame_assembler = Some(assembler);

        let snapshot = source.snapshot().unwrap();
        let mut restored = runtime(1);
        restored.restore_snapshot(&snapshot).unwrap();

        let expected = append_frame_lines(
            source.frame_assembler.as_mut().unwrap(),
            temporal_identity,
            1,
            192,
        )
        .unwrap();
        let actual = append_frame_lines(
            restored.frame_assembler.as_mut().unwrap(),
            temporal_identity,
            1,
            192,
        )
        .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.scanlines().len(), VDP_MODE4_STATIC_FRAME_LINES);
    }

    #[test]
    fn runtime_snapshot_round_trips_controller_input_state() {
        let mut source = runtime(1);
        let input = SmsControllerInput {
            player1_down: true,
            player1_button_1: true,
            player2_left: true,
            player2_button_2: true,
            ..SmsControllerInput::default()
        };
        source.set_controller_input(input);

        let snapshot = source.snapshot().unwrap();
        let mut restored = runtime(1);
        restored.set_controller_input(SmsControllerInput::default());
        restored.restore_snapshot(&snapshot).unwrap();

        assert_eq!(restored.machine.controller_input(), input);
    }

    #[test]
    fn runtime_snapshot_preserves_pending_completed_frame_and_recycled_buffer_state() {
        let mut source = runtime(192);
        let temporal_identity = identity(7, 3);
        let first_boundary =
            SmsVdpLineBoundary::new(temporal_identity, MachineTime::ZERO, 0, 0).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first_boundary).unwrap();
        let frame = append_frame_lines(&mut assembler, temporal_identity, 0, 192).unwrap();
        source.frame_assembler = Some(assembler);
        source.pending_completed_frame = Some(frame);

        let snapshot = source.snapshot().unwrap();
        let mut restored = runtime(192);
        restored.restore_snapshot(&snapshot).unwrap();

        let frame = restored.pending_completed_frame.take().unwrap();
        let assembler = restored.frame_assembler.as_mut().unwrap();
        assert_eq!(assembler.scanlines.capacity(), 0);
        assembler.recycle_frame(frame).unwrap();
        assert!(assembler.scanlines.capacity() >= 192);
    }

    #[test]
    fn runtime_snapshot_preserves_software_raster_driver_phase() {
        let ratio = ClockRatio::new(1, 3).unwrap();
        let raster_cursor = cursor(7, 3, 0, 0);
        let mut source =
            SmsRuntime::new(machine(software_context(7, 3), ratio), raster_cursor).unwrap();
        source.machine.enable_software_modeled_raster().unwrap();
        let snapshot = source.snapshot().unwrap();

        let mut restored =
            SmsRuntime::new(machine(software_context(7, 3), ratio), raster_cursor).unwrap();
        restored.restore_snapshot(&snapshot).unwrap();
        assert!(
            restored
                .machine
                .next_software_modeled_line_boundary()
                .is_ok()
        );
    }

    #[test]
    fn invalid_frame_assembler_snapshot_rejects_restore_without_machine_mutation() {
        let mut source = runtime(1);
        let temporal_identity = identity(7, 3);
        let first_boundary =
            SmsVdpLineBoundary::new(temporal_identity, MachineTime::ZERO, 0, 0).unwrap();
        let mut assembler = SmsRuntimeFrameAssembler::new(first_boundary).unwrap();
        assembler
            .accept_dispatched_line(first_boundary, line())
            .unwrap();
        source.frame_assembler = Some(assembler);
        let mut snapshot = source.snapshot().unwrap();
        snapshot
            .frame_assembler
            .as_mut()
            .unwrap()
            .next_scanline_index = 2;

        let mut target = runtime(1);
        let before = target.machine.snapshot().unwrap();
        assert_eq!(
            target.restore_snapshot(&snapshot),
            Err(SmsRuntimeSnapshotError::FrameAssemblerStateInvalid)
        );
        assert_machine_snapshot_components_unchanged(&target.machine, &before);
    }

    #[test]
    fn runtime_snapshot_rejects_context_authority_generation_rewind() {
        let mut authority = SmsMachineContextAuthority::new(7).unwrap();
        let profile = ProfileIdentity::new("sms1-japan", 1, 1).unwrap();
        let model = DeviceModelIdentity::new("sms1-device-model", 1, 1).unwrap();
        let hardware = DeviceIdentity::new("sms1", DeviceRevision::Unknown).unwrap();
        let context = authority.next_context(profile, model, hardware).unwrap();
        let machine = machine(context, ClockRatio::new(1, 1).unwrap());
        let mut source =
            SmsRuntime::new_with_context_authority(machine, cursor(7, 1, 0, 0), authority).unwrap();
        let snapshot = source.snapshot().unwrap();

        let authority = source.context_authority.as_mut().unwrap();
        let _ = authority.next_context(profile, model, hardware).unwrap();
        let before = source.machine.snapshot().unwrap();
        assert_eq!(
            source.restore_snapshot(&snapshot),
            Err(SmsRuntimeSnapshotError::ContextAuthorityMismatch)
        );
        assert_machine_snapshot_components_unchanged(&source.machine, &before);
    }
}
