//! Deterministic SMS V2 component and full-frame runtime-session benchmark.
//!
//! Every timing value in this executable is host wall-time. The integrated
//! workload uses the SMS1_NTSC_JAPAN software-compatibility profile, a ROM
//! generated at runtime, the full 262-line software raster, live Z80/CHRONOS
//! execution, VDP Mode 4, PSG capture and the desktop 32x64 FIR configuration.
//! These are software-compatibility inputs, not proof of physical silicon timing.
//! The benchmark sink is a deterministic no-op; WASAPI and WGPU availability are
//! reported separately and are never substituted for physical validation.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::convert::Infallible;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use sun_bus_core::WaitSource;
use sun_chronos_coordinator::{AdvanceConstraints, TemporalIdentity};
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
use sun_performance::{ProfileMetric, ProfileRecorder};
use sun_sms_audio_dsp::{PsgDigitalFrame, PsgPcmPipeline};
use sun_sms_audio_session::{
    PcmSink, PcmSinkStats, PcmSinkStatus, PcmWriteReport, SmsAudioSession,
    SmsAudioSessionConfig, SmsAudioSessionFrameOutcome,
};
use sun_sms_audio_host::{
    OutputConfig, PsgOutputTransfer, RationalRate, SmsAudioOutput, WasapiOutput,
};
use sun_sms_machine::{
    DeviceModelIdentity, SMS1_NTSC_JAPAN, SmsMachineContextAuthority, SmsVdpLineBoundary,
    SmsVdpRasterCursor, WaitSampleInput,
};
use sun_sms_memory::{MemoryControl, SYSTEM_RAM_BYTES};
use sun_sms_presenter::{
    SMS_FRAME_HEIGHT, SMS_FRAME_WIDTH, SmsWgpuPresenter, pack_sms_frame_rgba8_into,
};
use sun_sms_psg::{
    NoiseClockModel, NoiseDividerWritePolicy, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
    ToneCounterWritePolicy,
};
use sun_sms_runtime::{
    SMS1_NTSC_LINES_PER_FRAME, SMS1_NTSC_TICKS_PER_FRAME, SMS1_NTSC_TICKS_PER_LINE,
    SMS1_NTSC_TSTATES_PER_FRAME, SmsCartridgeMapping, SmsPsgCaptureSample, SmsRuntime,
    SmsRuntimeCompletedFrame, SmsRuntimeFrame, SmsRuntimeFrameAssembler,
    SmsRuntimeFrameStepOutcome, SmsRuntimeMedia, SmsRuntimeSessionConfig,
    SmsRuntimeSoftwareFrameCaptureOutcome,
};
use sun_sms_vdp::{
    CRAM_BYTES, DisplayHeight, REGISTER_COUNT, SmsVdpInitialState, SpriteLimitMode, VRAM_BYTES,
    VdpPartNumber, VdpRegion,
};
use sun_z80_core::{Z80Action, Z80ArchitecturalState, Z80Registers};

const WARMUP_RUNS: usize = 3;
const MEASURED_RUNS: usize = 101;
const CPU_TSTATES_PER_SAMPLE: u64 = 1_000;
const SYNTHETIC_TICKS_PER_SCANLINE: u128 = 4;
const ACTIVE_SCANLINES: u16 = 192;
const MAX_CAPTURE_SAMPLES: usize = 128;
const DSP_BUFFER_CAPACITY: usize = 128;
const SMS1_PSG_SOURCE_RATE_NUMERATOR: u64 = 3_579_545;
const SMS1_PSG_SOURCE_RATE_DENOMINATOR: u64 = 16;
const BENCHMARK_OUTPUT_RATE: u64 = 48_000;
const SMS1_FIR_TAPS: usize = 32;
const SMS1_FIR_PHASES: usize = 64;
const SMS1_CAPTURE_CAPACITY: usize = 1_024;
const SMS1_PCM_CAPACITY: usize = 4_096;
const FULL_FRAME_CAPTURE_CAPACITY: usize = 4_096;
const SMS1_MASTER_TICKS_PER_TSTATE: u128 = 3;
const VDP_HORIZONTAL_SCROLL: u8 = 7;
const VDP_LATCHED_VERTICAL_SCROLL: u8 = 5;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

thread_local! {
    static TRACK_MAIN_THREAD_ALLOCATIONS: Cell<bool> = const { Cell::new(false) };
}

static ALLOCATION_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);

struct MainThreadCountingAllocator;

#[global_allocator]
static GLOBAL_ALLOCATOR: MainThreadCountingAllocator = MainThreadCountingAllocator;

unsafe impl GlobalAlloc for MainThreadCountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            record_allocation(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            record_allocation(layout.size());
        }
        pointer
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() {
            record_allocation(new_size);
        }
        new_pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
    }
}

fn record_allocation(bytes: usize) {
    if TRACK_MAIN_THREAD_ALLOCATIONS
        .try_with(Cell::get)
        .unwrap_or(false)
    {
        ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOCATED_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
    }
}

#[derive(Default)]
struct StageStats {
    durations_ns: Vec<u64>,
    work_units: u64,
    allocation_count: u64,
    allocated_bytes: u64,
}

impl StageStats {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            durations_ns: Vec::with_capacity(capacity),
            work_units: 0,
            allocation_count: 0,
            allocated_bytes: 0,
        }
    }
}

fn measure_stage<R>(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    metric: ProfileMetric,
    operation: impl FnOnce() -> R,
) -> R {
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    TRACK_MAIN_THREAD_ALLOCATIONS.with(|enabled| enabled.set(true));
    let started = Instant::now();
    let result = operation();
    let elapsed_ns = started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
    TRACK_MAIN_THREAD_ALLOCATIONS.with(|enabled| enabled.set(false));

    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    let allocated_bytes = ALLOCATED_BYTES.load(Ordering::Relaxed);
    profiler.record_ns(metric, elapsed_ns);

    let stage = &mut stages[metric as usize];
    stage.durations_ns.push(elapsed_ns);
    stage.allocation_count += allocations;
    stage.allocated_bytes += allocated_bytes;
    result
}

fn main() -> Result<(), Box<dyn Error>> {
    let commit = std::env::var("SUN_BENCH_COMMIT").unwrap_or_else(|_| "local-unpinned".into());
    let rustc_version = std::env::var("RUSTC_VERSION").unwrap_or_else(|_| "not-recorded".into());
    let mut profiler = ProfileRecorder::new(true);
    let mut stages: [StageStats; ProfileMetric::COUNT] =
        std::array::from_fn(|_| StageStats::with_capacity(MEASURED_RUNS));

    run_machine_total_benchmark(&mut profiler, &mut stages)?;
    let (captured_digital_block, psg_capture_summary) =
        run_psg_capture_benchmark(&mut profiler, &mut stages)?;
    let audio_dsp_summary =
        run_audio_dsp_benchmark(&mut profiler, &mut stages, &captured_digital_block)?;

    let (first_vdp_frame, vdp_frame_digest) = run_vdp_frame_benchmark(&mut profiler, &mut stages)?;
    let presenter_pack_digest =
        run_presenter_pack_benchmark(&mut profiler, &mut stages, &first_vdp_frame)?;

    let presenter_summary =
        run_presenter_upload_benchmark(&mut profiler, &mut stages, &first_vdp_frame)?;
    let audio_host_summary = run_audio_host_pipeline_benchmark(&mut profiler, &mut stages)?;

    let integrated_summary = run_integrated_benchmark(
        &mut profiler,
        &mut stages,
        psg_capture_summary.frame_digest,
        psg_capture_summary.samples_per_frame,
        audio_dsp_summary.pcm_frames_per_frame,
    )?;

    let csv = build_report(
        &commit,
        &rustc_version,
        &profiler,
        &mut stages,
        &psg_capture_summary,
        &audio_dsp_summary,
        vdp_frame_digest,
        presenter_pack_digest,
        &presenter_summary,
        &audio_host_summary,
        &integrated_summary,
    );

    let run_id = std::env::var("SUN_BENCH_RUN_ID").unwrap_or_else(|_| "local".into());
    if run_id.is_empty()
        || !run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err("SUN_BENCH_RUN_ID must contain only ASCII letters, digits, '-' or '_'".into());
    }
    fs::create_dir_all("target")?;
    let output_path = format!("target/sms-runtime-benchmark-{run_id}.csv");
    fs::write(&output_path, &csv)?;
    println!("Benchmark report: {output_path}");
    print!("{csv}");
    Ok(())
}

