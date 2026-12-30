//! Deterministic SMS V2 component and integrated host-pipeline benchmark.
//!
//! Every timing value in this executable is host wall-time. The software clock
//! ratio, raster boundary interval, ROM, PSG snapshot and DSP configuration are
//! synthetic benchmark inputs only; they are not SMS hardware timing, reset,
//! boot, PSG source-rate or analog-filter claims.

mod batch_prototype;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use sun_bus_core::WaitSource;
use sun_chronos_coordinator::{AdvanceConstraints, TemporalIdentity};
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
use sun_performance::{ProfileMetric, ProfileMode, ProfileRecorder, ProfileSnapshot};
use sun_sms_audio_dsp::{PsgDigitalFrame, PsgPcmPipeline};
use sun_sms_audio_host::{
    OutputConfig, PsgOutputTransfer, RationalRate, SmsAudioOutput, WasapiOutput,
};
use sun_sms_machine::{
    DeviceModelIdentity, SmsMachineContextAuthority, SmsVdpLineBoundary, SmsVdpRasterCursor,
    WaitSampleInput,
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
    SmsCartridgeMapping, SmsPsgCaptureSample, SmsRuntime, SmsRuntimeFrame,
    SmsRuntimeFrameAssembler, SmsRuntimeFrameStepOutcome, SmsRuntimeMedia, SmsRuntimeSessionConfig,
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
    let prototype_report = batch_prototype::run()?;
    println!("{prototype_report}");
    if std::env::args().any(|argument| argument == "--batch-prototype-only") {
        return Ok(());
    }

    let commit = std::env::var("SUN_BENCH_COMMIT").unwrap_or_else(|_| "local-unpinned".into());
    let rustc_version = std::env::var("RUSTC_VERSION").unwrap_or_else(|_| "not-recorded".into());
    let mut profiler = ProfileRecorder::new(true);
    let mut stages: [StageStats; ProfileMetric::COUNT] =
        std::array::from_fn(|_| StageStats::with_capacity(MEASURED_RUNS));

    run_machine_total_benchmark(&mut profiler, &mut stages)?;
    let (captured_digital_block, total_captured_samples) =
        run_psg_capture_benchmark(&mut profiler, &mut stages)?;
    let pcm_digest = run_audio_dsp_benchmark(&mut profiler, &mut stages, &captured_digital_block)?;

    let (first_vdp_frame, vdp_frame_digest) = run_vdp_frame_benchmark(&mut profiler, &mut stages)?;
    let presenter_pack_digest =
        run_presenter_pack_benchmark(&mut profiler, &mut stages, &first_vdp_frame)?;

    let presenter_summary =
        run_presenter_upload_benchmark(&mut profiler, &mut stages, &first_vdp_frame)?;
    let audio_host_summary = run_audio_host_pipeline_benchmark(&mut profiler, &mut stages)?;

    let integrated_summary =
        run_integrated_benchmark(&mut profiler, &mut stages, vdp_frame_digest)?;
    let integrated_profile = run_integrated_profile_benchmark(vdp_frame_digest)?;

    let csv = build_report(
        &commit,
        &rustc_version,
        &profiler,
        &mut stages,
        total_captured_samples,
        pcm_digest,
        vdp_frame_digest,
        presenter_pack_digest,
        &presenter_summary,
        &audio_host_summary,
        &integrated_summary,
        &integrated_profile,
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

const fn raster_identity() -> TemporalIdentity {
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
    registers[1] = 0x40; // R1 D6 set: display enabled.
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

fn run_psg_capture_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
) -> Result<(Vec<PsgDigitalFrame>, u64), Box<dyn Error>> {
    let mut runtime = build_runtime()?;
    let empty = empty_capture_sample();
    let mut capture = vec![empty; MAX_CAPTURE_SAMPLES];
    for _ in 0..WARMUP_RUNS {
        run_capture_batch(&mut runtime, CPU_TSTATES_PER_SAMPLE, &mut capture);
    }

    let mut first_block = Vec::with_capacity(MAX_CAPTURE_SAMPLES);
    let mut total_captured = 0_u64;
    for sample in 0..MEASURED_RUNS {
        let (tstates, samples_written) =
            measure_stage(profiler, stages, ProfileMetric::PsgCaptureRun, || {
                run_capture_batch(&mut runtime, CPU_TSTATES_PER_SAMPLE, &mut capture)
            });
        stages[ProfileMetric::PsgCaptureRun as usize].work_units += tstates;
        total_captured += samples_written as u64;
        if sample == 0 {
            first_block.extend(
                capture[..samples_written]
                    .iter()
                    .map(|sample| sample.output),
            );
        }
    }
    if first_block.is_empty() {
        return Err("PSG capture produced no digital samples".into());
    }
    Ok((first_block, total_captured))
}

fn make_dsp_pipeline(
    max_input_frames: usize,
    max_output_frames: usize,
) -> Result<PsgPcmPipeline<1, 1>, Box<dyn Error>> {
    let rate = RationalRate::new(1, 1)?;
    Ok(PsgPcmPipeline::new(
        rate,
        rate,
        [[1.0]],
        PsgOutputTransfer::ares_v148_master_system(),
        None,
        max_input_frames,
        max_output_frames,
    )?)
}

fn run_audio_dsp_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    digital_input: &[PsgDigitalFrame],
) -> Result<u64, Box<dyn Error>> {
    let mut pipeline = make_dsp_pipeline(DSP_BUFFER_CAPACITY, DSP_BUFFER_CAPACITY)?;
    let mut pcm_output = vec![0.0_f32; DSP_BUFFER_CAPACITY];
    for _ in 0..WARMUP_RUNS {
        pipeline.process_into(digital_input, &mut pcm_output)?;
    }

    let mut digest = FNV_OFFSET;
    for _ in 0..MEASURED_RUNS {
        let report = measure_stage(profiler, stages, ProfileMetric::AudioDsp, || {
            pipeline
                .process_into(digital_input, &mut pcm_output)
                .expect("bounded DSP block must process")
        });
        assert!(report.output_frames > 0);
        stages[ProfileMetric::AudioDsp as usize].work_units += report.input_frames as u64;
        let block_digest = hash_f32(&pcm_output[..report.output_frames]);
        digest = mix_digest(digest, block_digest);
    }
    Ok(digest)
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
        stages[ProfileMetric::PresenterPack as usize].work_units +=
            (SMS_FRAME_WIDTH * SMS_FRAME_HEIGHT) as u64;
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
        stages[ProfileMetric::PresenterUpload as usize].work_units +=
            u64::try_from(packed.byte_len()).unwrap_or(u64::MAX);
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

#[derive(Default)]
struct IntegratedSummary {
    frame_digest: u64,
    frames: u64,
}

fn run_integrated_frame(
    runtime: &mut SmsRuntime,
    assembler: &mut SmsRuntimeFrameAssembler,
    frame_index: u64,
) -> Result<SmsRuntimeFrame, Box<dyn Error>> {
    // Keep the integrated benchmark on the same proven serial boundary path as
    // the VDP benchmark. A single implementation prevents the two harnesses
    // from drifting in their supplied CHRONOS boundary sequence.
    run_vdp_frame(runtime, assembler, frame_index)
}

fn run_integrated_benchmark(
    profiler: &mut ProfileRecorder,
    stages: &mut [StageStats; ProfileMetric::COUNT],
    expected_vdp_digest: u64,
) -> Result<IntegratedSummary, Box<dyn Error>> {
    let mut runtime = build_runtime()?;
    let mut assembler = new_frame_assembler()?;

    for frame_index in 0..WARMUP_RUNS as u64 {
        let frame = run_integrated_frame(&mut runtime, &mut assembler, frame_index)?;
        assembler
            .recycle_frame(frame)
            .map_err(|_| "integrated warmup frame buffer could not be recycled")?;
    }

    let mut summary = IntegratedSummary::default();
    for sample in 0..MEASURED_RUNS {
        let frame_index = (WARMUP_RUNS + sample) as u64;
        let tstates_before = runtime.machine_performance_counters().z80_tstates_completed;
        let frame = measure_stage(
            profiler,
            stages,
            ProfileMetric::IntegratedMachineFrame,
            || {
                run_integrated_frame(&mut runtime, &mut assembler, frame_index)
                    .expect("integrated backend machine frame must complete")
            },
        );
        let tstates_after = runtime.machine_performance_counters().z80_tstates_completed;
        stages[ProfileMetric::IntegratedMachineFrame as usize].work_units +=
            tstates_after.saturating_sub(tstates_before);

        let current_frame_digest = frame_digest(&frame);
        if sample == 0 && current_frame_digest != expected_vdp_digest {
            return Err("integrated machine frame differs from VDP-only frame digest".into());
        }
        summary.frame_digest = mix_digest(summary.frame_digest, current_frame_digest);
        summary.frames += 1;
        assembler
            .recycle_frame(frame)
            .map_err(|_| "integrated measured frame buffer could not be recycled")?;
    }

    Ok(summary)
}

fn run_integrated_profile_benchmark(
    expected_vdp_digest: u64,
) -> Result<ProfileSnapshot, Box<dyn Error>> {
    let mut runtime = build_runtime()?;
    let mut assembler = new_frame_assembler()?;

    for frame_index in 0..WARMUP_RUNS as u64 {
        let frame = run_integrated_frame(&mut runtime, &mut assembler, frame_index)?;
        assembler
            .recycle_frame(frame)
            .map_err(|_| "profile warmup frame buffer could not be recycled")?;
    }

    // Profile component spans in a separate replay so profiling overhead does
    // not contaminate the unprofiled IntegratedMachineFrame wall-time samples.
    runtime.set_profile_mode(ProfileMode::Profile);
    for sample in 0..MEASURED_RUNS {
        let frame_index = (WARMUP_RUNS + sample) as u64;
        let frame = run_integrated_frame(&mut runtime, &mut assembler, frame_index)?;
        if sample == 0 && frame_digest(&frame) != expected_vdp_digest {
            return Err("profiled integrated frame differs from VDP-only frame digest".into());
        }
        assembler
            .recycle_frame(frame)
            .map_err(|_| "profiled frame buffer could not be recycled")?;
    }

    Ok(runtime.profile_snapshot())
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
        ProfileMetric::MachineTotal
        | ProfileMetric::PsgCaptureRun
        | ProfileMetric::IntegratedMachineFrame
        | ProfileMetric::BackendFrame => "tstates",
        ProfileMetric::AudioDsp => "digital_samples",
        ProfileMetric::AudioHostPipeline => "pcm_frames",
        ProfileMetric::Vdp => "scanlines",
        ProfileMetric::PresenterPack => "pixels",
        ProfileMetric::PresenterUpload => "bytes",
        ProfileMetric::VdpFrame => "frames",
        ProfileMetric::Chronos => "grant_calls",
        ProfileMetric::Z80 => "z80_completion_calls",
        ProfileMetric::BusMemory => "bus_memory_transactions",
        ProfileMetric::Psg => "psg_input_clock_edges",
        ProfileMetric::BusIo => "bus_io_transactions",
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
    total_captured_samples: u64,
    pcm_digest: u64,
    vdp_frame_digest: u64,
    presenter_pack_digest: u64,
    presenter: &PresenterSummary,
    audio_host: &AudioHostSummary,
    integrated: &IntegratedSummary,
    integrated_profile: &ProfileSnapshot,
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
    let _ = writeln!(output, "# cpu_rom=48KiB all-NOP synthetic cartridge");
    let _ = writeln!(
        output,
        "# software_clock_ratio=1:1 synthetic benchmark input only"
    );
    let _ = writeln!(
        output,
        "# raster=VdpRegion::Ntsc frame_lines={} with {} synthetic MachineTime ticks per line; not hardware timing",
        VdpRegion::Ntsc.frame_lines(),
        SYNTHETIC_TICKS_PER_SCANLINE
    );
    let _ = writeln!(
        output,
        "# vdp_fixture=Mode4 patterned tile/name-table/sprite workload; r8={VDP_HORIZONTAL_SCROLL}; latched_r9={VDP_LATCHED_VERTICAL_SCROLL}"
    );
    let _ = writeln!(
        output,
        "# psg_capture_samples_total={total_captured_samples}"
    );
    let _ = writeln!(
        output,
        "# audio_dsp=1:1 synthetic rate; one-tap FIR [1.0]; Ares v1.48 transfer; no analog stage"
    );
    let _ = writeln!(
        output,
        "# audio_source_rate_for_wasapi=negotiated endpoint rate, explicitly synthetic 1:1 alignment; not a PSG clock claim"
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
        "# integrated_host_audio_and_presenter=measured in separate stages; excluded from backend frame timing"
    );
    let _ = writeln!(output, "# total_pcm_digest={pcm_digest:016x}");
    let _ = writeln!(output, "# vdp_frame_digest={vdp_frame_digest:016x}");
    let _ = writeln!(
        output,
        "# presenter_pack_digest={presenter_pack_digest:016x}"
    );
    let _ = writeln!(
        output,
        "# integrated_machine_frame_digest={:016x}",
        integrated.frame_digest
    );
    let _ = writeln!(output, "# integrated_machine_frames={}", integrated.frames);
    let _ = writeln!(
        output,
        "# integrated_machine_frame_scope=Z80+CHRONOS+bus/memory+VDP+PSG digital advancement; excludes PSG capture, PCM/DSP, WASAPI, WGPU, GUI and host pacing"
    );
    let _ = writeln!(
        output,
        "# integrated_machine_frame_inputs=synthetic 1:1 clock and fixed 4-T-state raster intervals; not a hardware timing claim"
    );
    let _ = writeln!(
        output,
        "# frame_buffer_recycling=completed frames return to SmsRuntimeFrameAssembler after synchronous consumption; retained presenter clone is outside frame-stage timing"
    );
    let _ = writeln!(
        output,
        "# component_profile=separate 101-frame replay with ProfileMode::Profile after warmup; excluded from unprofiled IntegratedMachineFrame wall-time samples"
    );
    let _ = writeln!(
        output,
        "# nested_profile_metrics=chronos_grant_path_inclusive includes the PSG preflight callback; component spans may overlap and must not be summed"
    );
    let _ = writeln!(
        output,
        "# internal_percentiles=ProfileRecorder 64-bucket log2 histogram upper bounds; outer stage percentiles use exact nearest-rank samples"
    );
    let _ = writeln!(
        output,
        "# exclusive_component_timings=not measured; SMS_PERF_BUDGET_001 is not signed off"
    );
    let _ = writeln!(
        output,
        "# production_io_irq=not included; operations remain BlockUnresolved/UNKNOWN"
    );
    let _ = writeln!(
        output,
        "# fm=not present in this benchmark; no YM2413 performance claim"
    );
    let _ = writeln!(output, "# performance_budget_8ms=NOT_SIGNED_OFF");
    let _ = writeln!(
        output,
        "# timing=host wall-time only; WGPU upload is queue submission, not GPU completion"
    );
    let _ = writeln!(
        output,
        "# allocation_scope=main-thread allocations only; WGPU/WASAPI worker-thread allocations excluded"
    );
    let _ = writeln!(output, "# fps_threshold=none; no 60-FPS pass/fail target");
    let _ = writeln!(
        output,
        "metric,samples,total_ns,mean_ns,p50_ns,p95_ns,p99_ns,max_ns,work_units,unit,throughput_per_sec,percentile_method,allocation_metrics_available,main_thread_allocations,main_thread_allocated_bytes"
    );

    for metric in ProfileMetric::ALL {
        let stage = &mut stages[metric as usize];
        let component_metric = matches!(
            metric,
            ProfileMetric::Chronos
                | ProfileMetric::Z80
                | ProfileMetric::BusMemory
                | ProfileMetric::Vdp
                | ProfileMetric::Psg
                | ProfileMetric::BusIo
        );
        let metric_snapshot = if component_metric {
            integrated_profile.metric(metric)
        } else {
            snapshot.metric(metric)
        };
        let has_stage_samples = !stage.durations_ns.is_empty();
        if !has_stage_samples && metric_snapshot.samples == 0 {
            continue;
        }

        let (p50, p95, p99, percentile_method) = if has_stage_samples {
            (
                percentile_nearest_rank(&mut stage.durations_ns, 50),
                percentile_nearest_rank(&mut stage.durations_ns, 95),
                percentile_nearest_rank(&mut stage.durations_ns, 99),
                "exact_nearest_rank",
            )
        } else {
            (
                metric_snapshot.percentile_upper_bound_ns(50).unwrap_or(0),
                metric_snapshot.percentile_upper_bound_ns(95).unwrap_or(0),
                metric_snapshot.percentile_upper_bound_ns(99).unwrap_or(0),
                "log2_histogram_upper_bound",
            )
        };
        let mean_ns = metric_snapshot.mean_ns().unwrap_or(0);
        let work_units = if has_stage_samples {
            stage.work_units
        } else {
            metric_snapshot.samples
        };
        let throughput = if metric_snapshot.total_ns == 0 {
            0.0
        } else {
            work_units as f64 * 1_000_000_000.0 / metric_snapshot.total_ns as f64
        };
        let allocation_metrics_available = has_stage_samples;
        let allocation_count = if allocation_metrics_available {
            stage.allocation_count.to_string()
        } else {
            String::new()
        };
        let allocated_bytes = if allocation_metrics_available {
            stage.allocated_bytes.to_string()
        } else {
            String::new()
        };
        let _ = writeln!(
            output,
            "{},{},{},{},{},{},{},{},{},{},{:.3},{},{},{},{}",
            metric.label(),
            metric_snapshot.samples,
            metric_snapshot.total_ns,
            mean_ns,
            p50,
            p95,
            p99,
            metric_snapshot.max_ns,
            work_units,
            unit_label(metric),
            throughput,
            percentile_method,
            allocation_metrics_available,
            allocation_count,
            allocated_bytes,
        );
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{
        AudioHostSummary, IntegratedSummary, PresenterSummary, ProfileMetric, ProfileRecorder,
        ProfileSnapshot, StageStats, build_report,
    };

    #[test]
    fn report_includes_nested_integrated_profile_metrics_and_marks_percentiles() {
        let profiler = ProfileRecorder::new(true);
        let mut stages: [StageStats; ProfileMetric::COUNT] =
            std::array::from_fn(|_| StageStats::default());
        let mut component_profiler = ProfileRecorder::new(true);
        component_profiler.record_ns(ProfileMetric::Chronos, 100);
        component_profiler.record_ns(ProfileMetric::Psg, 50);
        let integrated_profile: ProfileSnapshot = component_profiler.snapshot();

        let report = build_report(
            "test-head",
            "rustc test",
            &profiler,
            &mut stages,
            0,
            0,
            0,
            0,
            &PresenterSummary::default(),
            &AudioHostSummary::default(),
            &IntegratedSummary::default(),
            &integrated_profile,
        );

        assert!(report.contains("chronos_grant_path_inclusive"));
        assert!(report.contains("psg_input_clock"));
        assert!(report.contains("log2_histogram_upper_bound"));
        let chronos_row = report
            .lines()
            .find(|line| line.starts_with("chronos_grant_path_inclusive,"))
            .expect("nested CHRONOS metric row is present");
        assert!(chronos_row.contains(",log2_histogram_upper_bound,false,,"));
    }
}
