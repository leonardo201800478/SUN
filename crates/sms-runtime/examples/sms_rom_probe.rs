//! Manual local probe for a user-supplied SMS ROM.
//!
//! This example is intentionally not an automated CI test. It never bundles
//! media: the ROM path is supplied at invocation time and read into process-owned
//! memory. The compatibility bypass and Sega Standard mapper are explicit
//! software-model choices, not claims about physical power-on behavior.
//!
//! Usage:
//!   cargo run --release -p sun-sms-runtime --example sms_rom_probe -- \
//!     /path/to/game.sms [frames] [optional-output-directory]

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
    SMS1_NTSC_JAPAN, SmsControllerInput, SmsPsgCaptureSample, SmsRuntime, SmsRuntimeBootMode,
    SmsRuntimeCompletedFrame, SmsRuntimeMedia,
};

const DEFAULT_FRAME_LIMIT: u64 = 360;
const CAPTURE_SCRATCH_SAMPLES: usize = 64;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let Some(rom_path) = args.next() else {
        return Err("usage: sms_rom_probe <ROM.sms> [frames] [optional-output-directory]".into());
    };
    let frame_limit = args
        .next()
        .map(|value| value.parse::<u64>())
        .transpose()?
        .unwrap_or(DEFAULT_FRAME_LIMIT);
    let output_dir = args.next().map(PathBuf::from);
    if args.next().is_some() {
        return Err("too many arguments".into());
    }
    if let Some(directory) = &output_dir {
        fs::create_dir_all(directory)?;
    }

    let media = SmsRuntimeMedia::read_file(&rom_path)?;
    println!(
        "MEDIA size_bytes={} sha256={} sha1={} header={:?}",
        media.size_bytes(),
        media.sha256_hex(),
        media.sha1_hex(),
        media.header()
    );
    println!(
        "BOOT profile={} mode=ExplicitCompatibilityFirmwareBypass mapper=SegaStandard banks=[0,1,2] raster=software-modeled-NTSC",
        SMS1_NTSC_JAPAN.id()
    );

    let mut runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
        media,
        SMS1_NTSC_JAPAN,
        0x4B45_4E53,
        SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
    )?;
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

    for request_index in 0..frame_limit {
        let input = scripted_input(request_index);
        runtime.set_controller_input(input);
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
                            "FRAME request={} produced={} kind=Mode4 digest_fnv1a64={digest:016x} colors={} non_black_pixels={} psg_samples={} pc={:04x}->{:04x} chronos_ticks={}->{} input={} image={}",
                            request_index,
                            completed_frames,
                            unique_colors,
                            non_black_pixels,
                            samples_written,
                            before.pc,
                            after.pc,
                            before.chronos_ticks,
                            after.chronos_ticks,
                            input_label(input),
                            saved_path
                                .as_deref()
                                .map_or_else(|| "-".to_owned(), |path| path.display().to_string()),
                        );
                    }
                    SmsRuntimeCompletedFrame::Unconfigured {
                        frame_index,
                        unconfigured_lines,
                        mode4_lines,
                        total_lines,
                    } => {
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
                            input_label(input),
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
                break;
            }
            Err(error) => {
                eprintln!(
                    "ERROR after requested_frame={} completed_frames={} before={:?} after={:?} error={error:?}",
                    request_index, completed_frames, before, after,
                );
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
    Ok(())
}

/// The inputs are host observations applied at software-frame boundaries. This
/// script exercises start/attack and directions; it is not cycle-accurate input.
fn scripted_input(frame: u64) -> SmsControllerInput {
    match frame {
        0..=59 => SmsControllerInput {
            player1_button_1: true,
            ..SmsControllerInput::default()
        },
        60..=119 => SmsControllerInput {
            player1_right: true,
            player1_button_1: true,
            ..SmsControllerInput::default()
        },
        120..=179 => SmsControllerInput {
            player1_up: true,
            player1_button_1: true,
            ..SmsControllerInput::default()
        },
        180..=239 => SmsControllerInput {
            player1_left: true,
            player1_button_2: true,
            ..SmsControllerInput::default()
        },
        240..=299 => SmsControllerInput {
            player1_down: true,
            player1_button_2: true,
            ..SmsControllerInput::default()
        },
        _ => SmsControllerInput::default(),
    }
}

fn input_label(input: SmsControllerInput) -> &'static str {
    if input.player1_button_1 && input.player1_right {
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