fn build_runtime() -> Result<SmsRuntime, Box<dyn Error>> {
    let mut authority = SmsMachineContextAuthority::new(7)?;
    let machine_context = authority.next_context(
        ProfileIdentity::new("sun-sms-runtime-bench-profile", 1, 1)
            .ok_or_else(|| std::io::Error::other("invalid benchmark profile identity"))?,
        DeviceModelIdentity::new("sun-sms-runtime-bench-model", 1, 1)?,
        DeviceIdentity::new("sun-sms-runtime-bench-device", DeviceRevision::Exact(1))
            .ok_or_else(|| std::io::Error::other("invalid benchmark device identity"))?,
    )?;
    let raster_identity = raster_identity();
    let raster_cursor = SmsVdpRasterCursor::new(
        raster_identity,
        VdpRegion::Ntsc,
        DisplayHeight::Lines192,
        0,
        0,
    )?;
    let config = SmsRuntimeSessionConfig {
        machine_context,
        clock_domain: ClockDomain::new(ClockRatio::new(1, 1)?, MachineTime::ZERO),
        z80_registers: Z80Registers::default(),
        z80_architectural_state: Z80ArchitecturalState::synthetic_zeroed(),
        cartridge_mapping: SmsCartridgeMapping::Linear,
        memory_control: MemoryControl::from_port_value(0xAB),
        initial_system_ram: [0; SYSTEM_RAM_BYTES],
        vdp_initial_state: vdp_initial_state(),
        psg_initial_state: psg_initial_state(),
        raster_cursor,
        sprite_limit_mode: SpriteLimitMode::HardwareLimit,
    };
    let media = SmsRuntimeMedia::from_bytes("sun-sms-runtime-benchmark.sms", vec![0x00; 0xC000])?;
    Ok(SmsRuntime::from_media_with_explicit_state(media, config)?)
}

const fn build_sms1_runtime() -> Result<SmsRuntime, Box<dyn Error>> {
    let media = SmsRuntimeMedia::from_bytes(
        "sun-sms1-ntsc-full-frame-benchmark.sms",
        synthetic_sms1_workload_rom(),
    )?;
    Ok(SmsRuntime::from_media_for_profile(
        media,
        SMS1_NTSC_JAPAN,
        7,
    )?)
}

fn synthetic_sms1_workload_rom() -> Vec<u8> {
    const PSG_INITIALIZATION: [u8; 12] = [
        0x3E, 0x8A, 0xD3, 0x7F, // Tone 0 period low nibble = 10.
        0x3E, 0x00, 0xD3, 0x7F, // Tone 0 period high bits = 0.
        0x3E, 0x90, 0xD3, 0x7F, // Tone 0 attenuation = 0 (active output).
    ];
    const VDP_BOOT_PROGRAM: [u8; 0x4D] = [
        0x06, 0x30, 0x00, 0x10, 0xFD, 0x3E, 0x04, 0xD3, 0xBF, 0x3E, 0x80, 0xD3, 0xBF, 0x3E,
        0x40, 0xD3, 0xBF, 0x3E, 0x00, 0xD3, 0xBF, 0x3E, 0x06, 0xD3, 0xBF, 0x3E, 0x80, 0xD3,
        0xBF, 0x3E, 0x00, 0xD3, 0xBF, 0x3E, 0x40, 0xD3, 0xBF, 0x3E, 0x00, 0xD3, 0xBE, 0x3E,
        0x3F, 0xD3, 0xBE, 0x3E, 0x00, 0xD3, 0xBF, 0x3E, 0x40, 0xD3, 0xBF, 0x3E, 0x00, 0xD3,
        0xBE, 0x3E, 0xA5, 0xD3, 0xBE, 0x3E, 0x00, 0xD3, 0xBF, 0x3E, 0x00, 0xD3, 0xBF, 0xDB,
        0xBE, 0x18, 0xFE,
    ];

    let mut rom = vec![0x00; 0x8000];
    rom[..PSG_INITIALIZATION.len()].copy_from_slice(&PSG_INITIALIZATION);
    let boot_start = PSG_INITIALIZATION.len();
    let boot_end = boot_start + VDP_BOOT_PROGRAM.len();
    rom[boot_start..boot_end].copy_from_slice(&VDP_BOOT_PROGRAM);

    // After configuring Mode 4, read the mapped ROM window and VDP data port
    // continuously. The PSG tone configured above remains active and clocked.
    let loop_start = boot_start + 0x49;
    let loop_body = loop_start + 3;
    let loop_program = [
        0x21,
        0x00,
        0x40, // LD HL,$4000: mapped cartridge ROM window.
        0x7E, // loop: LD A,(HL)
        0xEE,
        0x5A, // XOR $5A
        0x23, // INC HL
        0xDB,
        0xBE, // IN A,($BE): VDP data read.
        0xC3,
        loop_body as u8,
        (loop_body >> 8) as u8, // JP loop
    ];
    rom[loop_start..loop_start + loop_program.len()].copy_from_slice(&loop_program);
    rom
}

fn raster_identity() -> TemporalIdentity {
    TemporalIdentity {
        owner: 42,
        id: 3,
        generation: 9,
    }
}

fn psg_initial_state() -> SmsPsgSnapshotV1 {
    SmsPsgSnapshotV1 {
        tone_periods: [1; 3],
        attenuation: [0, 4, 8, 12],
        noise_control: 0,
        latched_register: 0,
        input_divider_phase: 0,
        tone_counters: [1; 3],
        tone_outputs: [true, false, true],
        noise_counter: 1,
        noise_counter_output: true,
        lfsr: 0x8000,
        noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
        tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
        noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
        tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
    }
}

fn synthetic_wait_sample(action: Z80Action) -> Option<WaitSampleInput> {
    match action {
        Z80Action::M1(pins) if pins.wait_sample => Some(WaitSampleInput {
            source: WaitSource::Fixture,
            asserted: false,
        }),
        _ => None,
    }
}

fn vdp_initial_state() -> SmsVdpInitialState {
    let mut registers = [0; REGISTER_COUNT];
    registers[0] = 0x06;
    registers[1] = 0x00; // R1 D6 clear: display unblanked.
    registers[2] = 0xFF;
    registers[3] = 0xFF;
    registers[4] = 0x07;
    registers[5] = 0xFF;
    registers[6] = 0x04;
    registers[7] = 0x03;
    registers[8] = VDP_HORIZONTAL_SCROLL;
    registers[9] = VDP_LATCHED_VERTICAL_SCROLL;

    let mut vram = Box::new([0; VRAM_BYTES]);
    for tile_index in 0..256_usize {
        for row in 0..8_usize {
            let pattern: u8 = match (tile_index + row) % 4 {
                0 => 0xAA,
                1 => 0xCC,
                2 => 0xF0,
                _ => 0x99,
            };
            for plane in 0..4_usize {
                let value = if pattern & (1 << plane) != 0 {
                    pattern.rotate_left(plane as u32)
                } else {
                    0
                };
                vram[tile_index * 32 + row * 4 + plane] = value;
            }
        }
    }

    for row in 0..24_usize {
        for column in 0..32_usize {
            let tile_index = ((row * 32 + column) & 0xFF) as u16;
            let palette = ((row / 6) & 1) as u16;
            let priority = u16::from(row % 7 == 0);
            let flip_x = u16::from(column % 5 == 0);
            let flip_y = u16::from(row % 5 == 0);
            let name =
                tile_index | (palette << 11) | (priority << 12) | (flip_x << 9) | (flip_y << 10);
            let base = 0x3800 + (row * 32 + column) * 2;
            vram[base] = name as u8;
            vram[base + 1] = (name >> 8) as u8;
        }
    }

    for sprite_index in 0..64_usize {
        let base = 0x3F00 + sprite_index * 4;
        let sprite = sprite_index as u8;
        vram[base] = 0xD0 | (sprite & 0x0F);
        vram[base + 1] = 8 + (sprite % 8) * 30;
        vram[base + 2] = 0x40 + sprite;
        vram[base + 3] = ((sprite & 0x01) << 1) | ((sprite & 0x02) << 2);
    }

    let mut cram = [0; CRAM_BYTES];
    for (index, value) in cram.iter_mut().enumerate() {
        *value = (index as u8).wrapping_mul(3) & 0x3F;
    }

    SmsVdpInitialState {
        part_number: VdpPartNumber::Sms3155124,
        registers,
        vram,
        cram,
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
    }
}

