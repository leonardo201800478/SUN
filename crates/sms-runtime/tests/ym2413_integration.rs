#![forbid(unsafe_code)]

//! Integrated CHRONOS + Z80 + SMS Runtime + YM2413 (OPLL) conformance tests.
//!
//! Covers all mandatory regional, hack, homebrew, detection, manual-mode,
//! disabled-mode, and deterministic snapshot/replay scenarios using synthetic
//! ROM fixtures (no copyrighted commercial ROMs).

use sun_audio_policy::AudioProcessingMode;
use sun_bus_core::WaitSource;
use sun_chronos_coordinator::AdvanceConstraints;
use sun_chronos_time::MachineTime;
use sun_sms_machine::{
    FmDeviceMode, SMS1_NTSC_EXPORT, SMS1_NTSC_JAPAN, SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL,
    SMS2_NTSC_EXPORT, SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL, SmsPsgCaptureSample, SmsSoftwareProfile,
    WaitSampleInput,
};
use sun_sms_psg::PsgDigitalOutput;
use sun_sms_runtime::{SmsRuntime, SmsRuntimeMedia};

/// Synthetic Z80 program that:
/// 1. Writes 0x03 (PSG+FM) to $F2 and reads $F2 back into B (FM detection).
/// 2. Writes YM2413 channel 0: preset 2 (Guitar), vol 0, F-num 0x110, block 4, key-on.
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

/// Synthetic PSG-only ROM that never touches $F0, $F1, or $F2.
const PSG_ONLY_ROM: &[u8] = &[
    0x3E, 0x84, 0xD3, 0x7F, 0x3E, 0x00, 0xD3, 0x7F, 0x3E, 0x90, 0xD3, 0x7F, 0x00, 0x00,
];

/// Synthetic ROM that performs only a single isolated write to $F0 and nothing else.
const SINGLE_ISOLATED_FM_WRITE_ROM: &[u8] = &[
    0x3E, 0x30, 0xD3, 0xF0, // single isolated write to $F0
    0x00, 0x00, 0x00, 0x00,
];

/// Synthetic Homebrew / unknown ROM that writes YM2413 registers directly without $F2 probing.
const DIRECT_HOMEBREW_FM_ROM: &[u8] = &[
    // No "TMR SEGA" header, no $F2 readback — direct YM2413 register writes
    0x3E, 0x30, 0xD3, 0xF0, 0x3E, 0x20, 0xD3, 0xF1, // inst 2, vol 0
    0x3E, 0x10, 0xD3, 0xF0, 0x3E, 0x20, 0xD3, 0xF1, // fnum low
    0x3E, 0x20, 0xD3, 0xF0, 0x3E, 0x19, 0xD3, 0xF1, // key-on, block 4
    0x00, 0x00, 0x00, 0x00,
];

fn build_runtime(
    program: &[u8],
    profile: SmsSoftwareProfile,
    owner: u64,
    mode: FmDeviceMode,
    include_sega_header: bool,
    region_code_byte: u8,
) -> SmsRuntime {
    let mut rom = vec![0x00u8; 0x8000];
    rom[..program.len()].copy_from_slice(program);
    if include_sega_header {
        rom[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
        rom[0x7FFF] = region_code_byte;
    }
    let media = SmsRuntimeMedia::from_bytes("ym2413-synthetic.sms", rom).unwrap();
    let mut runtime = SmsRuntime::from_media_for_profile(media, profile, owner).unwrap();
    runtime.set_fm_mode(mode);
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
    let mut runtime = build_runtime(
        FM_DETECT_AND_PLAY_ROM,
        SMS1_NTSC_JAPAN,
        100,
        FmDeviceMode::Auto,
        true,
        0x30, // SMS Japan header
    );
    let mut samples = vec![empty_sample(); 512];
    let report = runtime
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(24_000)),
            8000,
            &mut samples,
            inactive_software_wait,
        )
        .unwrap();

    assert_eq!(runtime.machine().bridge().cpu().registers().bc >> 8, 0x03);
    assert_eq!(runtime.fm_audio_control(), 0x03);
    assert_eq!(runtime.fm_usage_observation().control_writes, 1);
    assert_eq!(runtime.fm_usage_observation().control_reads, 1);
    assert!(runtime.fm_usage_observation().fm_usage_confirmed());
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
    assert!(captured.iter().any(|s| s.fm_audio_control == 0x03));
}

