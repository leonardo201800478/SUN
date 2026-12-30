#![forbid(unsafe_code)]

//! Integrated CHRONOS + Z80 + SMS Runtime + YM2413 (OPLL) conformance tests.

use sun_audio_policy::AudioProcessingMode;
use sun_bus_core::WaitSource;
use sun_chronos_coordinator::AdvanceConstraints;
use sun_chronos_time::MachineTime;
use sun_sms_machine::{SMS1_NTSC_JAPAN, SmsPsgCaptureSample, WaitSampleInput};
use sun_sms_psg::PsgDigitalOutput;
use sun_sms_runtime::{SmsRuntime, SmsRuntimeMedia};

/// Z80 program that:
/// 1. Writes 0x03 (PSG+FM) to $F2 and reads $F2 back into B (FM detection).
/// 2. Writes YM2413 channel 0: preset 1 (Violin), vol 0, F-num 0x110, block 4, key-on.
/// 3. Writes PSG Tone 0 audible note on port $7F.
/// 4. Loops NOPs while CHRONOS advances both PSG and YM2413.
const FM_DETECT_AND_PLAY_ROM: &[u8] = &[
    // OUT ($F2), 0x03 ; enable hybrid PSG + FM
    0x3E, 0x03, // LD A, 0x03
    0xD3, 0xF2, // OUT ($F2), A
    // IN A, ($F2) ; detect FM unit
    0xDB, 0xF2, // IN A, ($F2)
    0x47, // LD B, A
    // YM2413 reg 0x30 = 0x20 (inst 2 = Guitar, vol = 0)
    0x3E, 0x30, 0xD3, 0xF0, 0x3E, 0x20, 0xD3, 0xF1, // YM2413 reg 0x10 = 0x10 (F-num low)
    0x3E, 0x10, 0xD3, 0xF0, 0x3E, 0x10, 0xD3, 0xF1,
    // YM2413 reg 0x20 = 0x19 (key-on=1, block=4, fnum[8]=1)
    0x3E, 0x20, 0xD3, 0xF0, 0x3E, 0x19, 0xD3, 0xF1,
    // PSG Tone 0 period + volume 0 on $7F
    0x3E, 0x84, 0xD3, 0x7F, 0x3E, 0x00, 0xD3, 0x7F, 0x3E, 0x90, 0xD3, 0x7F, // NOP sled
    0x00, 0x00, 0x00, 0x00,
];

fn build_fm_runtime(program: &[u8], owner: u64, enable_fm: bool) -> SmsRuntime {
    let mut rom = vec![0x00u8; 0x8000];
    rom[..program.len()].copy_from_slice(program);
    let media = SmsRuntimeMedia::from_bytes("ym2413-test.sms", rom).unwrap();
    let mut runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, owner).unwrap();
    runtime.set_ym2413_enabled(enable_fm);
    runtime
}

fn empty_sample() -> SmsPsgCaptureSample {
    SmsPsgCaptureSample::psg_only(
        MachineTime::ZERO,
        PsgDigitalOutput {
            channel_logic_levels: [false; 4],
            attenuation: [15; 4],
        },
    )
}

fn inactive_software_wait(_: sun_z80_core::Z80Action) -> Option<WaitSampleInput> {
    Some(WaitSampleInput {
        source: WaitSource::SoftwareProfile,
        asserted: false,
    })
}