fn empty_capture_sample() -> SmsPsgCaptureSample {
    SmsPsgCaptureSample {
        at: MachineTime::ZERO,
        output: PsgDigitalFrame {
            channel_logic_levels: [false; 4],
            attenuation: [15; 4],
        },
    }
}

fn run_machine_batch(runtime: &mut SmsRuntime, tstates: u64) -> u64 {
    let target = MachineTime::from_ticks(runtime.current_time().ticks() + u128::from(tstates));
    let report = runtime
        .run_sms_until(
            AdvanceConstraints::new(target),
            tstates,
            synthetic_wait_sample,
        )
        .expect("serial SMS machine advance must complete");
    assert_eq!(report.tstates_completed, tstates);
    report.tstates_completed
}

fn run_machine_total_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
) -> Result<(), Box<dyn Error>> {
    let mut runtime = build_runtime()?;
    for _ in 0..WARMUP_RUNS {
        run_machine_batch(&mut runtime, CPU_TSTATES_PER_SAMPLE);
    }
    for _ in 0..MEASURED_RUNS {
        let tstates = measure_stage(profiler, stages, ProfileMetric::MachineTotal, || {
            run_machine_batch(&mut runtime, CPU_TSTATES_PER_SAMPLE)
        });
        stages[ProfileMetric::MachineTotal as usize].work_units += tstates;
    }
    Ok(())
}

fn run_capture_batch(
    runtime: &mut SmsRuntime,
    tstates: u64,
    capture: &mut [SmsPsgCaptureSample],
) -> (u64, usize) {
    let target = MachineTime::from_ticks(runtime.current_time().ticks() + u128::from(tstates));
    let report = runtime
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(target),
            tstates,
            capture,
            synthetic_wait_sample,
        )
        .expect("PSG capture must complete without backpressure");
    assert_eq!(report.run.tstates_completed, tstates);
    (report.run.tstates_completed, report.samples_written)
}

#[derive(Default)]
struct PsgCaptureSummary {
    frame_digest: u64,
    frames: u64,
    master_ticks_per_frame: u128,
    cpu_tstates_per_frame: u64,
    samples_per_frame: u64,
    total_samples: u64,
}

#[derive(Default)]
struct AudioDspSummary {
    pcm_digest: u64,
    input_samples_per_frame: u64,
    pcm_frames_per_frame: u64,
}

fn run_sms1_runtime_frame_capture(
    runtime: &mut SmsRuntime,
    capture: &mut [SmsPsgCaptureSample],
    collected_samples: &mut Vec<SmsPsgCaptureSample>,
) -> Result<(SmsRuntimeCompletedFrame, usize, u128), Box<dyn Error>> {
    collected_samples.clear();
    let start_ticks = runtime.current_time().ticks();
    let outcome = runtime.run_software_modeled_frame_with_psg_capture_and_software_wait(
        0,
        capture,
        collected_samples,
    )?;
    let end_ticks = runtime.current_time().ticks();
    let elapsed_ticks = end_ticks
        .checked_sub(start_ticks)
        .ok_or("SMS1 runtime time regressed during full-frame capture")?;
    match outcome {
        SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete {
            frame,
            samples_written,
        } => {
            if samples_written != collected_samples.len() {
                return Err("PSG capture report differs from collected full-frame samples".into());
            }
            Ok((frame, samples_written, elapsed_ticks))
        }
        SmsRuntimeSoftwareFrameCaptureOutcome::StoppedBeforeBoundary { .. } => {
            Err("SMS1 runtime stopped before completing a full frame".into())
        }
    }
}

fn run_psg_capture_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
) -> Result<(Vec<PsgDigitalFrame>, PsgCaptureSummary), Box<dyn Error>> {
    let mut runtime = build_sms1_runtime()?;
    let mut capture = vec![empty_capture_sample(); SMS1_CAPTURE_CAPACITY];
    let mut collected_samples = Vec::with_capacity(FULL_FRAME_CAPTURE_CAPACITY);
    let mut expected_frame_digest = None;

    for _ in 0..WARMUP_RUNS {
        let (frame, _, _) =
            run_sms1_runtime_frame_capture(&mut runtime, &mut capture, &mut collected_samples)?;
        if let SmsRuntimeCompletedFrame::Mode4(frame) = frame {
            expected_frame_digest = Some(frame_digest(&frame));
        }
    }
    let expected_frame_digest =
        expected_frame_digest.ok_or("SMS1 workload did not publish a Mode 4 frame in warmup")?;

    let mut digital_input = Vec::with_capacity(FULL_FRAME_CAPTURE_CAPACITY);
    let mut summary = PsgCaptureSummary {
        frame_digest: expected_frame_digest,
        master_ticks_per_frame: SMS1_NTSC_TICKS_PER_FRAME,
        cpu_tstates_per_frame: SMS1_NTSC_TSTATES_PER_FRAME,
        ..PsgCaptureSummary::default()
    };

    for sample in 0..MEASURED_RUNS {
        let (frame, samples_written, elapsed_ticks) = measure_stage(
            profiler,
            stages,
            ProfileMetric::PsgCaptureRun,
            || {
                run_sms1_runtime_frame_capture(
                    &mut runtime,
                    &mut capture,
                    &mut collected_samples,
                )
            },
        )?;
        if elapsed_ticks != SMS1_NTSC_TICKS_PER_FRAME {
            return Err(format!(
                "full-frame master-tick delta {elapsed_ticks} differs from SMS1 NTSC profile {}",
                SMS1_NTSC_TICKS_PER_FRAME
            )
            .into());
        }
        let cpu_tstates = elapsed_ticks / SMS1_MASTER_TICKS_PER_TSTATE;
        if cpu_tstates != u128::from(SMS1_NTSC_TSTATES_PER_FRAME) {
            return Err("full-frame Z80 T-state count differs from SMS1 NTSC profile".into());
        }
        let current_digest = match frame {
            SmsRuntimeCompletedFrame::Mode4(frame) => frame_digest(&frame),
            SmsRuntimeCompletedFrame::Unconfigured { .. } => {
                return Err("measured SMS1 frame was not configured for Mode 4".into());
            }
        };
        if current_digest != expected_frame_digest {
            return Err("SMS1 full-frame digest changed during the stable workload".into());
        }
        if sample == 0 {
            digital_input.extend(collected_samples.iter().map(|sample| sample.output));
            summary.samples_per_frame = samples_written as u64;
        }
        summary.frames += 1;
        summary.total_samples += samples_written as u64;
        stages[ProfileMetric::PsgCaptureRun as usize].work_units += cpu_tstates as u64;
    }

    if digital_input.is_empty() {
        return Err("SMS1 full-frame PSG capture produced no digital samples".into());
    }
    Ok((digital_input, summary))
}

fn sms1_source_rate() -> Result<RationalRate, Box<dyn Error>> {
    Ok(RationalRate::new(
        SMS1_PSG_SOURCE_RATE_NUMERATOR,
        SMS1_PSG_SOURCE_RATE_DENOMINATOR,
    )?)
}

fn sms1_fir_coefficients(
    source_rate: RationalRate,
    output_rate: RationalRate,
) -> [[f32; SMS1_FIR_TAPS]; SMS1_FIR_PHASES] {
    let source_hz = source_rate.numerator() as f64 / source_rate.denominator() as f64;
    let output_hz = output_rate.numerator() as f64 / output_rate.denominator() as f64;
    let ratio = (output_hz / source_hz).min(1.0);
    let cutoff = 0.5 * ratio * 0.90;
    let center = (SMS1_FIR_TAPS as f64 - 1.0) * 0.5;

    std::array::from_fn(|phase| {
        let fractional_delay = phase as f64 / SMS1_FIR_PHASES as f64;
        let mut coefficients = [0.0_f32; SMS1_FIR_TAPS];
        let mut sum = 0.0_f64;
        for (tap, coefficient) in coefficients.iter_mut().enumerate() {
            let x = tap as f64 - center + fractional_delay;
            let sinc = if x.abs() < f64::EPSILON {
                2.0 * cutoff
            } else {
                (2.0 * std::f64::consts::PI * cutoff * x).sin()
                    / (std::f64::consts::PI * x)
            };
            let position = tap as f64 / (SMS1_FIR_TAPS as f64 - 1.0);
            let window = 0.42 - 0.5 * (2.0 * std::f64::consts::PI * position).cos()
                + 0.08 * (4.0 * std::f64::consts::PI * position).cos();
            let value = sinc * window;
            *coefficient = value as f32;
            sum += value;
        }
        if sum != 0.0 {
            for coefficient in &mut coefficients {
                *coefficient = (*coefficient as f64 / sum) as f32;
            }
        }
        coefficients
    })
}

