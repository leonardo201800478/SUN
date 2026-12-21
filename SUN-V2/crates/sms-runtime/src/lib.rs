#![forbid(unsafe_code)]

//! Headless SMS runtime shell for SUN V2.
//!
//! This crate owns the coarse-grained runtime session around the V2 machine.
//! It does not create raster timestamps, clock domains, reset state, bus
//! permissions, or host presentation. The caller supplies already-converted
//! CHRONOS line boundaries from an accepted profile/runtime source.

use sun_chronos_time::MachineTime;
use sun_sms_machine::{
    SmsMachine, SmsVdpBoundaryRunError, SmsVdpBoundaryRunOutcome, SmsVdpLineBoundary,
    SmsVdpRasterCursor, VdpRasterDispatchError, WaitSampleInput,
};
use sun_sms_vdp::{VDP_MODE4_STATIC_FRAME_LINES, VdpRenderError, VdpRgbStaticFrame};
use sun_z80_core::Z80Action;

/// One SMS runtime session. The machine remains the sole owner of CPU, memory,
/// VDP and PSG state; this wrapper exposes only coarse-grained runtime actions.
#[derive(Debug)]
pub struct SmsRuntime {
    machine: SmsMachine,
}

impl SmsRuntime {
    /// Attach an explicitly positioned external VDP boundary stream to a machine.
    ///
    /// The cursor supplies the first frame/line. No reset position, line period,
    /// VDP/Z80 ratio or phase is inferred here.
    pub fn new(
        mut machine: SmsMachine,
        raster_cursor: SmsVdpRasterCursor,
    ) -> Result<Self, VdpRasterDispatchError> {
        machine.configure_vdp_raster(raster_cursor)?;
        Ok(Self { machine })
    }

    /// Current CHRONOS common time owned by the composed SMS machine.
    pub const fn current_time(&self) -> MachineTime {
        self.machine.current_time()
    }

    /// Current caller-supplied raster position, if configured.
    pub const fn raster_cursor(&self) -> Option<SmsVdpRasterCursor> {
        self.machine.vdp_raster_cursor()
    }

    /// Advance serially to one caller-supplied VDP line boundary.
    ///
    /// The supplied timestamp must already be in the machine's common timeline.
    /// CPU and PSG progress only through the existing CHRONOS path. The VDP
    /// transition is dispatched only after CHRONOS selects and reaches the
    /// exact external boundary. A budget/horizon stop is resumable by passing
    /// the same boundary again. Production I/O, mapper writes and unresolved
    /// PSG modes retain the machine's existing fail-closed behavior.
    pub fn run_to_line_boundary<F>(
        &mut self,
        boundary: SmsVdpLineBoundary,
        safe_horizon: MachineTime,
        max_tstates: u64,
        wait_sample_provider: F,
    ) -> Result<SmsVdpBoundaryRunOutcome, SmsVdpBoundaryRunError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.machine.run_until_vdp_line_boundary(
            boundary,
            safe_horizon,
            max_tstates,
            wait_sample_provider,
        )
    }

    /// Render a stable snapshot of the current VDP state as SMS1 Mode 4 RGB8.
    ///
    /// This is intentionally named "stable": it is not a raster-produced frame,
    /// does not replay writes across scanlines, and does not publish to a host.
    /// The caller must provide the 192 vertical-scroll latch values explicitly.
    pub fn render_stable_mode4_frame_rgb8(
        &self,
        latched_vertical_scroll_by_line: &[u8; VDP_MODE4_STATIC_FRAME_LINES],
    ) -> Result<VdpRgbStaticFrame, VdpRenderError> {
        self.machine
            .render_mode4_static_frame_rgb8(latched_vertical_scroll_by_line)
    }

    /// Borrow the machine for read-only diagnostics and device-state inspection.
    pub const fn machine(&self) -> &SmsMachine {
        &self.machine
    }

    /// Return ownership to the caller without changing machine state.
    pub fn into_machine(self) -> SmsMachine {
        self.machine
    }
}

#[cfg(test)]
mod tests {
    use super::SmsRuntime;
    use sun_chronos_coordinator::TemporalIdentity;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
    use sun_sms_machine::{
        DeviceModelIdentity, SmsMachine, SmsMachineContextAuthority, SmsVdpLineBoundary,
        SmsVdpRasterCursor,
    };
    use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{
        CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES, VdpRegion,
    };
    use sun_z80_core::Z80Registers;

    fn synthetic_machine() -> SmsMachine {
        let mut authority = SmsMachineContextAuthority::new(9).unwrap();
        let context = authority
            .next_context(
                ProfileIdentity::new("sms1-runtime-test", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-runtime-test-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms1-runtime-test", DeviceRevision::Exact(1)).unwrap(),
            )
            .unwrap();
        let clock = ClockDomain::new(ClockRatio::new(1, 1).unwrap(), MachineTime::ZERO);
        let memory = SmsMemory::new(
            Cartridge::new_linear(vec![0; 0x4000]).unwrap(),
            MemoryControl::from_port_value(0),
            [0; SYSTEM_RAM_BYTES],
        );
        let vdp = SmsVdp::new(SmsVdpInitialState {
            registers: [0x16, 0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0],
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
            tone_periods: [2; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [2; 3],
            tone_outputs: [false; 3],
            noise_counter: 16,
            noise_counter_output: false,
            lfsr: 0x8000,
            noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
        })
        .unwrap();
        SmsMachine::new(context, clock, Z80Registers::default(), memory, vdp, psg)
    }

    #[test]
    fn runtime_attaches_the_explicit_raster_cursor_without_advancing_time() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 3, 0)
                .unwrap();
        let runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();

        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(runtime.raster_cursor(), Some(cursor));
        assert_eq!(runtime.machine().context().generation(), 1);
    }

    #[test]
    fn runtime_forwards_the_exact_external_boundary_to_machine_dispatch() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let cursor =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0)
                .unwrap();
        let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
        let boundary = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();

        let outcome = runtime
            .run_to_line_boundary(boundary, MachineTime::ZERO, 8, |_| None)
            .unwrap();

        assert!(matches!(
            outcome,
            sun_sms_machine::SmsVdpBoundaryRunOutcome::Dispatched { .. }
        ));
        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(
            runtime.raster_cursor().unwrap().next_position(),
            (0, 1)
        );
    }

    #[test]
    fn runtime_rejects_unsupported_raster_configuration_before_owning_machine() {
        let identity = TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        };
        let unsupported =
            SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines240, 3, 0);
        assert!(unsupported.is_err());
    }
}