#[test]
fn fm_works_for_admitted_sms1_japan_profile_with_deterministic_snapshot_replay() {
    // YM2413 I/O is admitted only by the SMS1 Japan software contract.
    let profiles: [(SmsSoftwareProfile, u8, &str); 1] =
        [(SMS1_NTSC_JAPAN, 0x30, "SMS1 NTSC-J")];

    for (idx, (profile, region_byte, label)) in profiles.into_iter().enumerate() {
        let owner = 1_000 + idx as u64;
        let mut continuous = build_runtime(
            FM_DETECT_AND_PLAY_ROM,
            profile,
            owner,
            FmDeviceMode::Auto,
            true,
            region_byte,
        );
        let mut partitioned = build_runtime(
            FM_DETECT_AND_PLAY_ROM,
            profile,
            owner,
            FmDeviceMode::Auto,
            true,
            region_byte,
        );

        let mut cont_samples = vec![empty_sample(); 512];
        let cont_rep = continuous
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(12_000)),
                4000,
                &mut cont_samples,
                inactive_software_wait,
            )
            .unwrap();

        let mut part_samples = Vec::new();
        for (step_idx, &target) in [1_500u128, 4_500, 8_100, 12_000].iter().enumerate() {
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

            if step_idx == 1 {
                let snap = partitioned.snapshot().unwrap();
                assert_eq!(snap.machine().fm_mode(), FmDeviceMode::Auto);
                assert!(snap.machine().ym2413().is_some());
                partitioned.restore_snapshot(&snap).unwrap();
            }
        }

        // FM is detected and audible for the explicitly admitted SMS1 Japan profile.
        assert_eq!(
            continuous.machine().bridge().cpu().registers().bc >> 8,
            0x03,
            "{label}: FM $F2 readback failed"
        );
        assert!(
            continuous.fm_usage_observation().fm_usage_confirmed(),
            "{label}: FM dynamic usage not confirmed"
        );
        let fm_peak = cont_samples[..cont_rep.samples_written]
            .iter()
            .filter_map(|s| s.fm_output)
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        assert!(
            fm_peak > 20,
            "{label}: expected audible FM, got peak={fm_peak}"
        );

        // Deterministic continuous vs partitioned + snapshot/restore equivalence!
        assert_eq!(cont_rep.samples_written, part_samples.len(), "{label}");
        assert_eq!(
            &cont_samples[..cont_rep.samples_written],
            part_samples.as_slice(),
            "{label}: capture stream diverged after snapshot/restore"
        );
        assert_eq!(
            continuous.machine().ym2413().unwrap().snapshot(),
            partitioned.machine().ym2413().unwrap().snapshot(),
            "{label}: YM2413 snapshot diverged"
        );
        assert_eq!(
            continuous.fm_usage_observation(),
            partitioned.fm_usage_observation(),
            "{label}: FM usage counters diverged"
        );
    }
}

#[test]
fn fm_io_remains_blocked_for_profiles_without_an_admitted_contract() {
    let profiles = [
        (SMS1_NTSC_EXPORT, "SMS1 NTSC Export"),
        (SMS1_PAL_EUROPE, "SMS1 PAL Europe"),
        (SMS1_PAL_M_BRAZIL, "SMS1 PAL-M Brazil"),
        (SMS2_NTSC_EXPORT, "SMS2 NTSC Export"),
        (SMS2_PAL_EUROPE, "SMS2 PAL Europe"),
        (SMS2_PAL_M_BRAZIL, "SMS2 PAL-M Brazil"),
    ];

    for (idx, (profile, label)) in profiles.into_iter().enumerate() {
        let mut runtime = build_runtime(
            FM_DETECT_AND_PLAY_ROM,
            profile,
            1_500 + idx as u64,
            FmDeviceMode::Auto,
            true,
            0x40,
        );
        let mut samples = vec![empty_sample(); 512];
        runtime
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(12_000)),
                4000,
                &mut samples,
                inactive_software_wait,
            )
            .unwrap();

        assert_eq!(runtime.fm_audio_control(), 0, "{label}: FM control must remain disabled");
        assert!(
            !runtime.fm_usage_observation().fm_usage_confirmed(),
            "{label}: SMS1 Japan-only FM contract must not authorize this profile"
        );
        assert_eq!(
            runtime.machine().ym2413().unwrap().register(0x30),
            0,
            "{label}: unadmitted profile must not commit YM2413 register writes"
        );
    }
}