fn make_sms1_dsp_pipeline(
    output_rate: RationalRate,
) -> Result<PsgPcmPipeline<SMS1_FIR_TAPS, SMS1_FIR_PHASES>, Box<dyn Error>> {
    let source_rate = sms1_source_rate()?;
    Ok(PsgPcmPipeline::new(
        source_rate,
        output_rate,
        sms1_fir_coefficients(source_rate, output_rate),
        PsgOutputTransfer::ares_v148_master_system(),
        None,
        SMS1_CAPTURE_CAPACITY,
        SMS1_PCM_CAPACITY,
    )?)
}

fn run_audio_dsp_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    digital_input: &[PsgDigitalFrame],
) -> Result<AudioDspSummary, Box<dyn Error>> {
    let output_rate = RationalRate::new(BENCHMARK_OUTPUT_RATE, 1)?;
    let mut pipeline = make_sms1_dsp_pipeline(output_rate)?;
    let mut pcm_output = vec![0.0_f32; SMS1_PCM_CAPACITY];

    let mut process_frame = || -> Result<u64, Box<dyn Error>> {
        let mut output_frames = 0_u64;
        for block in digital_input.chunks(SMS1_CAPTURE_CAPACITY) {
            let report = pipeline.process_into(block, &mut pcm_output)?;
            if report.output_frames == 0 {
                return Err("SMS1 FIR pipeline produced an empty PCM block".into());
            }
            output_frames += report.output_frames as u64;
        }
        Ok(output_frames)
    };

    for _ in 0..WARMUP_RUNS {
        process_frame()?;
    }

    let mut summary = AudioDspSummary {
        input_samples_per_frame: digital_input.len() as u64,
        ..AudioDspSummary::default()
    };
    for sample in 0..MEASURED_RUNS {
        let output_frames = measure_stage(
            profiler,
            stages,
            ProfileMetric::AudioDsp,
            &mut process_frame,
        )?;
        if sample == 0 {
            summary.pcm_frames_per_frame = output_frames;
        } else if output_frames != summary.pcm_frames_per_frame {
            return Err("SMS1 FIR output frame count changed between identical input blocks".into());
        }
        stages[ProfileMetric::AudioDsp as usize].work_units += output_frames;
    }

    let mut digest_pipeline = make_sms1_dsp_pipeline(output_rate)?;
    let mut digest_output = vec![0.0_f32; SMS1_PCM_CAPACITY];
    let mut digest = FNV_OFFSET;
    for block in digital_input.chunks(SMS1_CAPTURE_CAPACITY) {
        let report = digest_pipeline.process_into(block, &mut digest_output)?;
        digest = mix_digest(digest, hash_f32(&digest_output[..report.output_frames]));
    }
    summary.pcm_digest = digest;
    Ok(summary)
}

fn synthetic_frame_ticks() -> u128 {
    u128::from(VdpRegion::Ntsc.frame_lines()) * SYNTHETIC_TICKS_PER_SCANLINE
}

fn first_boundary() -> Result<SmsVdpLineBoundary, Box<dyn Error>> {
    Ok(SmsVdpLineBoundary::new(
        raster_identity(),
        MachineTime::from_ticks(SYNTHETIC_TICKS_PER_SCANLINE),
        0,
        0,
    )?)
}

fn run_vdp_frame(
    runtime: &mut SmsRuntime,
    assembler: &mut SmsRuntimeFrameAssembler,
    frame_index: u64,
) -> Result<SmsRuntimeFrame, Box<dyn Error>> {
    let frame_start = u128::from(frame_index) * synthetic_frame_ticks();
    let frame_lines = VdpRegion::Ntsc.frame_lines();
    let mut completed_frame = None;

    for scanline in 0..ACTIVE_SCANLINES {
        let scanline_index = scanline;
        let at = MachineTime::from_ticks(
            frame_start + (u128::from(scanline_index) + 1) * SYNTHETIC_TICKS_PER_SCANLINE,
        );
        let run = runtime.run_sms_until(
            AdvanceConstraints::new(at),
            SYNTHETIC_TICKS_PER_SCANLINE as u64,
            synthetic_wait_sample,
        )?;
        if run.tstates_completed != SYNTHETIC_TICKS_PER_SCANLINE as u64 {
            return Err("VDP runtime stopped before the active line horizon".into());
        }
        let boundary = SmsVdpLineBoundary::new(raster_identity(), at, frame_index, scanline_index)?;
        match runtime.run_to_line_boundary_render_and_assemble(
            assembler,
            boundary,
            at,
            SYNTHETIC_TICKS_PER_SCANLINE as u64,
            VDP_LATCHED_VERTICAL_SCROLL,
            synthetic_wait_sample,
        )? {
            SmsRuntimeFrameStepOutcome::StoppedBeforeBoundary { .. } => {
                return Err("VDP stopped before an active line boundary".into());
            }
            SmsRuntimeFrameStepOutcome::FrameIncomplete { .. } => {}
            SmsRuntimeFrameStepOutcome::FrameComplete { frame, .. } => {
                if completed_frame.is_some() {
                    return Err("frame assembler completed more than once per frame".into());
                }
                completed_frame = Some(frame);
            }
        }
    }

    let frame = completed_frame.ok_or("VDP frame assembler did not complete 192 active lines")?;

    // Dispatch all caller-supplied VBlank line boundaries without rendering.
    // The interval is synthetic benchmark scheduling only, not a hardware line period.
    for scanline in ACTIVE_SCANLINES..frame_lines {
        let at = MachineTime::from_ticks(
            frame_start + (u128::from(scanline) + 1) * SYNTHETIC_TICKS_PER_SCANLINE,
        );
        let run = runtime.run_sms_until(
            AdvanceConstraints::new(at),
            SYNTHETIC_TICKS_PER_SCANLINE as u64,
            synthetic_wait_sample,
        )?;
        if run.tstates_completed != SYNTHETIC_TICKS_PER_SCANLINE as u64 {
            return Err("VDP runtime stopped before the VBlank line horizon".into());
        }
        let boundary = SmsVdpLineBoundary::new(raster_identity(), at, frame_index, scanline)?;
        match runtime.run_to_line_boundary(
            boundary,
            at,
            SYNTHETIC_TICKS_PER_SCANLINE as u64,
            synthetic_wait_sample,
        )? {
            sun_sms_machine::SmsVdpBoundaryRunOutcome::Dispatched { .. } => {}
            sun_sms_machine::SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { .. } => {
                return Err("VDP stopped before a VBlank boundary".into());
            }
        }
    }
    Ok(frame)
}

fn new_frame_assembler() -> Result<SmsRuntimeFrameAssembler, Box<dyn Error>> {
    Ok(SmsRuntimeFrameAssembler::new(first_boundary()?)?)
}

fn run_vdp_frame_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
) -> Result<(SmsRuntimeFrame, u64), Box<dyn Error>> {
    let mut runtime = build_runtime()?;
    let mut assembler = new_frame_assembler()?;
    for frame_index in 0..WARMUP_RUNS as u64 {
        let frame = run_vdp_frame(&mut runtime, &mut assembler, frame_index)?;
        assembler
            .recycle_frame(frame)
            .map_err(|_| "VDP warmup frame buffer could not be recycled")?;
    }

    let mut first_frame = None;
    let mut first_digest = 0;
    for sample in 0..MEASURED_RUNS {
        let frame_index = (WARMUP_RUNS + sample) as u64;
        let frame = measure_stage(profiler, stages, ProfileMetric::VdpFrame, || {
            run_vdp_frame(&mut runtime, &mut assembler, frame_index)
                .expect("VDP frame must complete")
        });
        stages[ProfileMetric::VdpFrame as usize].work_units += 1;
        let digest = frame_digest(&frame);
        if sample == 0 {
            first_digest = digest;
            first_frame = Some(frame.clone());
        }
        assembler
            .recycle_frame(frame)
            .map_err(|_| "VDP measured frame buffer could not be recycled")?;
    }
    Ok((
        first_frame.ok_or("VDP benchmark produced no frame")?,
        first_digest,
    ))
}

