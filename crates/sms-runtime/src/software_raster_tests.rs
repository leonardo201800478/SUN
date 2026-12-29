use super::{
    ProfileMetric, ProfileMode, SMS1_NTSC_TICKS_PER_FRAME, SMS1_NTSC_TICKS_PER_LINE,
    SMS1_NTSC_TSTATES_PER_FRAME, SMS1_NTSC_TSTATES_PER_LINE, SMS1_PAL_LINES_PER_FRAME,
    SMS1_PAL_TICKS_PER_FRAME, SMS1_PAL_TSTATES_PER_FRAME, SmsRuntime,
    SmsRuntimeSoftwareFrameOutcome,
};
use sun_bus_core::WaitSource;
use sun_chronos_coordinator::TemporalIdentity;
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
use sun_device_contracts::{DeviceIdentity, DeviceRevision};
use sun_sms_machine::{
    DeviceModelIdentity, SMS1_NTSC_JAPAN, SmsMachine, SmsMachineContextAuthority,
    SmsVdpRasterCursor, WaitSampleInput,
};
use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
use sun_sms_psg::{
    NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
    ToneCounterWritePolicy,
};
use sun_sms_vdp::{
    CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES, VdpPartNumber, VdpRegion,
};
use sun_z80_core::{Z80Action, Z80ArchitecturalState, Z80Registers};