#[test]
fn z80_detects_ym2413_via_f2_readback_and_plays_fm_note_through_chronos() {
    let mut runtime = build_fm_runtime(FM_DETECT_AND_PLAY_ROM, 100, true);
    let mut samples = vec![empty_sample(); 512];
    let report = runtime
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(24_000)),
            8000,
            &mut samples,
            inactive_software_wait,
        )
        .unwrap();

    // Verify Z80 read back $F2 == 0x03 into register B.
    assert_eq!(runtime.machine().bridge().cpu().registers().bc >> 8, 0x03);
    assert_eq!(runtime.fm_audio_control(), 0x03);
    assert!(report.samples_written >= 400);

    let captured = &samples[..report.samples_written];
    let fm_peak = captured
        .iter()
        .filter_map(|s| s.fm_output)
        .map(i32::abs)
        .max()
        .unwrap_or(0);
    assert!(
        fm_peak > 20,
        "expected audible YM2413 FM output under CHRONOS, got peak={fm_peak}"
    );
    assert!(
        captured.iter().any(|s| s.fm_audio_control == 0x03),
        "expected $F2 hybrid routing state to be captured alongside PSG/FM samples"
    );
}

#[test]
fn ym2413_continuous_vs_partitioned_and_machine_snapshot_restore_are_bit_identical() {
    let mut continuous = build_fm_runtime(FM_DETECT_AND_PLAY_ROM, 200, true);
    let mut partitioned = build_fm_runtime(FM_DETECT_AND_PLAY_ROM, 200, true);

    // 1. Continuous run for 4000 T-states.
    let mut cont_samples = vec![empty_sample(); 512];
    let cont_report = continuous
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(4000)),
            4000,
            &mut cont_samples,
            inactive_software_wait,
        )
        .unwrap();

    // 2. Partitioned run in irregular slices with mid-note SmsRuntime snapshot/restore!
    let mut part_samples = Vec::new();
    let targets = [313u128, 777, 1500, 2222, 3100, 4000];
    for (idx, &target) in targets.iter().enumerate() {
        let mut slice = vec![empty_sample(); 256];
        let rep = partitioned
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(target)),
                4000,
                &mut slice,
                inactive_software_wait,
            )
            .unwrap();
        part_samples.extend_from_slice(&slice[..rep.samples_written]);

        if idx == 2 {
            let snap = partitioned.snapshot().unwrap();
            assert!(snap.machine().ym2413().is_some());
            assert_eq!(snap.machine().fm_audio_control(), 0x03);
            partitioned.restore_snapshot(&snap).unwrap();
        }
    }

    assert_eq!(cont_report.samples_written, part_samples.len());
    assert_eq!(
        &cont_samples[..cont_report.samples_written],
        part_samples.as_slice()
    );
    assert_eq!(
        continuous.machine().ym2413().unwrap().snapshot(),
        partitioned.machine().ym2413().unwrap().snapshot()
    );
    assert_eq!(
        continuous.machine().psg().snapshot(),
        partitioned.machine().psg().snapshot()
    );
    assert_eq!(
        continuous.machine().bridge().cpu().registers(),
        partitioned.machine().bridge().cpu().registers()
    );
}

#[test]
fn audio_processing_mode_disabled_skips_ym2413_clocks_without_affecting_f2_or_z80() {
    let mut runtime = build_fm_runtime(FM_DETECT_AND_PLAY_ROM, 300, true);
    let _report = runtime
        .run_sms_until_with_audio_policy(
            AdvanceConstraints::new(MachineTime::from_ticks(2000)),
            2000,
            AudioProcessingMode::Disabled,
            inactive_software_wait,
        )
        .unwrap();

    // Z80 still observed $F2 readback == 0x03 and wrote YM2413 registers.
    assert_eq!(runtime.machine().bridge().cpu().registers().bc >> 8, 0x03);
    assert_eq!(runtime.fm_audio_control(), 0x03);
    assert_eq!(runtime.machine().ym2413().unwrap().register(0x30), 0x20);
    // ADR-0014: AudioProcessingMode::Disabled must skip synthesis clocks!
    assert_eq!(
        runtime
            .machine()
            .ym2413()
            .unwrap()
            .clock_divider_remainder(),
        0
    );
    assert_eq!(
        runtime
            .machine()
            .ym2413()
            .unwrap()
            .current_output()
            .mixed_sum,
        0
    );
    assert_eq!(runtime.machine().psg().input_divider_phase(), 0);
}