fn run_presenter_pack_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    frame: &SmsRuntimeFrame,
) -> Result<u64, Box<dyn Error>> {
    let mut scratch = Vec::with_capacity(SMS_FRAME_WIDTH * SMS_FRAME_HEIGHT * 4);
    for _ in 0..WARMUP_RUNS {
        pack_sms_frame_rgba8_into(frame, false, &mut scratch)?;
    }

    let mut digest = 0;
    for sample in 0..MEASURED_RUNS {
        let byte_len = measure_stage(profiler, stages, ProfileMetric::PresenterPack, || {
            pack_sms_frame_rgba8_into(frame, false, &mut scratch)
                .expect("valid SMS runtime frame must pack")
                .byte_len()
        });
        stages[ProfileMetric::PresenterPack as usize].work_units += 1;
        let block_digest = hash_bytes(&scratch[..byte_len]);
        if sample == 0 {
            digest = block_digest;
        } else if block_digest != digest {
            return Err("RGB8-to-RGBA8 presenter packing is not deterministic".into());
        }
    }
    Ok(digest)
}

#[derive(Default)]
struct PresenterSummary {
    available: bool,
    error: Option<String>,
    adapter_info: Option<String>,
    readback_status: Option<String>,
}

fn run_presenter_upload_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    frame: &SmsRuntimeFrame,
) -> Result<PresenterSummary, Box<dyn Error>> {
    let mut presenter = match SmsWgpuPresenter::new_headless(false) {
        Ok(presenter) => presenter,
        Err(error) => {
            return Ok(PresenterSummary {
                available: false,
                error: Some(error.to_string()),
                ..PresenterSummary::default()
            });
        }
    };

    let mut scratch = Vec::with_capacity(SMS_FRAME_WIDTH * SMS_FRAME_HEIGHT * 4);
    let packed = pack_sms_frame_rgba8_into(frame, false, &mut scratch)?;
    for _ in 0..WARMUP_RUNS {
        presenter.upload_packed_frame(packed)?;
    }

    let expected = packed.pixels().to_vec();
    let readback_status = match presenter.readback_rgba8() {
        Ok(actual) if actual == expected => "match".to_owned(),
        Ok(_) => return Err("WGPU texture readback differs from packed RGBA8 input".into()),
        Err(error) => format!("unavailable: {error}"),
    };
    let adapter_info = presenter.adapter_info().map(|info| format!("{info:?}"));

    for _ in 0..MEASURED_RUNS {
        let report = measure_stage(profiler, stages, ProfileMetric::PresenterUpload, || {
            presenter
                .upload_packed_frame(packed)
                .expect("WGPU upload must succeed when adapter is available")
        });
        assert_eq!(report.width as usize, SMS_FRAME_WIDTH);
        assert_eq!(report.height as usize, SMS_FRAME_HEIGHT);
        stages[ProfileMetric::PresenterUpload as usize].work_units += 1;
    }

    Ok(PresenterSummary {
        available: true,
        error: None,
        adapter_info,
        readback_status: Some(readback_status),
    })
}

#[derive(Default)]
struct AudioHostSummary {
    available: bool,
    error: Option<String>,
    info: Option<String>,
    status: Option<String>,
    stats: Option<String>,
    accepted_frames: u64,
    dropped_frames: u64,
}

fn open_audio_output() -> Result<SmsAudioOutput<1, 1>, String> {
    let sink = WasapiOutput::new(OutputConfig {
        ring_capacity_frames: 1024,
        event_timeout_ms: 10,
    })
    .map_err(|error| error.to_string())?;
    let info = sink
        .info()
        .ok_or_else(|| "WASAPI worker did not publish endpoint information".to_owned())?;
    // Synthetic benchmark source rate: explicitly match the negotiated host
    // rate for a 1:1 workload. This is not an SMS PSG clock/sample-rate claim.
    let source_rate =
        RationalRate::new(u64::from(info.sample_rate), 1).map_err(|error| error.to_string())?;
    SmsAudioOutput::from_sink(
        sink,
        source_rate,
        [[1.0]],
        PsgOutputTransfer::ares_v148_master_system(),
        None,
        MAX_CAPTURE_SAMPLES,
        DSP_BUFFER_CAPACITY,
    )
    .map_err(|error| error.to_string())
}

fn capture_one_synthetic_frame(
    runtime: &mut SmsRuntime,
    capture: &mut [SmsPsgCaptureSample],
) -> usize {
    let frame_ticks = synthetic_frame_ticks();
    let target = MachineTime::from_ticks(runtime.current_time().ticks() + frame_ticks);
    let report = runtime
        .run_sms_until_with_psg_capture(
            AdvanceConstraints::new(target),
            frame_ticks as u64,
            capture,
            synthetic_wait_sample,
        )
        .expect("full synthetic PSG capture block must fit caller buffer");
    assert_eq!(report.run.tstates_completed, frame_ticks as u64);
    assert!(report.samples_written > 0);
    report.samples_written
}

fn run_audio_host_pipeline_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
) -> Result<AudioHostSummary, Box<dyn Error>> {
    let mut audio = match open_audio_output() {
        Ok(audio) => audio,
        Err(error) => {
            return Ok(AudioHostSummary {
                available: false,
                error: Some(error),
                ..AudioHostSummary::default()
            });
        }
    };
    let info = audio.info().map(|info| format!("{info:?}"));
    let mut runtime = build_runtime()?;
    let mut capture = vec![empty_capture_sample(); MAX_CAPTURE_SAMPLES];

    for _ in 0..WARMUP_RUNS {
        let count = capture_one_synthetic_frame(&mut runtime, &mut capture);
        audio.submit_capture(&capture[..count])?;
    }

    let mut accepted_frames = 0_u64;
    let mut dropped_frames = 0_u64;
    for _ in 0..MEASURED_RUNS {
        let count = capture_one_synthetic_frame(&mut runtime, &mut capture);
        let report = measure_stage(profiler, stages, ProfileMetric::AudioHostPipeline, || {
            audio
                .submit_capture(&capture[..count])
                .expect("WASAPI adapter must submit bounded PCM block")
        });
        stages[ProfileMetric::AudioHostPipeline as usize].work_units +=
            report.pcm_report.output_frames as u64;
        accepted_frames += report.write_report.accepted_frames as u64;
        dropped_frames += report.write_report.dropped_frames as u64;
    }

    let status = Some(format!("{:?}", audio.status()));
    let stats = Some(format!("{:?}", audio.stats()));
    audio.stop()?;
    Ok(AudioHostSummary {
        available: true,
        error: None,
        info,
        status,
        stats,
        accepted_frames,
        dropped_frames,
    })
}

#[derive(Clone, Default)]
struct BenchmarkSinkTelemetry {
    submit_ns: Arc<AtomicU64>,
    submit_calls: Arc<AtomicU64>,
    submitted_frames: Arc<AtomicU64>,
    nonzero_pcm_samples: Arc<AtomicU64>,
    track_nonzero: Arc<AtomicBool>,
}

impl BenchmarkSinkTelemetry {
    fn reset_submit_timing(&self) {
        self.submit_ns.store(0, Ordering::Relaxed);
        self.submit_calls.store(0, Ordering::Relaxed);
    }
}

struct BenchmarkSink {
    output_rate: RationalRate,
    telemetry: BenchmarkSinkTelemetry,
    status: PcmSinkStatus,
}

impl BenchmarkSink {
    fn new(output_rate: RationalRate, telemetry: BenchmarkSinkTelemetry) -> Self {
        Self {
            output_rate,
            telemetry,
            status: PcmSinkStatus::Running,
        }
    }
}

impl PcmSink for BenchmarkSink {
    type Error = Infallible;

    fn output_rate(&self) -> RationalRate {
        self.output_rate
    }

    fn try_submit(&mut self, samples: &[f32]) -> Result<PcmWriteReport, Self::Error> {
        let started = Instant::now();
        self.telemetry.submit_calls.fetch_add(1, Ordering::Relaxed);
        self.telemetry
            .submitted_frames
            .fetch_add(samples.len() as u64, Ordering::Relaxed);
        self.telemetry
            .submit_ns
            .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);

        if self.telemetry.track_nonzero.load(Ordering::Relaxed) {
            let nonzero = samples
                .iter()
                .filter(|sample| sample.abs() > f32::EPSILON)
                .count() as u64;
            self.telemetry
                .nonzero_pcm_samples
                .fetch_add(nonzero, Ordering::Relaxed);
        }

        Ok(PcmWriteReport {
            accepted_frames: samples.len(),
            dropped_frames: 0,
        })
    }

    fn stats(&self) -> PcmSinkStats {
        PcmSinkStats {
            status: self.status,
            queued_frames: 0,
            underrun_frames: 0,
            overflow_frames: 0,
            rendered_frames: self
                .telemetry
                .submitted_frames
                .load(Ordering::Relaxed),
        }
    }

    fn set_master_volume(&mut self, volume: f32) -> bool {
        volume.is_finite() && (0.0..=1.0).contains(&volume)
    }

    fn set_muted(&mut self, _muted: bool) {}

    fn stop(&mut self) -> Result<(), Self::Error> {
        self.status = PcmSinkStatus::Stopped;
        Ok(())
    }
}