#[test]
fn rom_hack_and_homebrew_work_without_hash_catalog_in_auto_and_manual_on_modes() {
    // 1. Synthetic ROM hack under the admitted SMS1 Japan profile with a modified/non-standard header byte (0xFF).
    let mut hack = build_runtime(
        FM_DETECT_AND_PLAY_ROM,
        SMS1_NTSC_JAPAN,
        2001,
        FmDeviceMode::Auto,
        true,
        0xFF,
    );
    let mut hack_samples = vec![empty_sample(); 512];
    let hack_rep = hack
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(24_000)),
            8000,
            &mut hack_samples,
            inactive_software_wait,
        )
        .unwrap();
    assert!(hack.fm_usage_observation().fm_usage_confirmed());
    let hack_peak = hack_samples[..hack_rep.samples_written]
        .iter()
        .filter_map(|s| s.fm_output)
        .map(i32::abs)
        .max()
        .unwrap_or(0);
    assert!(hack_peak > 20, "ROM hack must produce audible FM output");

    // 2. Synthetic Homebrew without any "TMR SEGA" header, writing $F0/$F1 directly under manual On mode.
    let mut homebrew = build_runtime(
        DIRECT_HOMEBREW_FM_ROM,
        SMS1_NTSC_JAPAN,
        2002,
        FmDeviceMode::On,
        false,
        0x00,
    );
    let mut hb_samples = vec![empty_sample(); 512];
    let hb_rep = homebrew
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(24_000)),
            8000,
            &mut hb_samples,
            inactive_software_wait,
        )
        .unwrap();
    assert_eq!(homebrew.fm_mode(), FmDeviceMode::On);
    assert!(homebrew.fm_usage_observation().fm_usage_confirmed());
    let hb_peak = hb_samples[..hb_rep.samples_written]
        .iter()
        .filter_map(|s| s.fm_output)
        .map(i32::abs)
        .max()
        .unwrap_or(0);
    assert!(
        hb_peak > 20,
        "Homebrew under manual On mode must produce audible FM output"
    );
}

#[test]
fn non_fm_rom_and_single_isolated_write_do_not_falsely_confirm_fm_usage() {
    // 1. PSG-only ROM in Auto mode never confirms FM usage and leaves $F2 == 0.
    let mut psg_only = build_runtime(
        PSG_ONLY_ROM,
        SMS1_NTSC_EXPORT,
        3001,
        FmDeviceMode::Auto,
        true,
        0x40,
    );
    let mut samples = vec![empty_sample(); 256];
    let rep = psg_only
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(6_000)),
            2000,
            &mut samples,
            inactive_software_wait,
        )
        .unwrap();
    assert!(!psg_only.fm_usage_observation().fm_usage_confirmed());
    assert_eq!(psg_only.fm_audio_control(), 0);
    assert!(
        samples[..rep.samples_written]
            .iter()
            .all(|s| s.fm_output == Some(0))
    );

    // 2. Single isolated write to $F0 is NOT sufficient proof of FM usage.
    let mut single_write = build_runtime(
        SINGLE_ISOLATED_FM_WRITE_ROM,
        SMS1_NTSC_JAPAN,
        3002,
        FmDeviceMode::Auto,
        false,
        0x00,
    );
    let mut sw_samples = vec![empty_sample(); 256];
    let _ = single_write
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(3_000)),
            1000,
            &mut sw_samples,
            inactive_software_wait,
        )
        .unwrap();
    assert_eq!(single_write.fm_usage_observation().address_writes, 1);
    assert_eq!(single_write.fm_usage_observation().data_writes, 0);
    assert!(
        !single_write.fm_usage_observation().fm_usage_confirmed(),
        "a single isolated FM port write must not confirm FM compatibility"
    );
}

#[test]
fn fm_disabled_mode_produces_zero_fm_effects_even_on_fm_roms() {
    let mut disabled = build_runtime(
        FM_DETECT_AND_PLAY_ROM,
        SMS1_NTSC_JAPAN,
        4001,
        FmDeviceMode::Off,
        true,
        0x30,
    );
    let mut samples = vec![empty_sample(); 512];
    let rep = disabled
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(12_000)),
            4000,
            &mut samples,
            inactive_software_wait,
        )
        .unwrap();

    assert_eq!(disabled.fm_mode(), FmDeviceMode::Off);
    assert!(disabled.machine().ym2413().is_none());
    assert_eq!(disabled.fm_audio_control(), 0);
    assert!(!disabled.fm_usage_observation().fm_usage_confirmed());
    // With FM disabled, $F2 readback falls through to ControllerPortA (0xFF), not 0x03.
    assert_ne!(disabled.machine().bridge().cpu().registers().bc >> 8, 0x03);
    assert!(
        samples[..rep.samples_written]
            .iter()
            .all(|s| s.fm_output.is_none())
    );
}

#[test]
fn audio_processing_mode_disabled_skips_ym2413_clocks_without_affecting_f2_or_z80() {
    let mut runtime = build_runtime(
        FM_DETECT_AND_PLAY_ROM,
        SMS1_NTSC_JAPAN,
        5001,
        FmDeviceMode::Auto,
        true,
        0x30,
    );
    let _report = runtime
        .run_sms_until_with_audio_policy(
            AdvanceConstraints::new(MachineTime::from_ticks(6_000)),
            2000,
            AudioProcessingMode::Disabled,
            inactive_software_wait,
        )
        .unwrap();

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
