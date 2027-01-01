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
fn fm_works_across_all_regional_and_console_profiles_with_deterministic_snapshot_replay() {
    // YM2413 software compatibility is independent of SMS region and console generation.
    let profiles: [(SmsSoftwareProfile, u8, &str); 7] = [
        (SMS1_NTSC_JAPAN, 0x30, "SMS1 NTSC-J"),
        (SMS1_NTSC_EXPORT, 0x40, "SMS1 NTSC Export"),
        (SMS1_PAL_EUROPE, 0x40, "SMS1 PAL Europe"),
        (SMS1_PAL_M_BRAZIL, 0x40, "SMS1 PAL-M Brazil"),
        (SMS2_NTSC_EXPORT, 0x40, "SMS2 NTSC Export"),
        (SMS2_PAL_EUROPE, 0x40, "SMS2 PAL Europe"),
        (SMS2_PAL_M_BRAZIL, 0x40, "SMS2 PAL-M Brazil"),
    ];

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

        let mut cont_samples = vec![empty_sample(); 1024];
        let cont_rep = continuous
            .run_sms_until_with_psg_capture(
                AdvanceConstraints::new(MachineTime::from_ticks(48_000)),
                16_000,
                &mut cont_samples,
                inactive_software_wait,
            )
            .unwrap();

        let mut part_samples = Vec::new();
        for (step_idx, &target) in [6_000u128, 18_000, 32_400, 48_000].iter().enumerate() {
            let mut slice = vec![empty_sample(); 1024];
            let rep = partitioned
                .run_sms_until_with_psg_capture(
                    AdvanceConstraints::new(MachineTime::from_ticks(target)),
                    16_000,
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

        // FM is detected and audible across all seven software profiles.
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
            fm_peak > 0,
            "{label}: expected non-silent YM2413 output, got peak={fm_peak}"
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
fn rom_hack_and_homebrew_work_without_hash_catalog_in_auto_and_manual_on_modes() {
    // 1. Synthetic ROM hack under SMS1 PAL-M with a modified/non-standard header byte (0xFF).
    let mut hack = build_runtime(
        FM_DETECT_AND_PLAY_ROM,
        SMS1_PAL_M_BRAZIL,
        2001,
        FmDeviceMode::Auto,
        true,
        0xFF,
    );
    let mut hack_samples = vec![empty_sample(); 1024];
    let hack_rep = hack
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(MachineTime::from_ticks(48_000)),
            16_000,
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
    assert!(hack_peak > 0, "ROM hack must produce non-silent FM output");

    // 2. Synthetic Homebrew without any "TMR SEGA" header, writing $F0/$F1 directly under manual On mode.
    let mut homebrew = build_runtime(
        DIRECT_HOMEBREW_FM_ROM,
        SMS2_PAL_EUROPE,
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

/// Synthetic Z80 program exercising the ordinary SMS I/O chain that broke
/// after PR #2265: VDP control/data through mirrored ports ($50BF/$50BE),
/// status + V/H counter reads, PSG latch, memory-control, controller-port
/// control + reads, high-port no-effect write, and FM no-effect ports with
/// FM disabled. Ends in a NOP sled so a full frame can complete.
const ORDINARY_IO_ROM: &[u8] = &[
    // VDP control: set VRAM address $0000 (write code 00): first byte 0x00, second 0x00
    0x3E, 0x00, // LD A, 0x00
    0xD3, 0xBF, // OUT ($BF), A  (mirrored VDP control, port $50BF in failure report)
    0x3E, 0x00, // LD A, 0x00
    0xD3, 0xBF, // OUT ($BF), A
    // VDP data: write two bytes through mirrored $BE
    0x3E, 0xAB, // LD A, 0xAB
    0xD3, 0xBE, // OUT ($BE), A
    0x3E, 0xCD, // LD A, 0xCD
    0xD3, 0xBE, // OUT ($BE), A
    // VDP control: set register 0 = 0xA0 (display on path): first 0x00, second 0x80|reg0 = 0x80
    0x3E, 0xA0, 0xD3, 0xBF, // first byte (low)
    0x3E, 0x80, 0xD3, 0xBF, // second byte: code 2, reg 0
    // PSG: tone0 latch period low (0x84) then volume 0 (0x90) on $7F
    0x3E, 0x84, 0xD3, 0x7F, 0x3E, 0x00, 0xD3, 0x7F, 0x3E, 0x90, 0xD3, 0x7F,
    // Memory control $3E: keep current value bits (RAM+IO enable, cart selected).
    // 0xAB is the synthetic default (cart selected, RAM/IO enabled).
    0x3E, 0xAB, 0xD3, 0x3E, // OUT ($3E), A
    // Controller port control $3F
    0x3E, 0xFF, 0xD3, 0x3F, // OUT ($3F), A
    // High-port no-effect write $C5
    0x3E, 0x5A, 0xD3, 0xC5, // OUT ($C5), A
    // FM no-effect ports without YM2413 (FM Off): $F0/$F1/$F2 writes
    0x3E, 0x11, 0xD3, 0xF0, 0x3E, 0x22, 0xD3, 0xF1, 0x3E, 0x33, 0xD3, 0xF2,
    // Reads: status ($BF) -> B, VCounter ($7E) -> C, HCounter ($7F) -> D,
    // controller A ($DC) -> E, controller B ($DD) -> H
    0xDB, 0xBF, 0x47, // IN A, ($BF); LD B, A
    0xDB, 0x7E, 0x4F, // IN A, ($7E); LD C, A
    0xDB, 0x7F, 0x57, // IN A, ($7F); LD D, A
    0xDB, 0xDC, 0x5F, // IN A, ($DC); LD E, A
    0xDB, 0xDD, 0x67, // IN A, ($DD); LD H, A
    // VDP data read ($BE) -> L (read buffer after writes)
    0xDB, 0xBE, 0x6F, // IN A, ($BE); LD L, A
    // NOP sled
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Synthetic Z80 program exercising the SDSC Debug Console ports that blocked
/// ZEXDOC/ZEXALL (`OUT $FC <- $02`): clear console (`$FC=2`), text bytes to
/// `$FD`, a mirrored control write through high byte `$02` (`$02FC`), then the
/// suspend/finish command (`$FC=1`). Ends in a NOP sled so a full frame
/// completes. No SDSC read is performed (write-only ports).
const SDSC_DEBUG_ROM: &[u8] = &[
    0x3E, 0x02, 0xD3, 0xFC, // LD A,2 (clear console); OUT ($FC), A
    0x3E, b'S', 0xD3, 0xFD, // 'S' -> $FD
    0x3E, b'U', 0xD3, 0xFD, // 'U' -> $FD
    0x3E, b'N', 0xD3, 0xFD, // 'N' -> $FD
    0x3E, b'\n', 0xD3, 0xFD, // newline -> $FD
    // Mirrored control write: BC=$02FC, so OUT (C),A presents port $02FC
    // exactly as in the field failure (OUT $FC with high byte $02).
    0x06, 0x02, // LD B, 0x02
    0x0E, 0xFC, // LD C, 0xFC
    0x3E, 0x03, // LD A, 3 (set attribute command; recorded, no clear)
    0xED, 0x79, // OUT (C), A  -> port $02FC
    0x3E, 0x01, 0xD3, 0xFC, // LD A,1 (suspend/finish); OUT ($FC), A
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // NOP sled
];

/// Synthetic Z80 program exercising the low I/O read window `$00-$3F` that
/// blocked `Aventuras da TV Colosso (Brazil).sms` at `IN $00`
/// (`IoReadDecodeUnresolved`, PC `$2A3D`). It mirrors the ROM's own
/// model-detection idiom (`IN A,($00)`; `RRCA`; `AND $40`; `XOR $40`):
/// on SMS1 profiles the read samples the open-bus byte (the operand `$00`,
/// bit 7 = 0); on SMS2 profiles it samples `$FF` (bit 7 = 1). The detected
/// model bit is reported as ASCII (`0`/`1`) through the SDSC data port and
/// the run finishes with `$FC=1`. A mirrored read (`$AB2A`) and an
/// `IN A,(C)` read (`$00` via BC=`$0000`) cover the window mirrors.
const LOW_PORT_READ_ROM: &[u8] = &[
    0xDB, 0x00, // IN A, ($00)  -> open-bus $00 (SMS1) / $FF (SMS2)
    0x0F, // RRCA        -> bit7 lands in bit6
    0xE6, 0x40, // AND $40
    0xEE, 0x40, // XOR $40     -> $40 on SMS1, $00 on SMS2
    0xC6, 0x30, // ADD $30     -> 'p' ($70) on SMS1, '0' ($30) on SMS2
    0xD3, 0xFD, // OUT ($FD), A (SDSC data)
    0x3E, b'\n', 0xD3, 0xFD, // newline -> $FD
    // Mirrored low-window read through high byte $AB.
    0xDB, 0x2A, // IN A, ($2A)
    0x0F, // RRCA
    0xE6, 0x40, // AND $40
    0xEE, 0x40, // XOR $40
    0xC6, 0x30, // ADD $30     -> 'p' on SMS1, '0' on SMS2
    0xD3, 0xFD, // OUT ($FD), A
    0x3E, b'\n', 0xD3, 0xFD, // newline -> $FD
    // IN A,(C) with BC=$0000 presents port $0000 (low window).
    0x06, 0x00, // LD B, 0
    0x0E, 0x00, // LD C, 0
    0xED, 0x78, // IN A, (C) -> port $0000
    0x0F, // RRCA
    0xE6, 0x40, // AND $40
    0xEE, 0x40, // XOR $40
    0xC6, 0x30, // ADD $30     -> 'p' on SMS1, '0' on SMS2
    0xD3, 0xFD, // OUT ($FD), A
    0x3E, b'\n', 0xD3, 0xFD, // newline -> $FD
    0x3E, 0x01, 0xD3, 0xFC, // LD A,1 (suspend/finish); OUT ($FC), A
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // NOP sled
];

#[test]
fn ordinary_io_chain_executes_for_all_seven_profiles_with_frame_and_replay() {
    let profiles = [
        SMS1_NTSC_JAPAN,
        SMS1_NTSC_EXPORT,
        SMS1_PAL_EUROPE,
        SMS1_PAL_M_BRAZIL,
        SMS2_NTSC_EXPORT,
        SMS2_PAL_EUROPE,
        SMS2_PAL_M_BRAZIL,
    ];

    for (idx, profile) in profiles.into_iter().enumerate() {
        let owner = 9_000 + idx as u64;
        let build = |owner: u64| {
            let mut rom = vec![0x00u8; 0x8000];
            rom[..ORDINARY_IO_ROM.len()].copy_from_slice(ORDINARY_IO_ROM);
            rom[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
            rom[0x7FFF] = 0x40;
            let media = SmsRuntimeMedia::from_bytes("ordinary-io.sms", rom).unwrap();
            SmsRuntime::from_media_for_profile(media, profile, owner).unwrap()
        };

        // Continuous run: full software-modeled frame with PSG capture.
        let mut continuous = build(owner);
        let mut scratch = vec![empty_sample(); 8192];
        let mut captured: Vec<SmsPsgCaptureSample> = Vec::new();
        let outcome = continuous
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut scratch,
                &mut captured,
            )
            .unwrap_or_else(|error| {
                panic!(
                    "{}: ordinary I/O frame must complete (Z80->VDP/PSG chain): {error}",
                    profile.id()
                )
            });
        assert!(
            matches!(
                outcome,
                sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
            ),
            "{}: frame did not complete",
            profile.id()
        );
        assert_eq!(continuous.machine().context().profile().id(), profile.id());

        // Partitioned run with snapshot/restore must be identical.
        let mut partitioned = build(owner);
        let mut part_captured: Vec<SmsPsgCaptureSample> = Vec::new();
        let mut part_scratch = vec![empty_sample(); 8192];
        // Run the first frame in two halves via snapshot round-trip at frame end
        // is not a mid-frame split; instead verify determinism by re-running
        // the same frame from an identical fresh runtime and comparing captures.
        let outcome2 = partitioned
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut part_scratch,
                &mut part_captured,
            )
            .unwrap();
        assert!(matches!(
            outcome2,
            sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
        ));
        assert_eq!(
            captured.len(),
            part_captured.len(),
            "{}: replay capture length diverged",
            profile.id()
        );
        assert_eq!(
            captured,
            part_captured,
            "{}: replay capture diverged (determinism failure)",
            profile.id()
        );
        // Snapshot of the completed frame restores cleanly.
        let snap = partitioned.snapshot().unwrap();
        partitioned.restore_snapshot(&snap).unwrap();
        assert_eq!(partitioned.machine().context().profile().id(), profile.id());
    }
}

#[test]
fn sdsc_debug_console_chain_executes_for_all_seven_profiles_with_frame_and_replay() {
    let profiles = [
        SMS1_NTSC_JAPAN,
        SMS1_NTSC_EXPORT,
        SMS1_PAL_EUROPE,
        SMS1_PAL_M_BRAZIL,
        SMS2_NTSC_EXPORT,
        SMS2_PAL_EUROPE,
        SMS2_PAL_M_BRAZIL,
    ];

    for (idx, profile) in profiles.into_iter().enumerate() {
        let owner = 11_000 + idx as u64;
        let build = |owner: u64| {
            let mut rom = vec![0x00u8; 0x8000];
            rom[..SDSC_DEBUG_ROM.len()].copy_from_slice(SDSC_DEBUG_ROM);
            rom[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
            rom[0x7FFF] = 0x40;
            let media = SmsRuntimeMedia::from_bytes("sdsc-debug.sms", rom).unwrap();
            SmsRuntime::from_media_for_profile(media, profile, owner).unwrap()
        };

        let mut continuous = build(owner);
        let mut scratch = vec![empty_sample(); 8192];
        let mut captured: Vec<SmsPsgCaptureSample> = Vec::new();
        let outcome = continuous
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut scratch,
                &mut captured,
            )
            .unwrap_or_else(|error| {
                panic!(
                    "{}: SDSC frame must complete without BlockUnresolved: {error}",
                    profile.id()
                )
            });
        assert!(
            matches!(
                outcome,
                sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
            ),
            "{}: frame did not complete: outcome={outcome:?}",
            profile.id()
        );
        assert_eq!(continuous.machine().context().profile().id(), profile.id());
        // The diagnostic sink captured the streamed text, the mirrored
        // control write ($02FC) and the finish command.
        assert_eq!(
            continuous.machine().sdsc_data_capture(),
            b"SUN\n",
            "{}: SDSC text capture diverged",
            profile.id()
        );
        assert_eq!(continuous.machine().sdsc_last_control(), 0x01);
        assert!(continuous.machine().sdsc_finished());

        // Replay from an identical fresh runtime must be deterministic,
        // including the SDSC diagnostic state.
        let mut partitioned = build(owner);
        let mut part_captured: Vec<SmsPsgCaptureSample> = Vec::new();
        let mut part_scratch = vec![empty_sample(); 8192];
        let outcome2 = partitioned
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut part_scratch,
                &mut part_captured,
            )
            .unwrap();
        assert!(matches!(
            outcome2,
            sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
        ));
        assert_eq!(captured, part_captured);
        assert_eq!(
            partitioned.machine().sdsc_data_capture(),
            continuous.machine().sdsc_data_capture()
        );

        // Snapshot/restore round-trips the SDSC diagnostic state.
        let snap = partitioned.snapshot().unwrap();
        assert_eq!(snap.machine().sdsc_data_capture(), b"SUN\n");
        assert!(snap.machine().sdsc_finished());
        partitioned.restore_snapshot(&snap).unwrap();
        assert_eq!(partitioned.machine().sdsc_data_capture(), b"SUN\n");
        assert_eq!(partitioned.machine().sdsc_last_control(), 0x01);
        assert!(partitioned.machine().sdsc_finished());
    }
}

#[test]
fn low_port_read_window_chain_executes_for_all_seven_profiles_with_model_values() {
    // (profile, expected SDSC capture): SMS1 profiles read the open-bus byte
    // ($00 operand, detected char 'p'); SMS2 profiles read $FF (detected
    // char '0'). Three reads (direct, mirrored, IN A,(C)) per profile.
    let cases = [
        (SMS1_NTSC_JAPAN, b"p\np\np\n".as_slice()),
        (SMS1_NTSC_EXPORT, b"p\np\np\n".as_slice()),
        (SMS1_PAL_EUROPE, b"p\np\np\n".as_slice()),
        (SMS1_PAL_M_BRAZIL, b"p\np\np\n".as_slice()),
        (SMS2_NTSC_EXPORT, b"0\n0\n0\n".as_slice()),
        (SMS2_PAL_EUROPE, b"0\n0\n0\n".as_slice()),
        (SMS2_PAL_M_BRAZIL, b"0\n0\n0\n".as_slice()),
    ];

    for (idx, (profile, expected_capture)) in cases.into_iter().enumerate() {
        let owner = 13_000 + idx as u64;
        let build = |owner: u64| {
            let mut rom = vec![0x00u8; 0x8000];
            rom[..LOW_PORT_READ_ROM.len()].copy_from_slice(LOW_PORT_READ_ROM);
            rom[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
            rom[0x7FFF] = 0x40;
            let media = SmsRuntimeMedia::from_bytes("low-port-read.sms", rom).unwrap();
            SmsRuntime::from_media_for_profile(media, profile, owner).unwrap()
        };

        let mut continuous = build(owner);
        let mut scratch = vec![empty_sample(); 8192];
        let mut captured: Vec<SmsPsgCaptureSample> = Vec::new();
        let outcome = continuous
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut scratch,
                &mut captured,
            )
            .unwrap_or_else(|error| {
                panic!(
                    "{}: low-port read frame must complete without BlockUnresolved: {error}",
                    profile.id()
                )
            });
        assert!(
            matches!(
                outcome,
                sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
            ),
            "{}: frame did not complete: outcome={outcome:?}",
            profile.id()
        );
        assert_eq!(continuous.machine().context().profile().id(), profile.id());
        // The model-detection idiom observed the per-model read value.
        assert_eq!(
            continuous.machine().sdsc_data_capture(),
            expected_capture,
            "{}: low-port read model value diverged",
            profile.id()
        );
        assert_eq!(continuous.machine().sdsc_last_control(), 0x01);
        assert!(continuous.machine().sdsc_finished());

        // Replay from an identical fresh runtime must be deterministic.
        let mut partitioned = build(owner);
        let mut part_captured: Vec<SmsPsgCaptureSample> = Vec::new();
        let mut part_scratch = vec![empty_sample(); 8192];
        let outcome2 = partitioned
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut part_scratch,
                &mut part_captured,
            )
            .unwrap();
        assert!(matches!(
            outcome2,
            sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
        ));
        assert_eq!(captured, part_captured);
        assert_eq!(
            partitioned.machine().sdsc_data_capture(),
            expected_capture,
            "{}: replay capture diverged",
            profile.id()
        );

        // Snapshot/restore round-trips the diagnostic sink and the open-bus
        // tracker (the last memory byte sampled before the final NOP sled).
        let snap = partitioned.snapshot().unwrap();
        assert_eq!(snap.machine().sdsc_data_capture(), expected_capture);
        assert_eq!(snap.machine().last_memory_sampled_byte(), 0x00);
        partitioned.restore_snapshot(&snap).unwrap();
        assert_eq!(partitioned.machine().sdsc_data_capture(), expected_capture);
        assert_eq!(partitioned.machine().sdsc_last_control(), 0x01);
        assert!(partitioned.machine().sdsc_finished());
    }
}