#[derive(Default)]
struct IntegratedSummary {
    frame_digest: u64,
    frames: u64,
    master_ticks_per_frame: u128,
    cpu_tstates_per_frame: u64,
    psg_samples_per_frame: u64,
    pcm_frames_per_frame: u64,
    total_cpu_tstates: u64,
    total_psg_samples: u64,
    total_psg_samples_consumed: u64,
    total_pcm_frames_produced: u64,
    total_pcm_frames_delivered: u64,
    total_pcm_frames_dropped: u64,
    sink_submit_ns_total: u64,
    sink_submit_calls_total: u64,
    sink_submitted_frames: u64,
    sink_underrun_frames: u64,
    sink_overflow_frames: u64,
    nonzero_pcm_samples_observed: u64,
}

fn build_sms1_audio_session(
    telemetry: BenchmarkSinkTelemetry,
) -> Result<SmsAudioSession<BenchmarkSink, SMS1_FIR_TAPS, SMS1_FIR_PHASES>, Box<dyn Error>> {
    let runtime = build_sms1_runtime()?;
    let output_rate = RationalRate::new(BENCHMARK_OUTPUT_RATE, 1)?;
    let source_rate = sms1_source_rate()?;
    let config = SmsAudioSessionConfig {
        source_rate,
        coefficients: sms1_fir_coefficients(source_rate, output_rate),
        transfer: PsgOutputTransfer::ares_v148_master_system(),
        analog_stage: None,
        capture_capacity: SMS1_CAPTURE_CAPACITY,
        pcm_capacity: SMS1_PCM_CAPACITY,
    };
    let sink = BenchmarkSink::new(output_rate, telemetry);
    Ok(SmsAudioSession::new(runtime, sink, config)?)
}

fn completed_mode4_digest(
    frame: SmsRuntimeCompletedFrame,
) -> Result<u64, Box<dyn Error>> {
    match frame {
        SmsRuntimeCompletedFrame::Mode4(frame) => Ok(frame_digest(&frame)),
        SmsRuntimeCompletedFrame::Unconfigured { .. } => {
            Err("integrated SMS1 workload published an unconfigured frame".into())
        }
    }
}

fn run_integrated_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    expected_frame_digest: u64,
    expected_psg_samples_per_frame: u64,
    expected_pcm_frames_per_frame: u64,
) -> Result<IntegratedSummary, Box<dyn Error>> {
    let telemetry = BenchmarkSinkTelemetry::default();
    telemetry.track_nonzero.store(true, Ordering::Relaxed);
    let mut session = build_sms1_audio_session(telemetry.clone())?;
    let mut expected_session_digest = None;

    for _ in 0..WARMUP_RUNS {
        match session.run_software_modeled_frame_with_software_wait_latched_scroll()? {
            SmsAudioSessionFrameOutcome::FrameComplete { frame, .. } => {
                if let SmsRuntimeCompletedFrame::Mode4(frame) = frame {
                    expected_session_digest = Some(frame_digest(&frame));
                }
            }
            SmsAudioSessionFrameOutcome::StoppedBeforeBoundary { .. } => {
                return Err("integrated SMS1 audio session stopped during warmup".into());
            }
        }
    }

    let session_digest =
        expected_session_digest.ok_or("integrated SMS1 session did not reach Mode 4 in warmup")?;
    if session_digest != expected_frame_digest {
        return Err("integrated audio session frame differs from direct runtime capture digest".into());
    }
    let nonzero_pcm_samples_observed = telemetry.nonzero_pcm_samples.load(Ordering::Relaxed);
    if nonzero_pcm_samples_observed == 0 {
        return Err("SMS1 PSG tone workload produced only zero-valued PCM during warmup".into());
    }

    telemetry.track_nonzero.store(false, Ordering::Relaxed);
    telemetry.reset_submit_timing();
    let mut previous_audio = session.counters();
    let mut previous_time = session.current_time().ticks();
    let mut previous_submitted_frames = telemetry.submitted_frames.load(Ordering::Relaxed);
    let mut previous_submit_ns = 0_u64;
    let mut previous_submit_calls = 0_u64;
    let mut previous_sink_stats = session.sink_stats();

    let mut summary = IntegratedSummary {
        frame_digest: session_digest,
        master_ticks_per_frame: SMS1_NTSC_TICKS_PER_FRAME,
        cpu_tstates_per_frame: SMS1_NTSC_TSTATES_PER_FRAME,
        psg_samples_per_frame: expected_psg_samples_per_frame,
        pcm_frames_per_frame: expected_pcm_frames_per_frame,
        nonzero_pcm_samples_observed,
        ..IntegratedSummary::default()
    };

    for _ in 0..MEASURED_RUNS {
        let outcome = measure_stage(
            profiler,
            stages,
            ProfileMetric::IntegratedMachineFrame,
            || session.run_software_modeled_frame_with_software_wait_latched_scroll(),
        )?;
        let (frame, audio, sink_stats) = match outcome {
            SmsAudioSessionFrameOutcome::FrameComplete { frame, audio, sink } => {
                (frame, audio, sink)
            }
            SmsAudioSessionFrameOutcome::StoppedBeforeBoundary { .. } => {
                return Err("integrated SMS1 audio session stopped before frame completion".into());
            }
        };

        let current_digest = completed_mode4_digest(frame)?;
        if current_digest != expected_frame_digest {
            return Err("integrated SMS1 frame digest changed during measured frames".into());
        }

        let current_time = session.current_time().ticks();
        let elapsed_ticks = current_time
            .checked_sub(previous_time)
            .ok_or("integrated SMS1 session time regressed")?;
        if elapsed_ticks != SMS1_NTSC_TICKS_PER_FRAME {
            return Err(format!(
                "integrated frame advanced {elapsed_ticks} master ticks; expected {}",
                SMS1_NTSC_TICKS_PER_FRAME
            )
            .into());
        }
        let cpu_tstates = elapsed_ticks / SMS1_MASTER_TICKS_PER_TSTATE;
        if cpu_tstates != u128::from(SMS1_NTSC_TSTATES_PER_FRAME) {
            return Err("integrated frame Z80 T-state count differs from SMS1 NTSC profile".into());
        }

        let psg_samples = audio
            .psg_samples_captured
            .checked_sub(previous_audio.psg_samples_captured)
            .ok_or("integrated PSG capture counter regressed")?;
        let psg_samples_consumed = audio
            .psg_samples_consumed
            .checked_sub(previous_audio.psg_samples_consumed)
            .ok_or("integrated PSG consumption counter regressed")?;
        if psg_samples_consumed != psg_samples {
            return Err("integrated PSG capture and DSP consumption counts differ".into());
        }
        let pcm_produced = audio
            .pcm_frames_produced
            .checked_sub(previous_audio.pcm_frames_produced)
            .ok_or("integrated PCM production counter regressed")?;
        let pcm_delivered = audio
            .pcm_frames_delivered
            .checked_sub(previous_audio.pcm_frames_delivered)
            .ok_or("integrated PCM delivery counter regressed")?;
        let pcm_dropped = audio
            .pcm_frames_dropped
            .checked_sub(previous_audio.pcm_frames_dropped)
            .ok_or("integrated PCM drop counter regressed")?;
        if psg_samples != expected_psg_samples_per_frame {
            return Err(format!(
                "integrated PSG samples/frame {psg_samples} differ from direct capture {expected_psg_samples_per_frame}"
            )
            .into());
        }
        if pcm_produced != expected_pcm_frames_per_frame || pcm_delivered != pcm_produced {
            return Err("integrated PCM production/delivery differs from DSP full-frame result".into());
        }
        if pcm_dropped != 0 {
            return Err("benchmark sink unexpectedly dropped PCM frames".into());
        }

        let submitted_frames = telemetry.submitted_frames.load(Ordering::Relaxed);
        let submitted_delta = submitted_frames
            .checked_sub(previous_submitted_frames)
            .ok_or("benchmark sink submitted-frame counter regressed")?;
        if submitted_delta != pcm_delivered {
            return Err("benchmark sink accepted-frame count differs from session delivery".into());
        }
        let submit_ns = telemetry.submit_ns.load(Ordering::Relaxed);
        let submit_calls = telemetry.submit_calls.load(Ordering::Relaxed);
        let submit_ns_delta = submit_ns
            .checked_sub(previous_submit_ns)
            .ok_or("benchmark sink timing counter regressed")?;
        let submit_calls_delta = submit_calls
            .checked_sub(previous_submit_calls)
            .ok_or("benchmark sink call counter regressed")?;
        summary.sink_submit_ns_total += submit_ns_delta;
        summary.sink_submit_calls_total += submit_calls_delta;
        summary.sink_submitted_frames += submitted_delta;
        summary.sink_underrun_frames += sink_stats
            .underrun_frames
            .saturating_sub(previous_sink_stats.underrun_frames);
        summary.sink_overflow_frames += sink_stats
            .overflow_frames
            .saturating_sub(previous_sink_stats.overflow_frames);

        summary.frames += 1;
        summary.total_cpu_tstates += cpu_tstates as u64;
        summary.total_psg_samples += psg_samples;
        summary.total_psg_samples_consumed += psg_samples_consumed;
        summary.total_pcm_frames_produced += pcm_produced;
        summary.total_pcm_frames_delivered += pcm_delivered;
        summary.total_pcm_frames_dropped += pcm_dropped;
        stages[ProfileMetric::IntegratedMachineFrame as usize].work_units += 1;

        previous_audio = audio;
        previous_time = current_time;
        previous_submitted_frames = submitted_frames;
        previous_submit_ns = submit_ns;
        previous_submit_calls = submit_calls;
        previous_sink_stats = sink_stats;
    }

    if let Some(error) = session.last_audio_error() {
        return Err(format!("integrated SMS1 audio session reported an error: {error}").into());
    }
    session.stop()?;
    Ok(summary)
}

