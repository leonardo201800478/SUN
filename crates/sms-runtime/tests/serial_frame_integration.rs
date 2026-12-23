use sun_bus_core::WaitSource;
use sun_chronos_coordinator::TemporalIdentity;
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
use sun_sms_machine::{
    DeviceModelIdentity, SmsMachine, SmsMachineContextAuthority, SmsVdpLineBoundary,
    SmsVdpRasterCursor, WaitSampleInput,
};
use sun_sms_memory::{Cartridge, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory};
use sun_sms_psg::{
    NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
    ToneCounterWritePolicy,
};
use sun_sms_runtime::{SmsRuntime, SmsRuntimeFrameAssembler, SmsRuntimeFrameStepOutcome};
use sun_sms_vdp::{CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, VRAM_BYTES, VdpRegion};
use sun_z80_core::{Z80Action, Z80Registers};

fn synthetic_machine() -> SmsMachine {
    let mut authority = SmsMachineContextAuthority::new(9).unwrap();
    let context = authority
        .next_context(
            ProfileIdentity::new("sms1-runtime-integration", 1, 1).unwrap(),
            DeviceModelIdentity::new("sms1-runtime-integration-model", 1, 1).unwrap(),
            DeviceIdentity::new("sms1-runtime-integration", DeviceRevision::Exact(1)).unwrap(),
        )
        .unwrap();
    let clock = ClockDomain::new(ClockRatio::new(1, 1).unwrap(), MachineTime::ZERO);
    let memory = SmsMemory::new(
        Cartridge::new_linear(vec![0; 0x4000]).unwrap(),
        MemoryControl::from_port_value(0),
        [0; SYSTEM_RAM_BYTES],
    );
    let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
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
fn assembles_192_active_lines_across_monotonic_synthetic_chronos_boundaries() {
    let identity = TemporalIdentity {
        owner: 41,
        id: 7,
        generation: 2,
    };
    let cursor =
        SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0).unwrap();
    let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
    let first = SmsVdpLineBoundary::new(identity, MachineTime::ZERO, 0, 0).unwrap();
    let mut assembler = SmsRuntimeFrameAssembler::new(first).unwrap();

    // Eight common-time ticks per line are a synthetic integration fixture only.
    // The call budget includes one T-state of scheduler headroom for a suspended
    // Z80 action; CHRONOS still caps advancement at the supplied boundary. Neither
    // value represents a physical SMS line period or inferred hardware timing.
    for line in 0..192_u16 {
        let line_time = MachineTime::from_ticks(u128::from(line) * 8);
        let boundary = SmsVdpLineBoundary::new(identity, line_time, 0, line).unwrap();
        let outcome = runtime
            .run_to_line_boundary_render_and_assemble(
                &mut assembler,
                boundary,
                MachineTime::from_ticks(u128::from(line) * 8 + 1),
                9,
                0,
                |action| match action {
                    Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    }),
                    _ => None,
                },
            )
            .unwrap();

        if line < 191 {
            assert!(
                matches!(
                    outcome,
                    SmsRuntimeFrameStepOutcome::FrameIncomplete {
                        collected_scanlines,
                        ..
                    } if collected_scanlines == usize::from(line + 1)
                ),
                "line {line}: unexpected frame-step outcome: {outcome:?}"
            );
        } else {
            let SmsRuntimeFrameStepOutcome::FrameComplete { frame, .. } = outcome else {
                panic!("the 192nd dispatched and rendered active line must complete the frame");
            };
            assert_eq!(frame.frame_index(), 0);
            assert_eq!(frame.scanlines().len(), 192);
            assert!(
                frame
                    .scanlines()
                    .iter()
                    .all(|scanline| scanline.pixels.len() == 256)
            );
        }

        assert_eq!(
            runtime.raster_cursor().unwrap().next_position(),
            (0, line + 1)
        );
        assert_eq!(runtime.current_time(), line_time);
    }

    assert_eq!(assembler.collected_scanlines(), 0);
    assert_eq!(assembler.next_position(), Some((1, 0)));
    assert_eq!(runtime.current_time(), MachineTime::from_ticks(191 * 8));
    assert_eq!(
        u16::from(runtime.machine().psg().input_divider_phase()),
        (191_u16 * 8) % 16
    );
}

#[test]
fn stopping_before_boundary_preserves_frame_assembler_and_machine_progress() {
    let identity = TemporalIdentity {
        owner: 41,
        id: 7,
        generation: 2,
    };
    let cursor =
        SmsVdpRasterCursor::new(identity, VdpRegion::Ntsc, DisplayHeight::Lines192, 0, 0).unwrap();
    let mut runtime = SmsRuntime::new(synthetic_machine(), cursor).unwrap();
    let boundary = SmsVdpLineBoundary::new(identity, MachineTime::from_ticks(1), 0, 0).unwrap();
    let mut assembler = SmsRuntimeFrameAssembler::new(boundary).unwrap();

    let outcome = runtime
        .run_to_line_boundary_render_and_assemble(
            &mut assembler,
            boundary,
            MachineTime::ZERO,
            8,
            0,
            |_| None,
        )
        .unwrap();

    assert!(matches!(
        outcome,
        SmsRuntimeFrameStepOutcome::StoppedBeforeBoundary {
            collected_scanlines: 0,
            ..
        }
    ));
    assert_eq!(assembler.collected_scanlines(), 0);
    assert_eq!(assembler.next_position(), Some((0, 0)));
    assert_eq!(runtime.raster_cursor().unwrap().next_position(), (0, 0));
    assert_eq!(runtime.current_time(), MachineTime::ZERO);
    assert_eq!(runtime.machine().psg().input_divider_phase(), 0);
}
