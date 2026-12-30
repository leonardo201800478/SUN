use std::env;
use std::error::Error;
use std::time::Instant;
use sun_audio_policy::AudioProcessingMode;
use sun_sms_runtime::{
    ProfileMetric, ProfileMode, SMS1_NTSC_JAPAN, SmsRuntime, SmsRuntimeBootMode,
    SmsRuntimeCompletedFrame, SmsRuntimeMedia,
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let rom_path = &args[1];
    println!(
        "SIZES: Z80Action={} TStateGrant={} AdvancePlan={} ClockDomainSnapshot={} BusSample={} CommitReceipt={} TransactionDescriptor={} PendingBusTransaction={} BusTransactionSnapshot={} IoCommitAuth={} IoReadAuth={} IntAckAuth={} Z80BusAdapter={}",
        std::mem::size_of::<sun_z80_core::Z80Action>(),
        std::mem::size_of::<sun_z80_chronos_bridge::TStateGrant>(),
        std::mem::size_of::<sun_chronos_coordinator::AdvancePlan>(),
        std::mem::size_of::<sun_chronos_time::ClockDomainSnapshot>(),
        std::mem::size_of::<sun_bus_core::BusSample>(),
        std::mem::size_of::<sun_bus_core::CommitReceipt>(),
        std::mem::size_of::<sun_bus_core::TransactionDescriptor>(),
        std::mem::size_of::<sun_bus_core::PendingBusTransaction>(),
        std::mem::size_of::<sun_bus_core::BusTransactionSnapshot>(),
        std::mem::size_of::<sun_device_contracts::IoCommitAuthorization>(),
        std::mem::size_of::<sun_device_contracts::IoReadAuthorization>(),
        std::mem::size_of::<sun_device_contracts::InterruptAcknowledgeAuthorization>(),
        std::mem::size_of::<sun_z80_chronos_bridge::Z80ChronosBridge>(),
    );
    let frames: u64 = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(300);
    let profile_on = args.get(3).map(|s| s == "profile").unwrap_or(false);
    let audio_mode = if args.get(4).map(|s| s == "audio").unwrap_or(false) {
        AudioProcessingMode::Enabled
    } else {
        AudioProcessingMode::Disabled
    };

    let media = SmsRuntimeMedia::read_file(rom_path)?;
    let mut runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
        media,
        SMS1_NTSC_JAPAN,
        0x1234_5678,
        SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
    )?;
    if profile_on {
        runtime.set_profile_mode(ProfileMode::Deep);
    }

    let t0 = Instant::now();
    let mut mode4 = 0u64;
    let mut unconf = 0u64;
    let mut total_done = 0u64;
    let mut max_colors = 0usize;
    let mut err_msg = None;

    for i in 0..frames {
        match runtime.run_software_modeled_frame_with_audio_policy_and_software_wait(
            0,
            audio_mode,
        ) {
            Ok(sun_sms_runtime::SmsRuntimeSoftwareFramePolicyOutcome::FrameComplete { frame }) => {
                total_done += 1;
                match frame {
                    SmsRuntimeCompletedFrame::Mode4(f) => {
                        mode4 += 1;
                        if i % 60 == 0 {
                            let mut seen = std::collections::HashSet::new();
                            for l in f.scanlines() {
                                for p in &l.pixels {
                                    seen.insert((p.red, p.green, p.blue));
                                }
                            }
                            max_colors = max_colors.max(seen.len());
                        }
                    }
                    SmsRuntimeCompletedFrame::Unconfigured { .. } => {
                        unconf += 1;
                    }
                }
            }
            Ok(sun_sms_runtime::SmsRuntimeSoftwareFramePolicyOutcome::StoppedBeforeBoundary {
                boundary,
                frame_index,
                scanline_index,
                ..
            }) => {
                err_msg = Some(format!("STOP f={frame_index} l={scanline_index} {boundary:?}"));
                break;
            }
            Err(e) => {
                err_msg = Some(format!("ERR {e:?}"));
                break;
            }
        }
    }
    let elapsed = t0.elapsed();
    let fps = if elapsed.as_secs_f64() > 0.0 {
        total_done as f64 / elapsed.as_secs_f64()
    } else {
        0.0
    };
    let ms_per_frame = if total_done > 0 {
        elapsed.as_secs_f64() * 1000.0 / total_done as f64
    } else {
        0.0
    };
    println!(
        "ROM={} done={} mode4={} unconf={} max_colors={} elapsed_ms={:.1} ms_per_frame={:.3} fps={:.2} err={:?}",
        rom_path,
        total_done,
        mode4,
        unconf,
        max_colors,
        elapsed.as_secs_f64() * 1000.0,
        ms_per_frame,
        fps,
        err_msg
    );
    if profile_on {
        let snap = runtime.profile_snapshot();
        for metric in ProfileMetric::ALL {
            let m = snap.metric(metric);
            if m.samples > 0 {
                println!(
                    "  {:36} samples={:9} units={:9} total_ms={:8.3} per_frame_ms={:7.4} mean_ns={}",
                    metric.label(),
                    m.samples,
                    m.work_units,
                    m.total_ns as f64 / 1e6,
                    m.total_ns as f64 / 1e6 / total_done.max(1) as f64,
                    m.mean_ns().unwrap_or(0)
                );
            }
        }
        let c = runtime.machine_performance_counters();
        println!("  COUNTERS: {c:?}");
    }
    Ok(())
}