fn runtime(region: VdpRegion, rom: Vec<u8>) -> SmsRuntime {
    let mut authority = SmsMachineContextAuthority::new(9).unwrap();
    let profile = SMS1_NTSC_JAPAN.profile_identity().unwrap();
    let model = DeviceModelIdentity::new(
        SMS1_NTSC_JAPAN.id(),
        SMS1_NTSC_JAPAN.revision(),
        SMS1_NTSC_JAPAN.contract_revision(),
    )
    .unwrap();
    let hardware =
        DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown).unwrap();
    let context = authority.next_context(profile, model, hardware).unwrap();
    let clock = ClockDomain::new(ClockRatio::new(1, 3).unwrap(), MachineTime::ZERO);
    let memory = SmsMemory::new(
        Cartridge::new_linear(rom).unwrap(),
        MemoryControl::from_port_value(0xAB),
        [0; SYSTEM_RAM_BYTES],
    );
    let vdp = SmsVdp::new(SmsVdpInitialState {
        part_number: VdpPartNumber::Sms3155124,
        registers: [0x16, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0],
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
    let machine = SmsMachine::new_with_architectural_state(
        context,
        clock,
        Z80Registers::default(),
        Z80ArchitecturalState::synthetic_zeroed(),
        memory,
        vdp,
        psg,
    );
    let cursor = SmsVdpRasterCursor::new(
        TemporalIdentity {
            owner: 41,
            id: 7,
            generation: 2,
        },
        region,
        DisplayHeight::Lines192,
        0,
        0,
    )
    .unwrap();
    let mut runtime = SmsRuntime::new(machine, cursor).unwrap();
    runtime.enable_software_modeled_raster().unwrap();
    runtime
}

fn wait_sample(action: Z80Action) -> Option<WaitSampleInput> {
    let required = match action {
        Z80Action::M1(pins) => pins.wait_sample,
        Z80Action::MemoryRead(pins) => pins.wait_sample,
        Z80Action::MemoryWrite(pins) => pins.wait_sample,
        Z80Action::IoRead(pins) => pins.wait_sample,
        Z80Action::IoWrite(pins) => pins.wait_sample,
        Z80Action::InterruptAcknowledge(pins) => pins.wait_sample,
        Z80Action::InterruptAcknowledgeComplete { .. }
        | Z80Action::InternalTState { .. }
        | Z80Action::NmiInternalTState { .. }
        | Z80Action::InstructionBoundary { .. } => false,
    };
    required.then_some(WaitSampleInput {
        source: WaitSource::Fixture,
        asserted: false,
    })
}

fn complete_frame(runtime: &mut SmsRuntime) -> super::SmsRuntimeFrame {
    match runtime.run_software_modeled_frame(0, wait_sample).unwrap() {
        SmsRuntimeSoftwareFrameOutcome::FrameComplete { frame } => frame,
        other => panic!("expected a complete frame, got {other:?}"),
    }
}

#[test]
fn ntsc_autonomous_raster_dispatches_262_lines_and_assembles_192_visible_lines() {
    let mut runtime = runtime(VdpRegion::Ntsc, vec![0; 0x8000]);
    runtime.set_profile_mode(ProfileMode::Profile);
    let frame = complete_frame(&mut runtime);

    let runtime_counters = runtime.performance_counters();
    assert_eq!(runtime_counters.frames_completed, 1);
    assert_eq!(runtime_counters.scanlines_dispatched, 262);
    assert_eq!(runtime_counters.unconfigured_scanlines, 0);
    assert_eq!(runtime_counters.vdp_scanlines_rendered, 192);
    assert_eq!(
        runtime
            .profile_snapshot()
            .metric(ProfileMetric::Vdp)
            .samples,
        192
    );
    assert!(runtime.machine_performance_counters().z80_tstates_completed > 0);
    assert_eq!(frame.frame_index(), 0);
    assert_eq!(frame.scanlines().len(), 192);
    assert_eq!(SMS1_NTSC_TSTATES_PER_LINE, 228);
    assert_eq!(SMS1_NTSC_TSTATES_PER_FRAME, 262 * 228);
    assert_eq!(
        runtime
            .machine()
            .vdp_raster_cursor()
            .unwrap()
            .next_position(),
        (1, 0)
    );
    assert_eq!(
        runtime
            .machine()
            .next_software_modeled_line_boundary()
            .unwrap()
            .at(),
        MachineTime::from_ticks(SMS1_NTSC_TICKS_PER_FRAME)
    );
    assert_eq!(
        runtime.current_time(),
        MachineTime::from_ticks(SMS1_NTSC_TICKS_PER_FRAME - SMS1_NTSC_TICKS_PER_LINE)
    );
    assert!(
        runtime
            .machine()
            .bridge()
            .cpu()
            .architectural_state()
            .interrupt_lines
            .int_level
    );
}

#[test]
fn pal_313_line_raster_completes_headlessly_without_waiting_for_vblank_ack() {
    // Headless PAL timing class used by titles such as Andre Agassi Tennis; no ROM is bundled.
    let mut runtime = runtime(VdpRegion::Pal, vec![0; 0x8000]);
    let frame = complete_frame(&mut runtime);

    assert_eq!(frame.frame_index(), 0);
    assert_eq!(frame.scanlines().len(), 192);
    assert_eq!(SMS1_PAL_LINES_PER_FRAME, 313);
    assert_eq!(SMS1_PAL_TSTATES_PER_FRAME, 313 * 228);
    assert_eq!(
        runtime
            .machine()
            .next_software_modeled_line_boundary()
            .unwrap()
            .at(),
        MachineTime::from_ticks(SMS1_PAL_TICKS_PER_FRAME)
    );
    assert_eq!(
        runtime
            .machine()
            .vdp_raster_cursor()
            .unwrap()
            .next_position(),
        (1, 0)
    );
    // VBlank/H-IRQ remains a level, but does not stall the serial raster driver.
    assert!(
        runtime
            .machine()
            .bridge()
            .cpu()
            .architectural_state()
            .interrupt_lines
            .int_level
    );
}

#[test]
fn identical_ntsc_sessions_produce_bit_identical_frames_and_machine_state() {
    let mut left = runtime(VdpRegion::Ntsc, vec![0; 0x8000]);
    let mut right = runtime(VdpRegion::Ntsc, vec![0; 0x8000]);

    let left_frame = complete_frame(&mut left);
    let right_frame = complete_frame(&mut right);

    assert_eq!(left_frame, right_frame);
    assert_eq!(left.current_time(), right.current_time());
    assert_eq!(
        left.machine().bridge().cpu().snapshot(),
        right.machine().bridge().cpu().snapshot()
    );
    assert_eq!(
        left.machine().vdp().snapshot(),
        right.machine().vdp().snapshot()
    );
    assert_eq!(
        left.machine().psg().snapshot(),
        right.machine().psg().snapshot()
    );
}

#[test]
fn unresolved_io_stop_preserves_partial_frame_and_original_machine_stop_reason() {
    let mut rom = vec![0; 0x8000];
    rom[0] = 0xD3; // OUT (n),A: production I/O remains outside PR 1.
    rom[1] = 0x00;
    let mut runtime = runtime(VdpRegion::Ntsc, rom);

    let stopped = runtime.run_software_modeled_frame(0, wait_sample).unwrap();
    let SmsRuntimeSoftwareFrameOutcome::StoppedBeforeBoundary {
        boundary,
        frame_index,
        scanline_index,
        collected_scanlines,
    } = stopped
    else {
        panic!("unadmitted I/O must stop before the next raster boundary");
    };
    assert_eq!(frame_index, 0);
    assert_eq!(scanline_index, 1);
    assert_eq!(collected_scanlines, 1);
    let stop_at = match *boundary {
        sun_sms_machine::SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { cpu } => {
            assert!(matches!(
                cpu.stop_reason,
                sun_sms_machine::SmsCpuRunStopReason::BlockUnresolved { .. }
            ));
            cpu.end_time
        }
        other => panic!("expected a retained partial CPU stop, got {other:?}"),
    };
    assert_eq!(
        runtime
            .machine()
            .vdp_raster_cursor()
            .unwrap()
            .next_position(),
        (0, 1)
    );
    assert_eq!(
        runtime
            .machine()
            .next_software_modeled_line_boundary()
            .unwrap()
            .at(),
        MachineTime::from_ticks(SMS1_NTSC_TICKS_PER_LINE)
    );
    assert_eq!(runtime.current_time(), stop_at);
    assert!(stop_at < MachineTime::from_ticks(SMS1_NTSC_TICKS_PER_LINE));
}