fn frame_digest(frame: &SmsRuntimeFrame) -> u64 {
    let mut hash = FNV_OFFSET;
    for scanline in frame.scanlines() {
        for pixel in &scanline.pixels {
            hash = hash_byte(hash, pixel.red);
            hash = hash_byte(hash, pixel.green);
            hash = hash_byte(hash, pixel.blue);
        }
    }
    hash
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(FNV_OFFSET, |hash, byte| hash_byte(hash, *byte))
}

fn hash_f32(samples: &[f32]) -> u64 {
    samples.iter().fold(FNV_OFFSET, |hash, sample| {
        sample
            .to_bits()
            .to_le_bytes()
            .into_iter()
            .fold(hash, hash_byte)
    })
}

fn hash_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn mix_digest(current: u64, next: u64) -> u64 {
    hash_bytes(&[current.to_le_bytes(), next.to_le_bytes()].concat())
}

fn percentile_nearest_rank(values: &mut [u64], percentile: usize) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let rank = (values.len() * percentile).div_ceil(100);
    values[rank.saturating_sub(1)]
}

fn unit_label(metric: ProfileMetric) -> &'static str {
    match metric {
        ProfileMetric::MachineTotal | ProfileMetric::PsgCaptureRun => "tstates",
        ProfileMetric::AudioDsp => "pcm_frames",
        ProfileMetric::AudioHostPipeline => "pcm_frames",
        ProfileMetric::VdpFrame
        | ProfileMetric::PresenterPack
        | ProfileMetric::PresenterUpload
        | ProfileMetric::IntegratedMachineFrame => "frames",
        ProfileMetric::Chronos
        | ProfileMetric::Z80
        | ProfileMetric::BusMemory
        | ProfileMetric::Vdp
        | ProfileMetric::Psg => "unspecified",
    }
}

fn clean_metadata(value: &str) -> String {
    value.replace(['\n', '\r'], " ").replace(',', ";")
}

