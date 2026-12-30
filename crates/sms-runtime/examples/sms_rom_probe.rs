//! End-to-end probe for a user-supplied or generated SMS ROM.
//!
//! The ROM path is supplied at invocation time and read through SmsRuntimeMedia.
//! The optional --strict mode is intended for synthetic quick diagnostics in CI:
//! it requires a green result marker, D=0, a completed Mode 4 frame, and active
//! PSG capture. The compatibility bypass and Sega Standard mapper are explicit
//! software-model choices, not claims about physical power-on behavior.
//!
//! Usage:
//!   cargo run --release -p sun-sms-runtime --example sms_rom_probe -- \
//!     /path/to/game.sms [frames] [optional-output-directory] [--strict]

use std::{
    collections::HashSet,
    env,
    error::Error,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

use sun_chronos_time::MachineTime;
use sun_sms_psg::PsgDigitalOutput;
use sun_sms_runtime::{
    CartridgeSramSize, SMS1_NTSC_EXPORT, SMS1_NTSC_JAPAN, SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL,
    SMS2_NTSC_EXPORT, SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL, SmsControllerInput, SmsPsgCaptureSample,
    SmsRuntime, SmsRuntimeBootMode, SmsRuntimeCompletedFrame, SmsRuntimeMedia,
};

const DEFAULT_FRAME_LIMIT: u64 = 360;
const CAPTURE_SCRATCH_SAMPLES: usize = 64;

fn main() -> Result<(), Box<dyn Error>> {
    let mut strict = false;
    let mut acceptance = false;
    let mut require_psg = false;
    let mut cartridge_sram: Option<CartridgeSramSize> = None;
    let mut profile = SMS1_NTSC_JAPAN;
    let mut positional = Vec::new();
    let mut raw_args = env::args().skip(1);
    while let Some(argument) = raw_args.next() {
        match argument.as_str() {
            "--strict" => strict = true,
            "--acceptance" => acceptance = true,
            "--require-psg" => require_psg = true,
            "--profile" => {
                let value = raw_args
                    .next()
                    .ok_or("--profile requires a profile id (e.g. sms2-pal)")?;
                profile = match value.to_ascii_lowercase().as_str() {
                    "sms1-ntsc-japan" => SMS1_NTSC_JAPAN,
                    "sms1-ntsc-export" | "sms1-ntsc" => SMS1_NTSC_EXPORT,
                    "sms1-pal-m" | "sms1-pal-m-brazil" => SMS1_PAL_M_BRAZIL,
                    "sms1-pal" | "sms1-pal-europe" => SMS1_PAL_EUROPE,
                    "sms2-ntsc" | "sms2-ntsc-export" => SMS2_NTSC_EXPORT,
                    "sms2-pal-m" | "sms2-pal-m-brazil" => SMS2_PAL_M_BRAZIL,
                    "sms2-pal" | "sms2-pal-europe" => SMS2_PAL_EUROPE,
                    other => return Err(format!("unsupported --profile '{other}'").into()),
                };
            }
            "--sram" => {
                let value = raw_args
                    .next()
                    .ok_or("--sram requires a capacity: 8k, 16k, or 32k")?;
                cartridge_sram = Some(match value.to_ascii_lowercase().as_str() {
                    "8k" | "8kib" => CartridgeSramSize::KiB8,
                    "16k" | "16kib" => CartridgeSramSize::KiB16,
                    "32k" | "32kib" => CartridgeSramSize::KiB32,
                    other => {
                        return Err(format!(
                            "unsupported --sram capacity '{other}' (use 8k, 16k, or 32k)"
                        )
                        .into());
                    }
                });
            }
            _ => positional.push(argument),
        }
    }
    if strict && acceptance {
        return Err("--strict and --acceptance are mutually exclusive".into());
    }
    let mut args = positional.into_iter();
    let Some(rom_path) = args.next() else {
        return Err(
            "usage: sms_rom_probe <ROM.sms> [frames] [optional-output-directory] [--strict]".into(),
        );
    };
    let frame_limit = args
        .next()
        .map(|value| value.parse::<u64>())
        .transpose()?
        .unwrap_or(DEFAULT_FRAME_LIMIT);
    let output_dir = args.next().map(PathBuf::from);
    if args.next().is_some() {
        return Err("too many positional arguments".into());
    }
    if (strict || acceptance) && frame_limit == 0 {
        return Err("strict/acceptance mode requires a non-zero frame limit".into());
    }
    if let Some(directory) = &output_dir {
        fs::create_dir_all(directory)?;
    }

    let media = SmsRuntimeMedia::read_file(&rom_path)?;
    println!(
        "MEDIA path={} size_bytes={} sha256={} sha1={} header={:?} mapper_detection={:?}",
        rom_path,
        media.size_bytes(),
        media.sha256_hex(),
        media.sha1_hex(),
        media.header(),
        media.mapper_detection()
    );
    println!(
        "BOOT profile={} mode=ExplicitCompatibilityFirmwareBypass initial_banks=[0,1,2] raster=software-modeled strict={} acceptance={} require_psg={}",
        profile.id(),
        strict,
        acceptance,
        require_psg
    );

    let mut runtime = SmsRuntime::from_media_for_profile_with_boot_mode_and_sram(
        media,
        profile,
        0x4B45_4E53,
        SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
        cartridge_sram,
    )?;
    let reset_registers = runtime.machine().bridge().cpu().registers();
    println!(
        "RESET pc={:04x} sp={:04x} de={:04x}",
        reset_registers.pc, reset_registers.sp, reset_registers.de
    );
    let mut capture_scratch = vec![
        SmsPsgCaptureSample {
            at: MachineTime::ZERO,
            output: PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [15; 4],
            },
        };
        CAPTURE_SCRATCH_SAMPLES
    ];
    let mut captured_samples = Vec::new();
    let mut completed_frames = 0_u64;
    let mut mode4_frames = 0_u64;
    let mut startup_unconfigured_frames = 0_u64;
    let mut post_startup_unconfigured_frames = 0_u64;
    let mut distinct_frame_digests = HashSet::new();
    let mut max_unique_colors = 0_usize;
    let mut max_non_black_pixels = 0_usize;
    let mut visibly_rendered_frames = 0_u64;
    let mut total_psg_samples = 0_usize;
    let mut total_psg_active_samples = 0_usize;
    let mut strict_success = false;
    let is_2048_sms = is_2048_sms_rom(&rom_path);

    for request_index in 0..frame_limit {
        // SMS "START" is the console Pause/NMI input, not joypad Button 1.
        let console_pause = !strict && is_2048_sms && scripted_console_pause(request_index);
        if console_pause {
            runtime.request_console_pause();
        }
        let input = if strict {
            SmsControllerInput::default()
        } else {
            scripted_input(request_index)
        };
        runtime.set_controller_input(input);
        let applied_input_label = if console_pause && input.player1_button_1 {
            "console-pause+b1"
        } else if console_pause {
            "console-pause"
        } else {
            input_label(input)
        };
        captured_samples.clear();
        let before = runtime.diagnostic_snapshot();
        let result = runtime.run_software_modeled_frame_with_psg_capture_and_software_wait(
            0,
            &mut capture_scratch,
            &mut captured_samples,
        );
        let after = runtime.diagnostic_snapshot();

        match result {
            Ok(sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete {
                frame,
                samples_written,
            }) => {
                completed_frames += 1;
                match &frame {
                    SmsRuntimeCompletedFrame::Mode4(frame) => {
                        let (digest, unique_colors, non_black_pixels) = frame_metrics(frame);
                        mode4_frames += 1;
                        distinct_frame_digests.insert(digest);
                        max_unique_colors = max_unique_colors.max(unique_colors);
                        max_non_black_pixels = max_non_black_pixels.max(non_black_pixels);
                        if unique_colors >= 2 && non_black_pixels >= 512 {
                            visibly_rendered_frames += 1;
                        }
                        let marker = marker_color(frame);
                        let registers = runtime.machine().bridge().cpu().registers();
                        let failure_code = (registers.de >> 8) as u8;
                        let failure_detail = registers.de as u8;
                        let (psg_active_samples, psg_logic_levels) =
                            psg_active_metrics(&captured_samples);
                        total_psg_samples += samples_written;
                        total_psg_active_samples += psg_active_samples;
                        let should_save = request_index == 0
                            || request_index == 1
                            || request_index % 30 == 0
                            || request_index + 1 == frame_limit;
                        let saved_path = if should_save {
                            output_dir
                                .as_deref()
                                .map(|directory| save_ppm(frame, directory))
                                .transpose()?
                        } else {
                            None
                        };
                        println!(
                            "FRAME request={} produced={} kind=Mode4 marker={} failure_code={} failure_detail={:02X} DE={:04X} digest_fnv1a64={digest:016x} colors={} non_black_pixels={} psg_samples={} psg_active_samples={} psg_logic_levels={:02b} pc={:04x}->{:04x} chronos_ticks={}->{} input={} image={}",
                            request_index,
                            completed_frames,
                            marker,
                            failure_code,
                            failure_detail,
                            registers.de,
                            unique_colors,
                            non_black_pixels,
                            samples_written,
                            psg_active_samples,
                            psg_logic_levels,
                            before.pc,
                            after.pc,
                            before.chronos_ticks,
                            after.chronos_ticks,
                            applied_input_label,
                            saved_path
                                .as_deref()
                                .map_or_else(|| "-".to_owned(), |path| path.display().to_string()),
                        );
                        if strict {
                            match marker {
                                "RED" => {
                                    return Err(format!(
                                        "ROM reported failure code D={failure_code}, detail E={failure_detail:02X} (DE={:04X}) at PC={:04X}",
                                        registers.de,
                                        after.pc
                                    )
                                    .into());
                                }
                                "GREEN" => {
                                    if failure_code != 0 {
                                        return Err(format!(
                                            "green marker with non-zero failure code D={failure_code}, detail E={failure_detail:02X}"
                                        )
                                        .into());
                                    }
                                    if samples_written == 0
                                        || psg_active_samples == 0
                                        || psg_logic_levels != 0b11
                                    {
                                        return Err(format!(
                                            "green marker without non-silent PSG capture: samples={samples_written} active={psg_active_samples} logic={psg_logic_levels:02b}"
                                        )
                                        .into());
                                    }
                                    println!(
                                        "STRICT PASS rom={} frame={} marker=GREEN failure_code=0 psg_active_samples={} psg_logic_levels={:02b}",
                                        rom_path,
                                        request_index,
                                        psg_active_samples,
                                        psg_logic_levels
                                    );
                                    strict_success = true;
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                    SmsRuntimeCompletedFrame::Unconfigured {
                        frame_index,
                        unconfigured_lines,
                        mode4_lines,
                        total_lines,
                    } => {
                        if request_index == 0 {
                            startup_unconfigured_frames += 1;
                        } else {
                            post_startup_unconfigured_frames += 1;
                        }
                        println!(
                            "FRAME request={} produced={} kind=Unconfigured index={} lines_unconfigured={} lines_mode4={} lines_total={} psg_samples={} pc={:04x}->{:04x} chronos_ticks={}->{} input={}",
                            request_index,
                            completed_frames,
                            frame_index,
                            unconfigured_lines,
                            mode4_lines,
                            total_lines,
                            samples_written,
                            before.pc,
                            after.pc,
                            before.chronos_ticks,
                            after.chronos_ticks,
                            applied_input_label,
                        );
                    }
                }
            }
            Ok(sun_sms_runtime::SmsRuntimeSoftwareFrameCaptureOutcome::StoppedBeforeBoundary {
                boundary,
                frame_index,
                scanline_index,
                collected_scanlines,
                samples_written,
            }) => {
                eprintln!(
                    "STOP before frame boundary frame={} line={} collected_scanlines={} psg_samples={} boundary={:?} diagnostic={:?}",
                    frame_index,
                    scanline_index,
                    collected_scanlines,
                    samples_written,
                    boundary,
                    after,
                );
                if strict || acceptance {
                    return Err(format!(
                        "strict/acceptance ROM probe stopped before frame boundary at PC={:04X}",
                        after.pc
                    )
                    .into());
                }
                break;
            }
            Err(error) => {
                eprintln!(
                    "ERROR after requested_frame={} completed_frames={} before={:?} after={:?} error={error:?}",
                    request_index, completed_frames, before, after,
                );
                eprintln!(
                    "ERROR_CPU_SNAPSHOT={:?}",
                    runtime.machine().bridge().cpu().snapshot(),
                );
                eprintln!(
                    "ERROR_ADAPTER_SNAPSHOT={:?}",
                    runtime.machine().bridge().adapter().snapshot(),
                );
                eprintln!(
                    "ERROR_NEXT_ACTION={:?}",
                    runtime.machine().bridge().cpu().next_action(),
                );
                if strict || acceptance {
                    return Err(format!("strict/acceptance ROM probe failed: {error:?}").into());
                }
                break;
            }
        }
    }

    println!(
        "SUMMARY requested_frames={} completed_frames={} final_diagnostic={:?}",
        frame_limit,
        completed_frames,
        runtime.diagnostic_snapshot(),
    );
    if strict && !strict_success {
        return Err(format!(
            "strict ROM probe did not produce a green result marker within {frame_limit} frames"
        )
        .into());
    }
    if acceptance {
        println!(
            "ACCEPTANCE rom={} requested_frames={} completed_frames={} mode4_frames={} startup_unconfigured_frames={} post_startup_unconfigured_frames={} distinct_frames={} visible_frames={} max_colors={} max_non_black_pixels={} psg_samples={} psg_active_channel_samples={}",
            rom_path,
            frame_limit,
            completed_frames,
            mode4_frames,
            startup_unconfigured_frames,
            post_startup_unconfigured_frames,
            distinct_frame_digests.len(),
            visibly_rendered_frames,
            max_unique_colors,
            max_non_black_pixels,
            total_psg_samples,
            total_psg_active_samples,
        );
        if completed_frames != frame_limit
            || post_startup_unconfigured_frames != 0
            || mode4_frames + startup_unconfigured_frames != frame_limit
            || startup_unconfigured_frames > 1
        {
            return Err(format!(
                "acceptance failed: expected one startup frame at most and Mode 4 for every remaining frame (completed={completed_frames}, mode4={mode4_frames}, startup_unconfigured={startup_unconfigured_frames}, post_startup_unconfigured={post_startup_unconfigured_frames}, requested={frame_limit})"
            )
            .into());
        }
        let minimum_visible_frames = frame_limit.saturating_mul(3).div_ceil(4);
        if visibly_rendered_frames < minimum_visible_frames {
            return Err(format!(
                "acceptance failed: visible output was not sustained (visible_frames={visibly_rendered_frames}, required={minimum_visible_frames}, requested={frame_limit})"
            ).into());
        }
        if max_unique_colors < 2 || max_non_black_pixels < 512 {
            return Err(format!(
                "acceptance failed: insufficient rendered pixels/colors (colors={max_unique_colors}, non_black={max_non_black_pixels})"
            ).into());
        }
        if distinct_frame_digests.len() < 2 {
            return Err("acceptance failed: framebuffer did not change across the run".into());
        }
        if require_psg && total_psg_active_samples == 0 {
            return Err("acceptance failed: ROM required PSG activity but no active channel samples were captured".into());
        }
        println!(
            "ACCEPTANCE PASS rom={} frames={} distinct_frames={} colors={} non_black_pixels={} psg_active_channel_samples={}",
            rom_path,
            mode4_frames,
            distinct_frame_digests.len(),
            max_unique_colors,
            max_non_black_pixels,
            total_psg_active_samples,
        );
    }
    Ok(())
}

/// The inputs are host observations applied at software-frame boundaries.
/// Directional joypad input is not cycle-accurate; console Pause is a separate NMI.
fn scripted_input(frame: u64) -> SmsControllerInput {
    // Pulse each direction for one software frame after the title-start event.
    match frame {
        // Button 1 advances startup to the title screen; START is the separate console Pause/NMI input.
        90 | 180 => SmsControllerInput {
            player1_button_1: true,
            ..SmsControllerInput::default()
        },
        210 => SmsControllerInput {
            player1_right: true,
            ..SmsControllerInput::default()
        },
        240 => SmsControllerInput {
            player1_up: true,
            ..SmsControllerInput::default()
        },
        270 => SmsControllerInput {
            player1_left: true,
            ..SmsControllerInput::default()
        },
        300 => SmsControllerInput {
            player1_down: true,
            ..SmsControllerInput::default()
        },
        330 => SmsControllerInput {
            player1_right: true,
            ..SmsControllerInput::default()
        },
        _ => SmsControllerInput::default(),
    }
}

fn is_2048_sms_rom(path: &str) -> bool {
    std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("2048-sms-1.02.sms"))
}

fn scripted_console_pause(frame: u64) -> bool {
    frame == 180
}

fn input_label(input: SmsControllerInput) -> &'static str {
    if input.player1_right && !input.player1_button_1 {
        "right"
    } else if input.player1_up && !input.player1_button_1 {
        "up"
    } else if input.player1_left && !input.player1_button_2 {
        "left"
    } else if input.player1_down && !input.player1_button_2 {
        "down"
    } else if input.player1_button_1 && input.player1_right {
        "right+b1"
    } else if input.player1_button_1 && input.player1_up {
        "up+b1"
    } else if input.player1_button_2 && input.player1_left {
        "left+b2"
    } else if input.player1_button_2 && input.player1_down {
        "down+b2"
    } else if input.player1_button_1 {
        "b1"
    } else {
        "neutral"
    }
}

fn marker_color(frame: &sun_sms_runtime::SmsRuntimeFrame) -> &'static str {
    // Setup deliberately blanks the VDP; inspect the last completed visible line,
    // after the ROM has had time to publish its pass/failure marker.
    let Some(scanline) = frame.scanlines().last() else {
        return "OTHER";
    };
    let color = scanline.pixels[16];
    match (color.red, color.green, color.blue) {
        (0, 255, 0) => "GREEN",
        (255, 0, 0) => "RED",
        (0, 0, 255) => "BLUE",
        _ => "OTHER",
    }
}

fn psg_active_metrics(samples: &[SmsPsgCaptureSample]) -> (usize, u8) {
    let mut active_channel_samples = 0_usize;
    let mut logic_levels = 0_u8;
    for sample in samples {
        for (logic_level, attenuation) in sample
            .output
            .channel_logic_levels
            .iter()
            .zip(sample.output.attenuation.iter())
        {
            if *attenuation < 15 {
                active_channel_samples += 1;
                logic_levels |= if *logic_level { 0b10 } else { 0b01 };
            }
        }
    }
    (active_channel_samples, logic_levels)
}

fn frame_metrics(frame: &sun_sms_runtime::SmsRuntimeFrame) -> (u64, usize, usize) {
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    let mut colors = HashSet::new();
    let mut non_black_pixels = 0_usize;
    for scanline in frame.scanlines() {
        for color in &scanline.pixels {
            let rgb = [color.red, color.green, color.blue];
            colors.insert(rgb);
            non_black_pixels += usize::from(rgb != [0, 0, 0]);
            for component in rgb {
                digest ^= u64::from(component);
                digest = digest.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    (digest, colors.len(), non_black_pixels)
}

fn save_ppm(
    frame: &sun_sms_runtime::SmsRuntimeFrame,
    directory: &Path,
) -> std::io::Result<PathBuf> {
    let path = directory.join(format!("frame-{:04}.ppm", frame.frame_index()));
    let file = File::create(&path)?;
    let mut writer = BufWriter::new(file);
    writeln!(writer, "P6\n256 192\n255")?;
    for scanline in frame.scanlines() {
        for color in &scanline.pixels {
            writer.write_all(&[color.red, color.green, color.blue])?;
        }
    }
    writer.flush()?;
    Ok(path)
}

#[cfg(test)]
mod scripted_input_tests {
    use super::{SmsControllerInput, is_2048_sms_rom, scripted_console_pause, scripted_input};

    #[test]
    fn console_pause_is_limited_to_the_2048_homebrew_rom() {
        assert!(is_2048_sms_rom("2048-sms-1.02.sms"));
        assert!(is_2048_sms_rom("2048-SMS-1.02.SMS"));
        assert!(!is_2048_sms_rom("smsmemtest-v0.40.sms"));
    }

    #[test]
    fn console_pause_starts_after_title_and_directions_are_one_frame_pulses() {
        assert!(!scripted_console_pause(179));
        assert!(scripted_console_pause(180));
        assert!(!scripted_console_pause(181));
        assert!(scripted_input(90).player1_button_1);
        assert!(scripted_input(180).player1_button_1);
        assert!(scripted_input(210).player1_right);
        assert!(scripted_input(240).player1_up);
        assert!(scripted_input(270).player1_left);
        assert!(scripted_input(300).player1_down);
        assert!(scripted_input(330).player1_right);
        assert_eq!(scripted_input(331), SmsControllerInput::default());
    }
}