#[allow(clippy::too_many_arguments)]
fn build_report(
    commit: &str,
    rustc_version: &str,
    profiler: &ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    psg_capture: &PsgCaptureSummary,
    audio_dsp: &AudioDspSummary,
    vdp_frame_digest: u64,
    presenter_pack_digest: u64,
    presenter: &PresenterSummary,
    audio_host: &AudioHostSummary,
    integrated: &IntegratedSummary,
) -> String {
    let snapshot = profiler.snapshot();
    let mut output = String::new();
    let _ = writeln!(output, "# commit={}", clean_metadata(commit));
    let _ = writeln!(output, "# rustc={}", clean_metadata(rustc_version));
    let _ = writeln!(output, "# os={}", std::env::consts::OS);
    let _ = writeln!(output, "# arch={}", std::env::consts::ARCH);
    let _ = writeln!(
        output,
        "# processor={}",
        clean_metadata(&std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default())
    );
    let _ = writeln!(output, "# warmup_runs={WARMUP_RUNS}");
    let _ = writeln!(output, "# measured_runs={MEASURED_RUNS}");
    let _ = writeln!(
        output,
        "# cpu_rom=32KiB generated SMS1 cartridge; VDP Mode 4 initialization, PSG Tone 0 setup, mapped ROM reads and VDP data-port reads"
    );
    let _ = writeln!(
        output,
        "# software_profile=SMS1_NTSC_JAPAN; software-compatibility profile, not physical silicon identity"
    );
    let _ = writeln!(
        output,
        "# software_clock_ratio=1:3 Z80 T-state to SMS1 NTSC master-tick ratio from the admitted software profile"
    );
    let _ = writeln!(
        output,
        "# raster=full {}-line SMS1 NTSC frame; {} master ticks/line; {} master ticks/frame; {} Z80 T-states/frame",
        SMS1_NTSC_LINES_PER_FRAME,
        SMS1_NTSC_TICKS_PER_LINE,
        SMS1_NTSC_TICKS_PER_FRAME,
        SMS1_NTSC_TSTATES_PER_FRAME
    );
    let _ = writeln!(
        output,
        "# vdp_fixture=generated ROM configures Mode 4 through VDP ports; the separate VDP-only stage retains its patterned synthetic fixture"
    );
    let _ = writeln!(
        output,
        "# mapper=profile-detected Sega Standard mapper; generated 32KiB ROM; CPU reads mapped cartridge window at $4000"
    );
    let _ = writeln!(
        output,
        "# psg_capture_samples_total={}",
        psg_capture.total_samples
    );
    let _ = writeln!(
        output,
        "# psg_capture_samples_per_frame={}",
        psg_capture.samples_per_frame
    );
    let _ = writeln!(
        output,
        "# psg_capture_frame_digest={:016x}",
        psg_capture.frame_digest
    );
    let _ = writeln!(
        output,
        "# audio_dsp=32 taps x 64 phases; source_rate={}/{}; output_rate={}/1; Ares v1.48 transfer; analog stage disabled",
        SMS1_PSG_SOURCE_RATE_NUMERATOR,
        SMS1_PSG_SOURCE_RATE_DENOMINATOR,
        BENCHMARK_OUTPUT_RATE
    );
    let _ = writeln!(
        output,
        "# audio_dsp_input_samples_per_frame={}",
        audio_dsp.input_samples_per_frame
    );
    let _ = writeln!(
        output,
        "# audio_dsp_pcm_frames_per_frame={}",
        audio_dsp.pcm_frames_per_frame
    );
    let _ = writeln!(
        output,
        "# audio_dsp_pcm_digest={:016x}",
        audio_dsp.pcm_digest
    );
    let _ = writeln!(output, "# vdp_microbenchmark_frame_digest={vdp_frame_digest:016x}");
    let _ = writeln!(
        output,
        "# presenter_pack_digest={presenter_pack_digest:016x}"
    );
    let _ = writeln!(
        output,
        "# audio_source_rate_for_wasapi=synthetic 1:1 host-probe samples; not a PSG clock claim"
    );
    let _ = writeln!(output, "# wgpu_available={}", presenter.available);
    let _ = writeln!(
        output,
        "# wgpu_error={}",
        clean_metadata(presenter.error.as_deref().unwrap_or("none"))
    );
    let _ = writeln!(
        output,
        "# wgpu_adapter={}",
        clean_metadata(presenter.adapter_info.as_deref().unwrap_or("unavailable"))
    );
    let _ = writeln!(
        output,
        "# wgpu_readback={}",
        clean_metadata(presenter.readback_status.as_deref().unwrap_or("not-run"))
    );
    let _ = writeln!(output, "# wasapi_available={}", audio_host.available);
    let _ = writeln!(
        output,
        "# wasapi_error={}",
        clean_metadata(audio_host.error.as_deref().unwrap_or("none"))
    );
    let _ = writeln!(
        output,
        "# wasapi_info={}",
        clean_metadata(audio_host.info.as_deref().unwrap_or("unavailable"))
    );
    let _ = writeln!(
        output,
        "# wasapi_status={}",
        clean_metadata(audio_host.status.as_deref().unwrap_or("unavailable"))
    );
    let _ = writeln!(
        output,
        "# wasapi_stats={}",
        clean_metadata(audio_host.stats.as_deref().unwrap_or("unavailable"))
    );
    let _ = writeln!(
        output,
        "# wasapi_accepted_frames={}",
        audio_host.accepted_frames
    );
    let _ = writeln!(
        output,
        "# wasapi_dropped_frames={}",
        audio_host.dropped_frames
    );
    let _ = writeln!(
        output,
        "# integrated_host_audio_and_presenter=physical WASAPI and WGPU probes are separate from the deterministic benchmark sink and backend throughput"
    );
    let _ = writeln!(
        output,
        "# integrated_machine_frame_digest={:016x}",
        integrated.frame_digest
    );
    let _ = writeln!(output, "# integrated_machine_frames={}", integrated.frames);
    let _ = writeln!(
        output,
        "# integrated_machine_frame_scope=SmsAudioSession full frame: Z80, CHRONOS, bus/memory, mapper, VDP, PSG capture, 32x64 FIR/DSP and deterministic benchmark sink submission"
    );
    let _ = writeln!(
        output,
        "# integrated_machine_frame_inputs=generated ROM at runtime; SMS1_NTSC_JAPAN software profile; 262-line raster; active PSG Tone 0; no external ROM or BIOS"
    );
    let _ = writeln!(
        output,
        "# integrated_master_ticks_per_frame={}",
        integrated.master_ticks_per_frame
    );
    let _ = writeln!(
        output,
        "# integrated_z80_tstates_per_frame={}",
        integrated.cpu_tstates_per_frame
    );
    let _ = writeln!(
        output,
        "# integrated_total_z80_tstates={}",
        integrated.total_cpu_tstates
    );
    let _ = writeln!(
        output,
        "# integrated_psg_samples_per_frame={}",
        integrated.psg_samples_per_frame
    );
    let _ = writeln!(
        output,
        "# integrated_total_psg_samples_captured={}",
        integrated.total_psg_samples
    );
    let _ = writeln!(
        output,
        "# integrated_total_psg_samples_consumed={}",
        integrated.total_psg_samples_consumed
    );
    let _ = writeln!(
        output,
        "# integrated_pcm_frames_per_frame={}",
        integrated.pcm_frames_per_frame
    );
    let _ = writeln!(
        output,
        "# integrated_total_pcm_frames_produced={}",
        integrated.total_pcm_frames_produced
    );
    let _ = writeln!(
        output,
        "# integrated_total_pcm_frames_delivered={}",
        integrated.total_pcm_frames_delivered
    );
    let _ = writeln!(
        output,
        "# integrated_total_pcm_frames_dropped={}",
        integrated.total_pcm_frames_dropped
    );
    let _ = writeln!(
        output,
        "# integrated_sink_type=deterministic BenchmarkSink no-op; 48kHz reference output; not physical WASAPI"
    );
    let _ = writeln!(
        output,
        "# integrated_sink_submit_ns_total={}",
        integrated.sink_submit_ns_total
    );
    let _ = writeln!(
        output,
        "# integrated_sink_submit_calls_total={}",
        integrated.sink_submit_calls_total
    );
    let _ = writeln!(
        output,
        "# integrated_sink_submitted_frames={}",
        integrated.sink_submitted_frames
    );
    let _ = writeln!(
        output,
        "# integrated_sink_underrun_frames={}",
        integrated.sink_underrun_frames
    );
    let _ = writeln!(
        output,
        "# integrated_sink_overflow_frames={}",
        integrated.sink_overflow_frames
    );
    let _ = writeln!(
        output,
        "# integrated_nonzero_pcm_samples_observed={}",
        integrated.nonzero_pcm_samples_observed
    );
    let _ = writeln!(
        output,
        "# frame_buffer_recycling=not exposed by SmsAudioSession; per-frame allocations remain included in the measured production path"
    );
    let _ = writeln!(
        output,
        "# exclusive_component_timings=Z80/bus/VDP/PSG per-frame exclusive timings are not instrumented; full-frame capture, DSP and session stages are measured separately"
    );
    let _ = writeln!(
        output,
        "# transaction_count=NOT_INSTRUMENTED; snapshot_count=NOT_INSTRUMENTED; bytes_copied=NOT_INSTRUMENTED"
    );
    let _ = writeln!(
        output,
        "# production_io_irq=only operations exercised by the generated ROM; unresolved operations remain fail-closed"
    );
    let _ = writeln!(
        output,
        "# fm=not present in this SMS PSG benchmark; no YM2413 performance claim"
    );
    let _ = writeln!(output, "# performance_budget_8ms=NOT_SIGNED_OFF");
    let integrated_metric = snapshot.metric(ProfileMetric::IntegratedMachineFrame);
    let mut integrated_durations = stages[ProfileMetric::IntegratedMachineFrame as usize]
        .durations_ns
        .clone();
    let integrated_p95_ns = percentile_nearest_rank(&mut integrated_durations, 95);
    let integrated_p99_ns = percentile_nearest_rank(&mut integrated_durations, 99);
    let integrated_mean_ns = integrated_metric.mean_ns().unwrap_or(0);
    let integrated_fps_mean = if integrated_mean_ns > 0.0 {
        1_000_000_000.0 / integrated_mean_ns
    } else {
        0.0
    };
    let integrated_fps_p95 = if integrated_p95_ns > 0 {
        1_000_000_000.0 / integrated_p95_ns as f64
    } else {
        0.0
    };
    let integrated_60fps_gate =
        integrated_mean_ns <= 16_666_667.0 && integrated_p95_ns <= 16_666_667;
    let _ = writeln!(
        output,
        "# integrated_frame_mean_ns={integrated_mean_ns:.0}"
    );
    let _ = writeln!(
        output,
        "# integrated_frame_p95_ns={integrated_p95_ns}"
    );
    let _ = writeln!(
        output,
        "# integrated_frame_p99_ns={integrated_p99_ns}"
    );
    let _ = writeln!(
        output,
        "# integrated_fps_mean={integrated_fps_mean:.3}"
    );
    let _ = writeln!(
        output,
        "# integrated_fps_p95={integrated_fps_p95:.3}"
    );
    let _ = writeln!(
        output,
        "# integrated_60fps_gate={}",
        if integrated_60fps_gate { "PASS" } else { "FAIL" }
    );
    let _ = writeln!(
        output,
        "# gui_physical_validation=NOT_RUN; headless WGPU upload is not Slint window/surface validation"
    );
    let _ = writeln!(
        output,
        "# timing=host wall-time only; WGPU upload is queue submission, not GPU completion"
    );
    let _ = writeln!(
        output,
        "# allocation_scope=main-thread allocations only; WGPU/WASAPI worker-thread allocations excluded"
    );
    let _ = writeln!(output, "# fps_threshold=60; p95 and mean frame time must both be <= 16.667ms");
    let _ = writeln!(
        output,
        "metric,samples,total_ns,mean_ns,p50_ns,p95_ns,p99_ns,max_ns,work_units,unit,throughput_per_sec,main_thread_allocations,main_thread_allocated_bytes"
    );

    for metric in ProfileMetric::ALL {
        let stage = &mut stages[metric as usize];
        if stage.durations_ns.is_empty() {
            continue;
        }
        let metric_snapshot = snapshot.metric(metric);
        let p50 = percentile_nearest_rank(&mut stage.durations_ns, 50);
        let p95 = percentile_nearest_rank(&mut stage.durations_ns, 95);
        let p99 = percentile_nearest_rank(&mut stage.durations_ns, 99);
        let mean_ns = metric_snapshot.mean_ns().unwrap_or(0);
        let throughput = if metric_snapshot.total_ns == 0 {
            0.0
        } else {
            stage.work_units as f64 * 1_000_000_000.0 / metric_snapshot.total_ns as f64
        };
        let _ = writeln!(
            output,
            "{},{},{},{},{},{},{},{},{},{},{:.3},{},{}",
            metric.label(),
            metric_snapshot.samples,
            metric_snapshot.total_ns,
            mean_ns,
            p50,
            p95,
            p99,
            metric_snapshot.max_ns,
            stage.work_units,
            unit_label(metric),
            throughput,
            stage.allocation_count,
            stage.allocated_bytes,
        );
    }
    output
}
