#![forbid(unsafe_code)]

//! Host-independent composition of SMS CHRONOS capture, PSG DSP and a PCM sink.
//!
//! This crate deliberately has no dependency on WASAPI, the desktop, or any
//! operating-system audio API. A sink is injected by the host adapter or by a
//! headless test. PCM delivery is downstream of committed runtime capture and
//! never participates in virtual-time advancement.

use core::fmt;
use std::time::Instant;

use sun_chronos_coordinator::AdvanceConstraints;
use sun_chronos_time::MachineTime;
use sun_sms_audio_dsp::{
    AnalogStageConfig, PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline, PsgPcmPipelineError,
    RationalRate,
};
pub use sun_sms_runtime::{
    FmDeviceMode, FmUsageObservation, ProfileMetric, ProfileMode, ProfileSnapshot, SmsCpuRunReport,
    SmsCpuRunStopReason, SmsDiagnosticSnapshot, SmsMachinePerformanceCounters,
    SmsPendingIoOperation, SmsPsgCaptureRunError, SmsPsgCaptureSample, SmsRuntime,
    SmsRuntimeCompletedFrame, SmsRuntimeFrame, SmsRuntimePerformanceCounters,
    SmsRuntimeSnapshotError, SmsRuntimeSnapshotV3, SmsRuntimeSoftwareFrameCaptureError,
    SmsRuntimeSoftwareFrameCaptureOutcome, SmsRuntimeSoftwareFrameError,
    SmsRuntimeSoftwareFramePolicyOutcome, WaitSampleInput,
};
use sun_z80_core::Z80Action;

const SOFTWARE_MODELED_FRAME_CAPTURE_CAPACITY: usize = 4096;

/// PCM queue write result. All values are mono PCM frames, never PSG samples.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PcmWriteReport {
    pub accepted_frames: usize,
    pub dropped_frames: usize,
}

/// Lifecycle state reported by an injected PCM sink.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PcmSinkStatus {
    #[default]
    Starting,
    Running,
    /// No endpoint is intentionally present because global audio processing is disabled.
    Disabled,
    Stopped,
    Failed,
}

/// Host-worker counters. Values are PCM frames and remain separate from PSG
/// capture/DSP counters maintained by this session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PcmSinkStats {
    pub status: PcmSinkStatus,
    pub queued_frames: usize,
    pub underrun_frames: u64,
    pub overflow_frames: u64,
    /// PCM frames successfully written to the host endpoint buffer; not confirmation of physical playback.
    pub rendered_frames: u64,
}

/// Injectable boundary for a non-blocking PCM endpoint.
///
/// Implementations may use WASAPI, another host API, or a deterministic fake.
/// The sink owns its output sample-rate negotiation and host-side volume/mute.
/// `try_submit` must never wait for playback or feed host time back into CHRONOS.
pub trait PcmSink {
    type Error: fmt::Display;

    /// Exact rational output rate selected by the sink/endpoint.
    fn output_rate(&self) -> RationalRate;

    /// Submit mono f32 frames without blocking. Partial acceptance is explicit.
    fn try_submit(&mut self, samples: &[f32]) -> Result<PcmWriteReport, Self::Error>;

    /// Current host state and counters.
    fn stats(&self) -> PcmSinkStats;

    /// Set host-only master gain. Return false for an invalid value.
    fn set_master_volume(&mut self, volume: f32) -> bool;

    /// Mute only host output; emulated PSG state and DSP phase continue.
    fn set_muted(&mut self, muted: bool);

    /// Stop and join the host worker using its bounded shutdown contract.
    fn stop(&mut self) -> Result<(), Self::Error>;
}

/// Explicit parameters required to construct one PSG-to-PCM session.
///
/// No sample rate, FIR coefficients, transfer curve, or analog stage is
/// inferred. In particular, callers must supply the profile's accepted PSG
/// source rate and the complete rational FIR phase bank.
pub struct SmsAudioSessionConfig<const TAPS: usize, const PHASES: usize> {
    pub source_rate: RationalRate,
    pub coefficients: [[f32; TAPS]; PHASES],
    pub transfer: PsgOutputTransfer,
    /// Optional and explicitly opt-in. None is the neutral default.
    pub analog_stage: Option<AnalogStageConfig>,
    pub capture_capacity: usize,
    pub pcm_capacity: usize,
}

/// Cumulative session counters. PSG samples and PCM frames use distinct fields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SmsAudioCounters {
    pub psg_samples_captured: u64,
    pub psg_samples_consumed: u64,
    pub pcm_frames_produced: u64,
    pub pcm_frames_delivered: u64,
    pub pcm_frames_dropped: u64,
}

/// One bounded runtime advancement plus the audio state observed after draining.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsAudioSessionReport {
    pub run: SmsCpuRunReport,
    pub audio: SmsAudioCounters,
    pub sink: PcmSinkStats,
}

/// One completed/resumable frame operation with its corresponding audio telemetry.
pub enum SmsAudioSessionFrameOutcome {
    FrameComplete {
        frame: SmsRuntimeCompletedFrame,
        audio: SmsAudioCounters,
        sink: PcmSinkStats,
    },
    StoppedBeforeBoundary {
        frame_index: u64,
        scanline_index: u16,
        collected_scanlines: usize,
        buffered_psg_samples: usize,
        stop_reason: SmsCpuRunStopReason,
        stop_at: MachineTime,
        audio: SmsAudioCounters,
        sink: PcmSinkStats,
    },
}

/// Failure in the unified frame/audio operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsAudioSessionFrameError {
    Runtime(SmsRuntimeSoftwareFrameCaptureError),
    RuntimeWithoutAudio(SmsRuntimeSoftwareFrameError),
    Audio(SmsAudioSessionError),
}

impl fmt::Display for SmsAudioSessionFrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsAudioSessionFrameError {}

/// Failure while advancing the machine or converting a committed capture block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsAudioSessionError {
    /// The original runtime capture error is preserved, including its committed
    /// sample count. Audio-side secondary failures remain in session telemetry.
    Machine(SmsPsgCaptureRunError),
    /// The machine rejected a CPU-only advancement while audio was disabled.
    MachineWithoutAudio,
    /// The capture block remains pending and can be retried without advancing
    /// the machine or replaying already committed DSP state.
    Pcm(PsgPcmPipelineError),
    NonMonotonicTimestamp {
        index: usize,
        previous_ticks: u128,
        current_ticks: u128,
    },
    CaptureBufferStalled,
    Stopped,
}

impl fmt::Display for SmsAudioSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsAudioSessionError {}

/// One SMS runtime composed with a stateful PSG PCM pipeline and injected sink.
pub struct SmsAudioSession<S, const TAPS: usize, const PHASES: usize>
where
    S: PcmSink,
{
    runtime: SmsRuntime,
    sink: S,
    pipeline: Option<PsgPcmPipeline<TAPS, PHASES>>,
    audio_enabled: bool,
    capture: Vec<SmsPsgCaptureSample>,
    digital_scratch: Vec<PsgDigitalFrame>,
    fm_scratch: Vec<Option<i32>>,
    fm_control_scratch: Vec<u8>,
    fm_gain: f32,
    fm_force_output: bool,
    pcm_scratch: Vec<f32>,
    pending_samples: usize,
    frame_capture: Vec<SmsPsgCaptureSample>,
    frame_audio_offset: usize,
    pending_frame: Option<SmsRuntimeCompletedFrame>,
    frame_capture_counted: bool,
    frame_vertical_scroll_latch: Option<u8>,
    last_capture_ticks: Option<u128>,
    counters: SmsAudioCounters,
    last_audio_error: Option<String>,
    backend_frame_call_started: Option<Instant>,
    backend_frame_active_ns: u64,
    backend_frame_tstates_start: Option<u64>,
    backend_frame_host_submit_ns: u64,
    last_backend_frame_time_ns: Option<u64>,
    last_integrated_frame_time_ns: Option<u64>,
    stopped: bool,
}

impl<S, const TAPS: usize, const PHASES: usize> SmsAudioSession<S, TAPS, PHASES>
where
    S: PcmSink,
{
    /// Construct the session and allocate all bounded working buffers once.
    pub fn new(
        runtime: SmsRuntime,
        sink: S,
        config: SmsAudioSessionConfig<TAPS, PHASES>,
    ) -> Result<Self, PsgPcmPipelineError> {
        if config.capture_capacity == 0 {
            return Err(PsgPcmPipelineError::InvalidCapacity);
        }
        let pipeline = PsgPcmPipeline::new(
            config.source_rate,
            sink.output_rate(),
            config.coefficients,
            config.transfer,
            config.analog_stage,
            config.capture_capacity,
            config.pcm_capacity,
        )?;
        let silent = SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            PsgDigitalFrame {
                channel_logic_levels: [false; 4],
                attenuation: [15; 4],
            },
        );
        Ok(Self {
            runtime,
            sink,
            pipeline: Some(pipeline),
            audio_enabled: true,
            capture: vec![silent; config.capture_capacity],
            digital_scratch: vec![silent.output; config.capture_capacity],
            fm_scratch: vec![None; config.capture_capacity],
            fm_control_scratch: vec![0; config.capture_capacity],
            fm_gain: 1.0,
            fm_force_output: false,
            pcm_scratch: vec![0.0; config.pcm_capacity],
            pending_samples: 0,
            frame_capture: Vec::new(),
            frame_audio_offset: 0,
            pending_frame: None,
            frame_capture_counted: false,
            frame_vertical_scroll_latch: None,
            last_capture_ticks: None,
            counters: SmsAudioCounters::default(),
            last_audio_error: None,
            backend_frame_call_started: None,
            backend_frame_active_ns: 0,
            backend_frame_tstates_start: None,
            backend_frame_host_submit_ns: 0,
            last_backend_frame_time_ns: None,
            last_integrated_frame_time_ns: None,
            stopped: false,
        })
    }

    /// Construct a CPU/video session without capture or DSP buffer allocation.
    /// The sink is retained for uniform lifecycle handling but is never submitted to.
    pub fn new_without_audio(runtime: SmsRuntime, sink: S) -> Self {
        Self {
            runtime,
            sink,
            pipeline: None,
            audio_enabled: false,
            capture: Vec::new(),
            digital_scratch: Vec::new(),
            fm_scratch: Vec::new(),
            fm_control_scratch: Vec::new(),
            fm_gain: 1.0,
            fm_force_output: false,
            pcm_scratch: Vec::new(),
            pending_samples: 0,
            frame_capture: Vec::new(),
            frame_audio_offset: 0,
            pending_frame: None,
            frame_capture_counted: false,
            frame_vertical_scroll_latch: None,
            last_capture_ticks: None,
            counters: SmsAudioCounters::default(),
            last_audio_error: None,
            backend_frame_call_started: None,
            backend_frame_active_ns: 0,
            backend_frame_tstates_start: None,
            backend_frame_host_submit_ns: 0,
            last_backend_frame_time_ns: None,
            last_integrated_frame_time_ns: None,
            stopped: false,
        }
    }

    /// Advance only through the runtime/CHRONOS path, draining every committed
    /// PSG capture block before resuming a capture-buffer-full stop.
    pub fn run_until<F>(
        &mut self,
        constraints: AdvanceConstraints,
        max_tstates: u64,
        mut wait_sample_provider: F,
    ) -> Result<SmsAudioSessionReport, SmsAudioSessionError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        if self.stopped {
            return Err(SmsAudioSessionError::Stopped);
        }
        if !self.audio_enabled {
            let profile_enabled = self.runtime.profile_enabled();
            let started = profile_enabled.then(Instant::now);
            let tstates_before = self
                .runtime
                .machine_performance_counters()
                .z80_tstates_completed;
            let run = self
                .runtime
                .run_sms_until_with_audio_policy(
                    constraints,
                    max_tstates,
                    sun_audio_policy::AudioProcessingMode::Disabled,
                    &mut wait_sample_provider,
                )
                .map_err(|_| SmsAudioSessionError::MachineWithoutAudio)?;
            if let Some(started) = started {
                let tstates_after = self
                    .runtime
                    .machine_performance_counters()
                    .z80_tstates_completed;
                self.runtime.record_profile_work(
                    ProfileMetric::MachineTotal,
                    u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                    tstates_after.saturating_sub(tstates_before),
                );
            }
            return Ok(SmsAudioSessionReport {
                run,
                audio: self.counters,
                sink: self.sink.stats(),
            });
        }
        self.retry_pending_audio()?;

        let start_time = self.runtime.current_time();
        let mut total_tstates = 0_u64;
        let mut total_instructions = 0_u64;
        let final_run = loop {
            let remaining = max_tstates.saturating_sub(total_tstates);
            let result = self.runtime.run_sms_until_with_psg_capture(
                constraints,
                remaining,
                &mut self.capture,
                &mut wait_sample_provider,
            );

            match result {
                Ok(report) => {
                    self.pending_samples = report.samples_written;
                    self.counters.psg_samples_captured = self
                        .counters
                        .psg_samples_captured
                        .saturating_add(report.samples_written as u64);
                    total_tstates = total_tstates.saturating_add(report.run.tstates_completed);
                    total_instructions =
                        total_instructions.saturating_add(report.run.instructions_completed);
                    let buffer_full = matches!(
                        report.run.stop_reason,
                        SmsCpuRunStopReason::PsgCaptureBufferFull { .. }
                    );
                    if self.pending_samples > 0 {
                        self.retry_pending_audio()?;
                    }
                    if buffer_full && total_tstates < max_tstates {
                        if report.samples_written == 0 {
                            return Err(SmsAudioSessionError::CaptureBufferStalled);
                        }
                        continue;
                    }
                    break report.run;
                }
                Err(error) => {
                    self.pending_samples = error.samples_written;
                    self.counters.psg_samples_captured = self
                        .counters
                        .psg_samples_captured
                        .saturating_add(error.samples_written as u64);
                    if self.pending_samples > 0
                        && let Err(audio_error) = self.retry_pending_audio()
                    {
                        self.last_audio_error = Some(audio_error.to_string());
                    }
                    return Err(SmsAudioSessionError::Machine(error));
                }
            }
        };

        let mut run = final_run;
        run.start_time = start_time;
        run.tstates_completed = total_tstates;
        run.instructions_completed = total_instructions;
        Ok(SmsAudioSessionReport {
            run,
            audio: self.counters,
            sink: self.sink.stats(),
        })
    }

    /// Advance one software-modeled frame and capture its PSG samples on the
    /// same CHRONOS timeline. DSP and sink publication begin only after the
    /// runtime has assembled all active scanlines successfully.
    ///
    /// A resumable stop retains the frame's staged samples for the next call.
    /// A runtime error also retains staging alongside the partial runtime/frame
    /// state, without feeding the DSP or sink; the original runtime error is
    /// returned and machine state is not rewound.
    pub fn run_software_modeled_frame_with_audio<F>(
        &mut self,
        latched_vertical_scroll: u8,
        wait_sample_provider: F,
    ) -> Result<SmsAudioSessionFrameOutcome, SmsAudioSessionFrameError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        self.run_software_modeled_frame_with_audio_mode::<F, false>(
            latched_vertical_scroll,
            wait_sample_provider,
        )
    }

    /// Same unified frame/audio path using the explicit `sms1-ntsc-japan`
    /// software-compatibility `/WAIT` policy (`WaitSource::SoftwareProfile`).
    ///
    /// Physical SMS1 `/WAIT` timing remains `UNKNOWN`. Unadmitted operations
    /// continue returning `None` and fail closed.
    pub fn run_software_modeled_frame_with_software_wait(
        &mut self,
        latched_vertical_scroll: u8,
    ) -> Result<SmsAudioSessionFrameOutcome, SmsAudioSessionFrameError> {
        self.run_software_modeled_frame_with_audio_mode::<_, true>(latched_vertical_scroll, |_| {
            None
        })
    }

    /// Run one frame using VDP R9 as the vertical-scroll latch.
    ///
    /// SMS1 samples R9 during vertical blanking. The value is retained across
    /// resumable stops and audio retries, then sampled again only after a frame
    /// has completed. This keeps mid-frame R9 writes for the following frame.
    pub fn run_software_modeled_frame_with_software_wait_latched_scroll(
        &mut self,
    ) -> Result<SmsAudioSessionFrameOutcome, SmsAudioSessionFrameError> {
        let latched_vertical_scroll = *self.frame_vertical_scroll_latch.get_or_insert_with(|| {
            self.runtime
                .machine()
                .vdp()
                .register(9)
                .expect("SMS VDP register 9 is part of the fixed register file")
        });
        let outcome = self.run_software_modeled_frame_with_software_wait(latched_vertical_scroll);
        if matches!(
            outcome,
            Ok(SmsAudioSessionFrameOutcome::FrameComplete { .. })
        ) {
            self.frame_vertical_scroll_latch = None;
        }
        outcome
    }

    fn run_software_modeled_frame_with_audio_mode<F, const SOFTWARE_WAIT: bool>(
        &mut self,
        latched_vertical_scroll: u8,
        mut wait_sample_provider: F,
    ) -> Result<SmsAudioSessionFrameOutcome, SmsAudioSessionFrameError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        if !self.audio_enabled {
            return self.run_software_modeled_frame_without_audio::<F, SOFTWARE_WAIT>(
                latched_vertical_scroll,
                wait_sample_provider,
            );
        }

        if self.stopped {
            return Err(SmsAudioSessionFrameError::Audio(
                SmsAudioSessionError::Stopped,
            ));
        }

        self.last_backend_frame_time_ns = None;
        self.last_integrated_frame_time_ns = None;
        if self.runtime.profile_enabled() {
            if self.backend_frame_tstates_start.is_none() {
                self.backend_frame_tstates_start = Some(
                    self.runtime
                        .machine_performance_counters()
                        .z80_tstates_completed,
                );
                self.backend_frame_active_ns = 0;
                self.backend_frame_host_submit_ns = 0;
            }
            self.backend_frame_call_started = Some(Instant::now());
        }

        if self.frame_capture.capacity() < SOFTWARE_MODELED_FRAME_CAPTURE_CAPACITY {
            self.frame_capture
                .reserve_exact(SOFTWARE_MODELED_FRAME_CAPTURE_CAPACITY - self.frame_capture.len());
        }

        if self.pending_frame.is_some() {
            if let Err(error) = self.finish_pending_frame_audio() {
                self.accumulate_backend_frame_call();
                return Err(SmsAudioSessionFrameError::Audio(error));
            }
            self.finish_profiled_frame();
            let frame = self
                .pending_frame
                .take()
                .expect("completed frame is retained");
            return Ok(SmsAudioSessionFrameOutcome::FrameComplete {
                frame,
                audio: self.counters,
                sink: self.sink.stats(),
            });
        }

        if self.pending_samples > 0
            && let Err(error) = self.retry_pending_audio()
        {
            self.accumulate_backend_frame_call();
            return Err(SmsAudioSessionFrameError::Audio(error));
        }

        let profile_enabled = self.runtime.profile_enabled();
        let started = profile_enabled.then(Instant::now);
        let tstates_before = self
            .runtime
            .machine_performance_counters()
            .z80_tstates_completed;
        let outcome = if SOFTWARE_WAIT {
            self.runtime
                .run_software_modeled_frame_with_psg_capture_and_software_wait(
                    latched_vertical_scroll,
                    &mut self.capture,
                    &mut self.frame_capture,
                )
        } else {
            self.runtime.run_software_modeled_frame_with_psg_capture(
                latched_vertical_scroll,
                &mut self.capture,
                &mut self.frame_capture,
                &mut wait_sample_provider,
            )
        };
        if let Some(started) = started {
            let tstates_after = self
                .runtime
                .machine_performance_counters()
                .z80_tstates_completed;
            self.runtime.record_profile_work(
                ProfileMetric::MachineTotal,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                tstates_after.saturating_sub(tstates_before),
            );
        }

        match outcome {
            Err(error) => {
                self.accumulate_backend_frame_call();
                // Retain the staged samples with the partial runtime/frame state.
                // A retry resumes the same frame; reset replaces the whole session.
                Err(SmsAudioSessionFrameError::Runtime(error))
            }
            Ok(SmsRuntimeSoftwareFrameCaptureOutcome::StoppedBeforeBoundary {
                boundary,
                frame_index,
                scanline_index,
                collected_scanlines,
                ..
            }) => {
                self.accumulate_backend_frame_call();
                let (stop_reason, stop_at) = match *boundary {
                    sun_sms_runtime::SmsVdpBoundaryCaptureRunOutcome::StoppedBeforeBoundary {
                        cpu,
                        ..
                    }
                    | sun_sms_runtime::SmsVdpBoundaryCaptureRunOutcome::Dispatched {
                        cpu, ..
                    } => (cpu.stop_reason, cpu.end_time),
                };
                Ok(SmsAudioSessionFrameOutcome::StoppedBeforeBoundary {
                    frame_index,
                    scanline_index,
                    collected_scanlines,
                    buffered_psg_samples: self.frame_capture.len(),
                    stop_reason,
                    stop_at,
                    audio: self.counters,
                    sink: self.sink.stats(),
                })
            }
            Ok(SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete {
                frame,
                samples_written: _,
            }) => {
                self.pending_frame = Some(frame);
                if !self.frame_capture_counted {
                    self.counters.psg_samples_captured = self
                        .counters
                        .psg_samples_captured
                        .saturating_add(self.frame_capture.len() as u64);
                    self.frame_capture_counted = true;
                }
                if let Err(error) = self.finish_pending_frame_audio() {
                    self.accumulate_backend_frame_call();
                    return Err(SmsAudioSessionFrameError::Audio(error));
                }
                self.finish_profiled_frame();
                let frame = self
                    .pending_frame
                    .take()
                    .expect("completed frame is retained");
                Ok(SmsAudioSessionFrameOutcome::FrameComplete {
                    frame,
                    audio: self.counters,
                    sink: self.sink.stats(),
                })
            }
        }
    }

    fn run_software_modeled_frame_without_audio<F, const SOFTWARE_WAIT: bool>(
        &mut self,
        latched_vertical_scroll: u8,
        wait_sample_provider: F,
    ) -> Result<SmsAudioSessionFrameOutcome, SmsAudioSessionFrameError>
    where
        F: FnMut(Z80Action) -> Option<WaitSampleInput>,
    {
        if self.stopped {
            return Err(SmsAudioSessionFrameError::Audio(
                SmsAudioSessionError::Stopped,
            ));
        }
        self.last_backend_frame_time_ns = None;
        self.last_integrated_frame_time_ns = None;
        if self.runtime.profile_enabled() {
            if self.backend_frame_tstates_start.is_none() {
                self.backend_frame_tstates_start = Some(
                    self.runtime
                        .machine_performance_counters()
                        .z80_tstates_completed,
                );
                self.backend_frame_active_ns = 0;
                self.backend_frame_host_submit_ns = 0;
            }
            self.backend_frame_call_started = Some(Instant::now());
        }

        let profile_enabled = self.runtime.profile_enabled();
        let started = profile_enabled.then(Instant::now);
        let tstates_before = self
            .runtime
            .machine_performance_counters()
            .z80_tstates_completed;
        let outcome = if SOFTWARE_WAIT {
            self.runtime
                .run_software_modeled_frame_with_audio_policy_and_software_wait(
                    latched_vertical_scroll,
                    sun_audio_policy::AudioProcessingMode::Disabled,
                )
        } else {
            self.runtime.run_software_modeled_frame_with_audio_policy(
                latched_vertical_scroll,
                sun_audio_policy::AudioProcessingMode::Disabled,
                wait_sample_provider,
            )
        };
        if let Some(started) = started {
            let tstates_after = self
                .runtime
                .machine_performance_counters()
                .z80_tstates_completed;
            self.runtime.record_profile_work(
                ProfileMetric::MachineTotal,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                tstates_after.saturating_sub(tstates_before),
            );
        }
        match outcome {
            Err(error) => {
                self.accumulate_backend_frame_call();
                Err(SmsAudioSessionFrameError::RuntimeWithoutAudio(error))
            }
            Ok(SmsRuntimeSoftwareFramePolicyOutcome::StoppedBeforeBoundary {
                boundary,
                frame_index,
                scanline_index,
                collected_scanlines,
            }) => {
                self.accumulate_backend_frame_call();
                let (stop_reason, stop_at) = match *boundary {
                    sun_sms_runtime::SmsVdpBoundaryRunOutcome::StoppedBeforeBoundary { cpu }
                    | sun_sms_runtime::SmsVdpBoundaryRunOutcome::Dispatched { cpu, .. } => {
                        (cpu.stop_reason, cpu.end_time)
                    }
                };
                Ok(SmsAudioSessionFrameOutcome::StoppedBeforeBoundary {
                    frame_index,
                    scanline_index,
                    collected_scanlines,
                    buffered_psg_samples: 0,
                    stop_reason,
                    stop_at,
                    audio: self.counters,
                    sink: self.sink.stats(),
                })
            }
            Ok(SmsRuntimeSoftwareFramePolicyOutcome::FrameComplete { frame }) => {
                self.finish_profiled_frame();
                Ok(SmsAudioSessionFrameOutcome::FrameComplete {
                    frame,
                    audio: self.counters,
                    sink: self.sink.stats(),
                })
            }
        }
    }

    /// Convert and submit staged frame samples in bounded blocks after frame
    /// completion. A failed DSP block remains pending for a later retry without
    /// advancing the runtime.
    fn finish_pending_frame_audio(&mut self) -> Result<(), SmsAudioSessionError> {
        if self.pending_samples > 0 {
            let completed = self.pending_samples;
            self.retry_pending_audio()?;
            self.frame_audio_offset = self.frame_audio_offset.saturating_add(completed);
        }

        while self.frame_audio_offset < self.frame_capture.len() {
            let count =
                (self.frame_capture.len() - self.frame_audio_offset).min(self.capture.len());
            let source =
                &self.frame_capture[self.frame_audio_offset..self.frame_audio_offset + count];
            self.capture[..count].copy_from_slice(source);
            self.pending_samples = count;
            self.retry_pending_audio()?;
            self.frame_audio_offset = self.frame_audio_offset.saturating_add(count);
        }

        self.frame_capture.clear();
        self.frame_audio_offset = 0;
        self.frame_capture_counted = false;
        Ok(())
    }

    fn accumulate_backend_frame_call(&mut self) {
        if let Some(started) = self.backend_frame_call_started.take() {
            let elapsed_ns = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
            self.backend_frame_active_ns = self.backend_frame_active_ns.saturating_add(elapsed_ns);
        }
    }

    fn finish_profiled_frame(&mut self) {
        self.accumulate_backend_frame_call();
        let Some(tstates_start) = self.backend_frame_tstates_start.take() else {
            return;
        };
        let integrated_ns = self.backend_frame_active_ns;
        let backend_ns = integrated_ns.saturating_sub(self.backend_frame_host_submit_ns);
        let tstates = self
            .runtime
            .machine_performance_counters()
            .z80_tstates_completed
            .saturating_sub(tstates_start);
        self.runtime
            .record_profile_work(ProfileMetric::BackendFrame, backend_ns, tstates);
        self.runtime.record_profile_work(
            ProfileMetric::IntegratedMachineFrame,
            integrated_ns,
            tstates,
        );
        self.last_backend_frame_time_ns = Some(backend_ns);
        self.last_integrated_frame_time_ns = Some(integrated_ns);
        self.backend_frame_active_ns = 0;
        self.backend_frame_host_submit_ns = 0;
    }

    /// Retry a pending capture block after a transactional DSP failure.
    ///
    /// This does not advance CHRONOS. A successful DSP conversion consumes the
    /// capture block exactly once; host queue drops are recorded and never retried.
    pub fn retry_pending_audio(&mut self) -> Result<(), SmsAudioSessionError> {
        if self.pending_samples == 0 {
            return Ok(());
        }
        if self.stopped {
            return Err(SmsAudioSessionError::Stopped);
        }

        let samples = &self.capture[..self.pending_samples];
        let mut next_ticks = self.last_capture_ticks;
        for (index, sample) in samples.iter().enumerate() {
            let current = sample.at.ticks();
            if let Some(previous) = next_ticks
                && current <= previous
            {
                let error = SmsAudioSessionError::NonMonotonicTimestamp {
                    index,
                    previous_ticks: previous,
                    current_ticks: current,
                };
                self.last_audio_error = Some(error.to_string());
                return Err(error);
            }
            next_ticks = Some(current);
            self.digital_scratch[index] = sample.output;
            self.fm_scratch[index] = sample.fm_output;
            self.fm_control_scratch[index] = if self.fm_force_output {
                sample.fm_audio_control | 0x03
            } else {
                sample.fm_audio_control
            };
        }

        let has_fm = self.runtime.ym2413_enabled()
            || self.fm_scratch[..self.pending_samples]
                .iter()
                .any(Option::is_some);
        let dsp_started = self.runtime.profile_enabled().then(Instant::now);
        let pipeline = self
            .pipeline
            .as_mut()
            .expect("audio-enabled sessions own a DSP pipeline");
        let pipeline_result = if has_fm {
            pipeline.process_into_with_fm(
                &self.digital_scratch[..self.pending_samples],
                &self.fm_scratch[..self.pending_samples],
                &self.fm_control_scratch[..self.pending_samples],
                self.fm_gain,
                &mut self.pcm_scratch,
            )
        } else {
            pipeline.process_into(
                &self.digital_scratch[..self.pending_samples],
                &mut self.pcm_scratch,
            )
        };
        if let Some(started) = dsp_started {
            self.runtime.record_profile_work(
                ProfileMetric::AudioDsp,
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX),
                self.pending_samples as u64,
            );
        }
        let report = match pipeline_result {
            Ok(report) => report,
            Err(error) => {
                self.last_audio_error = Some(error.to_string());
                return Err(SmsAudioSessionError::Pcm(error));
            }
        };

        self.last_capture_ticks = next_ticks;
        self.counters.psg_samples_consumed = self
            .counters
            .psg_samples_consumed
            .saturating_add(report.input_frames as u64);
        self.counters.pcm_frames_produced = self
            .counters
            .pcm_frames_produced
            .saturating_add(report.output_frames as u64);
        self.pending_samples = 0;

        let host_started = self.runtime.profile_enabled().then(Instant::now);
        let submit_result = self
            .sink
            .try_submit(&self.pcm_scratch[..report.output_frames]);
        if let Some(started) = host_started {
            let host_elapsed_ns = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
            if self.backend_frame_tstates_start.is_some() {
                self.backend_frame_host_submit_ns = self
                    .backend_frame_host_submit_ns
                    .saturating_add(host_elapsed_ns);
            }
            self.runtime.record_profile_work(
                ProfileMetric::AudioHostPipeline,
                host_elapsed_ns,
                report.output_frames as u64,
            );
        }
        match submit_result {
            Ok(write) => {
                self.counters.pcm_frames_delivered = self
                    .counters
                    .pcm_frames_delivered
                    .saturating_add(write.accepted_frames as u64);
                self.counters.pcm_frames_dropped = self
                    .counters
                    .pcm_frames_dropped
                    .saturating_add(write.dropped_frames as u64);
                self.last_audio_error = None;
            }
            Err(error) => {
                self.counters.pcm_frames_dropped = self
                    .counters
                    .pcm_frames_dropped
                    .saturating_add(report.output_frames as u64);
                self.last_audio_error = Some(error.to_string());
            }
        }
        Ok(())
    }

    /// Set host-only output volume; returns false if the value is invalid.
    pub fn set_master_volume(&mut self, volume: f32) -> bool {
        self.sink.set_master_volume(volume)
    }

    /// Mute host output without changing PSG, DSP, or CHRONOS state.
    pub fn set_muted(&mut self, muted: bool) {
        self.sink.set_muted(muted);
    }

    /// Negotiated rational output sample rate, when audio processing is enabled.
    pub fn output_rate(&self) -> Option<RationalRate> {
        self.pipeline.as_ref().map(PsgPcmPipeline::output_rate)
    }

    /// Update the host-side PSG transfer curve/channel mask live without altering
    /// PSG chip state, resampler phase, or CHRONOS.
    pub fn set_transfer(&mut self, transfer: PsgOutputTransfer) {
        if let Some(pipeline) = &mut self.pipeline {
            pipeline.set_transfer(transfer);
        }
    }

    /// Configure the virtual YM2413 FM device mode (`Off`, `Auto`, `On`).
    pub fn set_fm_mode(&mut self, mode: FmDeviceMode) {
        self.runtime.set_fm_mode(mode);
        self.fm_force_output = mode == FmDeviceMode::On;
    }

    pub const fn fm_mode(&self) -> FmDeviceMode {
        self.runtime.fm_mode()
    }

    /// Enable or disable the optional YM2413 FM Sound Unit on the active runtime.
    pub fn set_ym2413_enabled(&mut self, enabled: bool) {
        self.runtime.set_ym2413_enabled(enabled);
    }

    /// Return whether the optional YM2413 FM Sound Unit is attached.
    pub const fn ym2413_enabled(&self) -> bool {
        self.runtime.ym2413_enabled()
    }

    /// Force hybrid PSG+FM mixing even when `$F2` has not enabled FM output.
    pub fn set_fm_force_output(&mut self, force: bool) {
        self.fm_force_output = force;
    }

    /// Set the explicit linear FM mix gain (finite, non-negative).
    pub fn set_fm_gain(&mut self, gain: f32) -> bool {
        if !gain.is_finite() || gain < 0.0 {
            return false;
        }
        self.fm_gain = gain;
        true
    }

    /// Update the optional post-resample RC analog stage live without altering
    /// PSG chip state, resampler phase, or CHRONOS.
    pub fn set_analog_stage(
        &mut self,
        analog_stage: Option<AnalogStageConfig>,
    ) -> Result<(), PsgPcmPipelineError> {
        if let Some(pipeline) = &mut self.pipeline {
            pipeline.set_analog_stage(analog_stage)?;
        }
        Ok(())
    }

    /// Stop and join the host worker. Runtime state is not advanced.
    pub fn stop(&mut self) -> Result<(), String> {
        self.stopped = true;
        self.sink.stop().map_err(|error| {
            let message = error.to_string();
            self.last_audio_error = Some(message.clone());
            message
        })
    }

    /// Publish host controller state to the emulated SMS input ports.
    ///
    /// This changes only the machine's external input latch; it does not
    /// advance CHRONOS or alter the audio/video pipeline.
    pub fn set_controller_input(&mut self, input: sun_sms_runtime::SmsControllerInput) {
        self.runtime.set_controller_input(input);
    }

    pub fn set_light_phaser_input(&mut self, input: sun_sms_runtime::SmsLightPhaserInput) {
        self.runtime.set_light_phaser_input(input);
    }

    pub const fn sega_scope_eye(&self) -> sun_sms_runtime::SegaScopeEye {
        self.runtime.sega_scope_eye()
    }

    pub const fn is_sega_scope_active(&self) -> bool {
        self.runtime.is_sega_scope_active()
    }

    pub const fn light_phaser_h_counter_reads(&self) -> u64 {
        self.runtime.light_phaser_h_counter_reads()
    }

    /// Request the Master System's physical PAUSE-button behavior (Z80 NMI).
    ///
    /// This only latches the input at the current machine boundary. CHRONOS and
    /// audio/video advancement continue under the normal session run loop.
    pub fn request_console_pause(&mut self) {
        self.runtime.request_console_pause();
    }

    /// Borrow the unique runtime for read-only telemetry and frame-state inspection.
    ///
    /// This accessor does not transfer ownership, advance CHRONOS, or permit a
    /// second machine instance. Runtime advancement remains coordinated by the
    /// session owner.
    /// Set the host profiling mode. NORMAL keeps cheap counters and avoids host-clock reads.
    pub fn set_profile_mode(&mut self, mode: ProfileMode) {
        self.runtime.set_profile_mode(mode);
        self.backend_frame_call_started = None;
        self.backend_frame_active_ns = 0;
        self.backend_frame_tstates_start = None;
        self.backend_frame_host_submit_ns = 0;
        self.last_backend_frame_time_ns = None;
        self.last_integrated_frame_time_ns = None;
    }

    pub const fn profile_mode(&self) -> ProfileMode {
        self.runtime.profile_mode()
    }

    pub fn profile_snapshot(&self) -> ProfileSnapshot {
        self.runtime.profile_snapshot()
    }

    pub const fn profile_enabled(&self) -> bool {
        self.runtime.profile_enabled()
    }

    pub const fn last_backend_frame_time_ns(&self) -> Option<u64> {
        self.last_backend_frame_time_ns
    }

    pub const fn last_integrated_frame_time_ns(&self) -> Option<u64> {
        self.last_integrated_frame_time_ns
    }

    pub fn record_profile_work(&mut self, metric: ProfileMetric, elapsed_ns: u64, work_units: u64) {
        self.runtime
            .record_profile_work(metric, elapsed_ns, work_units);
    }

    pub const fn machine_performance_counters(&self) -> SmsMachinePerformanceCounters {
        self.runtime.machine_performance_counters()
    }

    pub fn has_pending_bus_transaction(&self) -> bool {
        self.runtime.has_pending_bus_transaction()
    }

    /// Read-only view of the 8 KiB SMS System RAM (`$C000-$DFFF`).
    pub const fn system_ram(&self) -> &[u8; 8192] {
        self.runtime.system_ram()
    }

    /// Capture a complete deterministic runtime snapshot (for Save State, Rewind, or Run-Ahead).
    pub fn snapshot(&self) -> Result<SmsRuntimeSnapshotV3, SmsRuntimeSnapshotError> {
        self.runtime.snapshot()
    }

    /// Restore a deterministic runtime snapshot and clear transient staged audio/frame buffers.
    pub fn restore_snapshot(
        &mut self,
        snapshot: &SmsRuntimeSnapshotV3,
    ) -> Result<(), SmsRuntimeSnapshotError> {
        self.runtime.restore_snapshot(snapshot)?;
        self.pending_samples = 0;
        self.frame_capture.clear();
        self.frame_audio_offset = 0;
        self.pending_frame = None;
        self.frame_capture_counted = false;
        self.frame_vertical_scroll_latch = None;
        self.last_capture_ticks = None;
        Ok(())
    }

    /// Advance one intermediate speculative Run-Ahead frame without audio or RGB8 composition.
    pub fn run_speculative_frame_skip_video_without_audio(
        &mut self,
    ) -> Result<bool, SmsRuntimeSoftwareFrameError> {
        self.runtime
            .run_speculative_frame_skip_video_without_audio()
    }

    /// Execute one speculative frame with `AudioProcessingMode::Disabled` (ADR-0014)
    /// for Run-Ahead latency reduction. Callers must snapshot before and restore after.
    pub fn run_speculative_frame_without_audio(
        &mut self,
    ) -> Result<Option<SmsRuntimeCompletedFrame>, SmsRuntimeSoftwareFrameError> {
        let scroll = self
            .runtime
            .machine()
            .vdp()
            .register(9)
            .expect("SMS VDP register 9 is part of the fixed register file");
        match self
            .runtime
            .run_software_modeled_frame_with_audio_policy_and_software_wait(
                scroll,
                sun_audio_policy::AudioProcessingMode::Disabled,
            )? {
            SmsRuntimeSoftwareFramePolicyOutcome::FrameComplete { frame } => Ok(Some(frame)),
            SmsRuntimeSoftwareFramePolicyOutcome::StoppedBeforeBoundary { .. } => Ok(None),
        }
    }

    pub const fn runtime_performance_counters(&self) -> SmsRuntimePerformanceCounters {
        self.runtime.performance_counters()
    }

    /// Return a completed video frame's scanline allocation to the runtime.
    ///
    /// Recycling is accepted only after the audio session has released its
    /// pending completed frame. This operation is host-side storage ownership
    /// transfer and does not advance CHRONOS or touch PSG/DSP state.
    pub fn recycle_completed_frame(
        &mut self,
        frame: SmsRuntimeFrame,
    ) -> Result<(), SmsRuntimeFrame> {
        if self.pending_frame.is_some() {
            return Err(frame);
        }
        self.runtime.recycle_completed_frame(frame)
    }

    pub const fn runtime(&self) -> &SmsRuntime {
        &self.runtime
    }

    pub const fn current_time(&self) -> MachineTime {
        self.runtime.current_time()
    }

    pub const fn counters(&self) -> SmsAudioCounters {
        self.counters
    }

    /// Whether this session performs emulated audio and downstream processing.
    pub const fn is_audio_enabled(&self) -> bool {
        self.audio_enabled
    }

    /// Whether this session has entered its terminal stopped state.
    pub const fn is_stopped(&self) -> bool {
        self.stopped
    }

    pub fn sink_stats(&self) -> PcmSinkStats {
        self.sink.stats()
    }

    pub fn last_audio_error(&self) -> Option<&str> {
        self.last_audio_error.as_deref()
    }

    pub const fn pending_capture_samples(&self) -> usize {
        self.pending_samples
    }

    /// Number of PSG samples staged for the current incomplete frame.
    /// These samples have not entered the DSP pipeline or PCM sink.
    pub fn staged_frame_psg_samples(&self) -> usize {
        self.frame_capture.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sun_bus_core::WaitSource;
    use sun_chronos_coordinator::TemporalIdentity;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{DeviceIdentity, DeviceRevision};
    use sun_sms_memory::{MemoryControl, SYSTEM_RAM_BYTES};
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_runtime::{
        DeviceModelIdentity, SMS1_NTSC_JAPAN, SmsCartridgeMapping, SmsMachineContextAuthority,
        SmsRuntimeMedia, SmsRuntimeSessionConfig, SmsVdpRasterCursor, SpriteLimitMode,
    };
    use sun_sms_vdp::{CRAM_BYTES, REGISTER_COUNT, SmsVdpInitialState, VRAM_BYTES, VdpPartNumber};
    use sun_z80_core::{Z80ArchitecturalState, Z80Registers};

    #[derive(Default)]
    struct FakeSink {
        samples: Vec<f32>,
        max_accept: usize,
        status: PcmSinkStatus,
        underrun_frames: u64,
        stopped: bool,
    }

    impl FakeSink {
        fn new(max_accept: usize) -> Self {
            Self {
                max_accept,
                status: PcmSinkStatus::Running,
                ..Self::default()
            }
        }
    }

    impl PcmSink for FakeSink {
        type Error = &'static str;

        fn output_rate(&self) -> RationalRate {
            RationalRate::new(1, 1).unwrap()
        }

        fn try_submit(&mut self, samples: &[f32]) -> Result<PcmWriteReport, Self::Error> {
            if self.status != PcmSinkStatus::Running {
                return Err("sink stopped");
            }
            let accepted = samples.len().min(self.max_accept);
            self.samples.extend_from_slice(&samples[..accepted]);
            Ok(PcmWriteReport {
                accepted_frames: accepted,
                dropped_frames: samples.len() - accepted,
            })
        }

        fn stats(&self) -> PcmSinkStats {
            PcmSinkStats {
                status: self.status,
                underrun_frames: self.underrun_frames,
                ..PcmSinkStats::default()
            }
        }

        fn set_master_volume(&mut self, volume: f32) -> bool {
            volume.is_finite() && (0.0..=1.0).contains(&volume)
        }

        fn set_muted(&mut self, _muted: bool) {}

        fn stop(&mut self) -> Result<(), Self::Error> {
            self.stopped = true;
            self.status = PcmSinkStatus::Stopped;
            Ok(())
        }
    }

    fn make_runtime(owner: u64, start_time: MachineTime, divider_phase: u8) -> SmsRuntime {
        make_runtime_with_vdp_registers(owner, start_time, divider_phase, [0; REGISTER_COUNT], 0)
    }

    fn make_runtime_with_vdp_registers(
        owner: u64,
        start_time: MachineTime,
        divider_phase: u8,
        vdp_registers: [u8; REGISTER_COUNT],
        line_counter: u8,
    ) -> SmsRuntime {
        make_runtime_with_vdp_registers_and_rom(
            owner,
            start_time,
            divider_phase,
            vdp_registers,
            line_counter,
            vec![0; 0x4000],
        )
    }

    fn make_runtime_with_vdp_registers_and_rom(
        owner: u64,
        start_time: MachineTime,
        divider_phase: u8,
        vdp_registers: [u8; REGISTER_COUNT],
        line_counter: u8,
        rom: Vec<u8>,
    ) -> SmsRuntime {
        let profile = SMS1_NTSC_JAPAN;
        let mut authority = SmsMachineContextAuthority::new(owner).unwrap();
        let model = DeviceModelIdentity::new(
            profile.id(),
            profile.revision(),
            profile.contract_revision(),
        )
        .unwrap();
        let hardware =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap();
        let context = authority
            .next_context(profile.profile_identity().unwrap(), model, hardware)
            .unwrap();
        let raster_cursor = SmsVdpRasterCursor::new(
            TemporalIdentity {
                owner,
                id: 1,
                generation: 1,
            },
            profile.video_region(),
            profile.display_height(),
            0,
            0,
        )
        .unwrap();
        let media = SmsRuntimeMedia::from_bytes("synthetic-audio.sms", rom).unwrap();
        let config = SmsRuntimeSessionConfig {
            machine_context: context,
            clock_domain: ClockDomain::new(ClockRatio::new(1, 3).unwrap(), start_time),
            z80_registers: Z80Registers::default(),
            z80_architectural_state: Z80ArchitecturalState::default(),
            cartridge_mapping: SmsCartridgeMapping::Linear,
            memory_control: MemoryControl::from_port_value(0xAB),
            initial_system_ram: [0; SYSTEM_RAM_BYTES],
            vdp_initial_state: SmsVdpInitialState {
                part_number: VdpPartNumber::Sms3155124,
                registers: vdp_registers,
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
                line_counter,
            },
            psg_initial_state: SmsPsgSnapshotV1 {
                tone_periods: [0x03ff; 3],
                attenuation: [0; 4],
                noise_control: 0,
                latched_register: 0,
                input_divider_phase: divider_phase,
                tone_counters: [0x03ff; 3],
                tone_outputs: [true; 3],
                noise_counter: 1,
                noise_counter_output: false,
                lfsr: 0x8000,
                noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
                tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
                noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
                tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
            },
            raster_cursor,
            sprite_limit_mode: SpriteLimitMode::HardwareLimit,
        };
        SmsRuntime::from_media_with_explicit_state(media, config).unwrap()
    }

    fn make_session(
        owner: u64,
        capture_capacity: usize,
        sink_capacity: usize,
    ) -> SmsAudioSession<FakeSink, 1, 1> {
        let runtime = make_runtime(owner, MachineTime::ZERO, 0);
        let sink = FakeSink::new(sink_capacity);
        let config = SmsAudioSessionConfig {
            source_rate: RationalRate::new(1, 1).unwrap(),
            coefficients: [[1.0; 1]; 1],
            transfer: PsgOutputTransfer::ares_v148_master_system(),
            analog_stage: None,
            capture_capacity,
            pcm_capacity: capture_capacity,
        };
        SmsAudioSession::new(runtime, sink, config).unwrap()
    }

    #[test]
    fn disabled_session_runs_cpu_and_raster_without_allocating_or_processing_audio() {
        let mut runtime = make_runtime(991, MachineTime::ZERO, 0);
        runtime.enable_software_modeled_raster().unwrap();
        let sink = FakeSink::new(usize::MAX);
        let mut session = SmsAudioSession::<_, 1, 1>::new_without_audio(runtime, sink);

        assert!(!session.is_audio_enabled());
        assert!(session.pipeline.is_none());
        assert!(session.capture.is_empty());
        assert_eq!(session.capture.capacity(), 0);
        assert!(session.digital_scratch.is_empty());
        assert_eq!(session.digital_scratch.capacity(), 0);
        assert!(session.pcm_scratch.is_empty());
        assert_eq!(session.pcm_scratch.capacity(), 0);
        assert!(session.frame_capture.is_empty());
        assert_eq!(session.frame_capture.capacity(), 0);

        let outcome = session.run_software_modeled_frame_with_software_wait_latched_scroll();
        assert!(matches!(
            outcome,
            Ok(SmsAudioSessionFrameOutcome::FrameComplete { .. })
        ));
        assert!(session.runtime.machine().current_time() > MachineTime::ZERO);
        let machine = session.runtime.machine_performance_counters();
        assert!(machine.z80_tstates_completed > 0);
        assert_eq!(machine.psg_input_clocks_advanced, 0);
        assert_eq!(session.counters, SmsAudioCounters::default());
        assert_eq!(session.capture.len(), 0);
        assert_eq!(session.frame_capture.len(), 0);
        assert!(session.sink.samples.is_empty());
    }

    #[test]
    fn disabling_audio_preserves_frame_chronos_and_cpu_progress() {
        let mut enabled = make_frame_session(992, MachineTime::ZERO, 0);

        let mut vdp_registers = [0; REGISTER_COUNT];
        vdp_registers[0] = 0x16;
        vdp_registers[1] = 0x00;
        vdp_registers[10] = 0xFF;
        let mut runtime = make_runtime_with_vdp_registers(
            993,
            MachineTime::ZERO,
            0,
            vdp_registers,
            vdp_registers[10],
        );
        runtime.enable_software_modeled_raster().unwrap();
        let mut disabled =
            SmsAudioSession::<_, 1, 1>::new_without_audio(runtime, FakeSink::new(usize::MAX));

        let enabled_frame = match enabled
            .run_software_modeled_frame_with_software_wait_latched_scroll()
            .unwrap()
        {
            SmsAudioSessionFrameOutcome::FrameComplete { frame, .. } => frame,
            _ => panic!("enabled audio session did not complete a frame"),
        };
        let disabled_frame = match disabled
            .run_software_modeled_frame_with_software_wait_latched_scroll()
            .unwrap()
        {
            SmsAudioSessionFrameOutcome::FrameComplete { frame, .. } => frame,
            _ => panic!("disabled audio session did not complete a frame"),
        };

        assert_eq!(enabled_frame, disabled_frame);
        assert_eq!(
            enabled.runtime.machine().current_time(),
            disabled.runtime.machine().current_time()
        );
        let enabled_machine = enabled.runtime.machine_performance_counters();
        let disabled_machine = disabled.runtime.machine_performance_counters();
        assert_eq!(
            enabled_machine.z80_tstates_completed,
            disabled_machine.z80_tstates_completed
        );
        assert!(enabled_machine.psg_input_clocks_advanced > 0);
        assert_eq!(disabled_machine.psg_input_clocks_advanced, 0);
        assert_eq!(disabled.counters, SmsAudioCounters::default());
        assert!(disabled.sink.samples.is_empty());
    }

    #[test]
    fn completed_frame_recycling_through_audio_session_reuses_scanline_allocation() {
        let mut session = make_frame_session(994, MachineTime::ZERO, 0);
        let first = match session
            .run_software_modeled_frame_with_software_wait_latched_scroll()
            .unwrap()
        {
            SmsAudioSessionFrameOutcome::FrameComplete { frame, .. } => frame,
            _ => panic!("first frame did not complete"),
        };
        let first = match first {
            SmsRuntimeCompletedFrame::Mode4(frame) => frame,
            SmsRuntimeCompletedFrame::Unconfigured { .. } => {
                panic!("synthetic test frame must be Mode 4")
            }
        };
        let allocation = first.scanlines().as_ptr();

        session
            .recycle_completed_frame(first)
            .expect("completed frame allocation should return to the idle assembler");

        let second = match session
            .run_software_modeled_frame_with_software_wait_latched_scroll()
            .unwrap()
        {
            SmsAudioSessionFrameOutcome::FrameComplete { frame, .. } => frame,
            _ => panic!("second frame did not complete"),
        };
        let second = match second {
            SmsRuntimeCompletedFrame::Mode4(frame) => frame,
            SmsRuntimeCompletedFrame::Unconfigured { .. } => {
                panic!("synthetic test frame must be Mode 4")
            }
        };
        assert_eq!(second.scanlines().as_ptr(), allocation);
    }

    fn make_frame_session(
        owner: u64,
        start_time: MachineTime,
        divider_phase: u8,
    ) -> SmsAudioSession<FakeSink, 1, 1> {
        let mut vdp_registers = [0; REGISTER_COUNT];
        // Match software_raster_tests: R0 selects Mode 4 with M3 set, and R1
        // enables the 192-line display. R0 bit 4 also enables IE1, so preload
        // R10 and the initial line counter to 0xFF: no line interrupt is raised
        // during this synthetic frame's 192 active scanlines.
        // These tests intentionally render the complete active raster before
        // publishing any frame audio.
        vdp_registers[0] = 0x16;
        vdp_registers[1] = 0x00;
        vdp_registers[10] = 0xFF;
        assert_eq!(vdp_registers[10], 0xFF);
        let mut runtime = make_runtime_with_vdp_registers(
            owner,
            start_time,
            divider_phase,
            vdp_registers,
            vdp_registers[10],
        );
        runtime.enable_software_modeled_raster().unwrap();
        let sink = FakeSink::new(usize::MAX);
        let config = SmsAudioSessionConfig {
            source_rate: RationalRate::new(1, 1).unwrap(),
            coefficients: [[1.0; 1]; 1],
            transfer: PsgOutputTransfer::ares_v148_master_system(),
            analog_stage: None,
            capture_capacity: 32,
            pcm_capacity: 32,
        };
        SmsAudioSession::new(runtime, sink, config).unwrap()
    }

    fn make_frame_session_with_rom_and_vscroll(
        owner: u64,
        rom: Vec<u8>,
        vertical_scroll: u8,
    ) -> SmsAudioSession<FakeSink, 1, 1> {
        let mut vdp_registers = [0; REGISTER_COUNT];
        vdp_registers[0] = 0x16;
        vdp_registers[1] = 0x00;
        vdp_registers[9] = vertical_scroll;
        vdp_registers[10] = 0xFF;
        let mut runtime = make_runtime_with_vdp_registers_and_rom(
            owner,
            MachineTime::ZERO,
            0,
            vdp_registers,
            vdp_registers[10],
            rom,
        );
        runtime.enable_software_modeled_raster().unwrap();
        let sink = FakeSink::new(usize::MAX);
        let config = SmsAudioSessionConfig {
            source_rate: RationalRate::new(1, 1).unwrap(),
            coefficients: [[1.0; 1]; 1],
            transfer: PsgOutputTransfer::ares_v148_master_system(),
            analog_stage: None,
            capture_capacity: 32,
            pcm_capacity: 32,
        };
        SmsAudioSession::new(runtime, sink, config).unwrap()
    }

    fn run(session: &mut SmsAudioSession<FakeSink, 1, 1>, tstates: u64) -> SmsAudioSessionReport {
        session
            .run_until(
                AdvanceConstraints::new(MachineTime::from_ticks(10_000)),
                tstates,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap()
    }

    #[test]
    fn console_pause_latches_one_nmi_edge_without_advancing_chronos() {
        let mut session = make_frame_session(719, MachineTime::ZERO, 0);
        let before = session.current_time();

        session.request_console_pause();

        let lines = session
            .runtime()
            .machine()
            .bridge()
            .cpu()
            .architectural_state()
            .interrupt_lines;
        assert!(lines.nmi_edge_pending);
        assert!(!lines.nmi_level);
        assert_eq!(session.current_time(), before);
    }

    #[test]
    fn software_frame_latches_vdp_r9_and_retains_it_when_execution_blocks() {
        let mut session = make_frame_session_with_rom_and_vscroll(20_101, vec![0xDB, 0xBF], 0x35);

        let outcome = session.run_software_modeled_frame_with_software_wait_latched_scroll();
        assert!(matches!(
            outcome,
            Ok(SmsAudioSessionFrameOutcome::StoppedBeforeBoundary { .. })
        ));
        assert_eq!(session.frame_vertical_scroll_latch, Some(0x35));

        // The failed IN A,($BF) is deliberately unresolved. Retrying the same
        // partial frame must retain its original R9 latch rather than resampling.
        let outcome = session.run_software_modeled_frame_with_software_wait_latched_scroll();
        assert!(matches!(
            outcome,
            Ok(SmsAudioSessionFrameOutcome::StoppedBeforeBoundary { .. })
        ));
        assert_eq!(session.frame_vertical_scroll_latch, Some(0x35));
    }

    #[test]
    fn unified_frame_capture_processes_audio_only_after_complete_raster() {
        let mut session = make_frame_session(720, MachineTime::ZERO, 0);
        session.set_profile_mode(ProfileMode::Profile);
        let outcome = session
            .run_software_modeled_frame_with_audio(0, |_| {
                Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                })
            })
            .unwrap();

        let SmsAudioSessionFrameOutcome::FrameComplete {
            frame: SmsRuntimeCompletedFrame::Mode4(frame),
            audio,
            ..
        } = outcome
        else {
            panic!("expected one complete Mode 4 software-modeled frame");
        };
        assert_eq!(frame.scanlines().len(), 192);
        assert_eq!(frame.frame_index(), 0);
        assert_eq!(
            session.runtime().raster_cursor().unwrap().next_position(),
            (1, 0)
        );
        assert_eq!(session.current_time(), MachineTime::from_ticks(261 * 684));
        assert_eq!(session.current_time().ticks() / 684 + 1, 262);
        assert_eq!(session.staged_frame_psg_samples(), 0);
        assert_eq!(session.frame_audio_offset, 0);
        assert!(!session.frame_capture_counted);
        assert!(session.pending_frame.is_none());
        assert_eq!(audio.psg_samples_captured, 3_719);
        assert_eq!(audio.psg_samples_consumed, 3_719);
        assert_eq!(
            audio.pcm_frames_produced,
            audio.pcm_frames_delivered + audio.pcm_frames_dropped
        );
        assert_eq!(
            session.sink.samples.len(),
            audio.pcm_frames_delivered as usize
        );
        assert!(audio.pcm_frames_delivered > 0);
        let profile = session.profile_snapshot();
        assert!(profile.metric(ProfileMetric::MachineTotal).samples > 0);
        assert!(profile.metric(ProfileMetric::AudioDsp).samples > 0);
        assert!(profile.metric(ProfileMetric::AudioHostPipeline).samples > 0);
        assert_eq!(profile.metric(ProfileMetric::BackendFrame).samples, 1);
        assert_eq!(
            profile
                .metric(ProfileMetric::IntegratedMachineFrame)
                .samples,
            1
        );
        let backend_frame_ns = session
            .last_backend_frame_time_ns()
            .expect("profiled backend frame");
        let integrated_frame_ns = session
            .last_integrated_frame_time_ns()
            .expect("profiled integrated frame");
        assert!(backend_frame_ns <= integrated_frame_ns);
        assert_eq!(
            profile.metric(ProfileMetric::MachineTotal).work_units,
            session.machine_performance_counters().z80_tstates_completed
        );
        assert_eq!(session.runtime_performance_counters().frames_completed, 1);
        assert_eq!(session.pending_capture_samples(), 0);
        assert!(session.frame_capture.is_empty());
    }

    #[test]
    fn mid_frame_runtime_error_preserves_staged_samples_without_publishing_audio_or_frame() {
        let start_time = MachineTime::from_ticks(u128::MAX - (80 * 684 + 100));
        let mut session = make_frame_session(721, start_time, 15);
        let result = session.run_software_modeled_frame_with_audio(0, |_| {
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        });

        let (raster_error, samples_written) = match result {
            Err(SmsAudioSessionFrameError::Runtime(
                SmsRuntimeSoftwareFrameCaptureError::Boundary(
                    sun_sms_runtime::SmsVdpBoundaryCaptureRunError::Raster {
                        error,
                        samples_written,
                    },
                ),
            )) => (error, samples_written),
            Err(error) => {
                panic!("expected SoftwareRasterTimeOverflow at raster line 80; got {error:?}")
            }
            Ok(_) => panic!("expected a mid-frame raster overflow, but the frame completed"),
        };
        assert_eq!(
            raster_error,
            sun_sms_runtime::VdpRasterDispatchError::SoftwareRasterTimeOverflow
        );
        assert!(
            samples_written > 0,
            "the failing line must have captured PSG edges"
        );
        assert_eq!(
            session.runtime().raster_cursor().unwrap().next_position(),
            (0, 80)
        );
        assert!(session.sink.samples.is_empty());
        assert_eq!(session.counters().psg_samples_captured, 0);
        assert_eq!(session.counters().psg_samples_consumed, 0);
        assert_eq!(session.counters().pcm_frames_produced, 0);
        assert_eq!(session.counters().pcm_frames_delivered, 0);
        assert_eq!(session.counters().pcm_frames_dropped, 0);
        assert_eq!(session.pending_capture_samples(), 0);
        assert!(session.staged_frame_psg_samples() > 0);
        assert_eq!(session.frame_audio_offset, 0);
        assert!(!session.frame_capture_counted);
        assert!(session.pending_frame.is_none());
    }

    #[test]
    fn capture_buffer_full_is_drained_and_resumed_without_sample_loss() {
        let mut session = make_session(701, 1, usize::MAX);
        run(&mut session, 128);
        let counters = session.counters();
        assert!(counters.psg_samples_captured > 1);
        assert_eq!(counters.psg_samples_captured, counters.psg_samples_consumed);
        assert_eq!(
            counters.pcm_frames_produced,
            counters.pcm_frames_delivered + counters.pcm_frames_dropped
        );
        assert_eq!(session.pending_capture_samples(), 0);
    }

    #[test]
    fn full_host_queue_drops_pcm_without_blocking_runtime_time() {
        let mut session = make_session(702, 1, 0);
        run(&mut session, 128);
        assert!(session.counters().psg_samples_captured > 0);
        assert!(session.counters().pcm_frames_dropped > 0);
        assert!(session.current_time() > MachineTime::ZERO);
    }

    #[test]
    fn block_partitioning_preserves_pcm_sequence() {
        let mut continuous = make_session(703, 2, usize::MAX);
        let mut partitioned = make_session(704, 2, usize::MAX);
        run(&mut continuous, 128);
        run(&mut partitioned, 64);
        run(&mut partitioned, 64);
        assert_eq!(continuous.sink.samples, partitioned.sink.samples);
        assert_eq!(
            continuous.counters().psg_samples_captured,
            partitioned.counters().psg_samples_captured
        );
        assert!(continuous.sink.samples.iter().any(|sample| *sample != 0.0));
    }

    #[test]
    fn partial_machine_error_drains_committed_capture_exactly_once() {
        let runtime = make_runtime(706, MachineTime::from_ticks(u128::MAX - 4), 15);
        let sink = FakeSink::new(usize::MAX);
        let config = SmsAudioSessionConfig {
            source_rate: RationalRate::new(1, 1).unwrap(),
            coefficients: [[1.0; 1]; 1],
            transfer: PsgOutputTransfer::ares_v148_master_system(),
            analog_stage: None,
            capture_capacity: 8,
            pcm_capacity: 8,
        };
        let mut session = SmsAudioSession::new(runtime, sink, config).unwrap();
        let result = session.run_until(
            AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
            128,
            |_| {
                Some(WaitSampleInput {
                    source: WaitSource::Fixture,
                    asserted: false,
                })
            },
        );
        let Err(SmsAudioSessionError::Machine(machine_error)) = result else {
            panic!("expected the runtime clock overflow after committed PSG captures");
        };
        assert!(machine_error.samples_written > 0);
        assert_eq!(
            session.counters().psg_samples_captured,
            machine_error.samples_written as u64
        );
        assert_eq!(
            session.counters().psg_samples_consumed,
            machine_error.samples_written as u64
        );
        assert_eq!(
            session.sink.samples.len(),
            session.counters().pcm_frames_delivered as usize
        );
        let delivered = session.sink.samples.clone();
        session.retry_pending_audio().unwrap();
        assert_eq!(session.sink.samples, delivered);
        assert_eq!(session.pending_capture_samples(), 0);
    }

    #[test]
    fn failed_host_sink_is_telemetry_and_does_not_stop_runtime() {
        let mut session = make_session(707, 2, usize::MAX);
        session.sink.status = PcmSinkStatus::Failed;
        let report = run(&mut session, 64);
        assert!(report.run.tstates_completed > 0);
        assert!(report.audio.pcm_frames_produced > 0);
        assert_eq!(report.audio.pcm_frames_delivered, 0);
        assert_eq!(
            report.audio.pcm_frames_dropped,
            report.audio.pcm_frames_produced
        );
        assert_eq!(report.sink.status, PcmSinkStatus::Failed);
        assert!(session.last_audio_error().is_some());
    }

    #[test]
    fn underrun_telemetry_and_worker_shutdown_are_exposed() {
        let mut session = make_session(705, 2, usize::MAX);
        session.sink.underrun_frames = 17;
        run(&mut session, 64);
        assert_eq!(session.sink_stats().underrun_frames, 17);
        let stopped_at = session.current_time();
        session.stop().unwrap();
        assert!(session.is_stopped());
        assert!(session.sink.stopped);
        assert_eq!(session.sink_stats().status, PcmSinkStatus::Stopped);
        let result = session.run_until(
            AdvanceConstraints::new(MachineTime::from_ticks(10_000)),
            64,
            |_| None,
        );
        assert_eq!(result, Err(SmsAudioSessionError::Stopped));
        assert_eq!(session.current_time(), stopped_at);
    }

    #[test]
    fn two_frame_headless_z80_transitions_from_zeroed_vdp_registers_to_mode4_and_publishes_audio() {
        // Real Z80 program starting with registers = [0; REGISTER_COUNT]:
        //   0000: LD B, 0x30; NOP; DJNZ -3       (delay outside Mode 4)
        //   0005: R#0 <- 0x04                    (M4=1, M2=0)
        //   000D: R#1 <- 0x00                    (keep display blank during unresolved mode)
        //   0015: LD B, 0x28; DJNZ -2            (observe Mode4M3ClearUnresolved)
        //   0019: R#0 <- 0x06                    (select admitted Mode 4 combination)
        //   0021: R#1 <- 0x40                    (enable display only after Mode 4 is selected)
        //   0029: CRAM[0] <- 0x3F                (white backdrop)
        //   0035: VRAM[0] <- 0xA5
        //   0041: VRAM[0] read address
        //   0049: IN A,(0xBE)
        //   004B: JR -2
        let mut rom = vec![0u8; 0x8000];
        rom[..0x4D].copy_from_slice(&[
            0x06, 0x30, 0x00, 0x10, 0xFD, 0x3E, 0x04, 0xD3, 0xBF, 0x3E, 0x80, 0xD3, 0xBF, 0x3E,
            0x00, 0xD3, 0xBF, 0x3E, 0x81, 0xD3, 0xBF, 0x06, 0x28, 0x10, 0xFE, 0x3E, 0x06, 0xD3,
            0xBF, 0x3E, 0x80, 0xD3, 0xBF, 0x3E, 0x40, 0xD3, 0xBF, 0x3E, 0x81, 0xD3, 0xBF, 0x3E,
            0x00, 0xD3, 0xBF, 0x3E, 0xC0, 0xD3, 0xBF, 0x3E, 0x3F, 0xD3, 0xBE, 0x3E, 0x00, 0xD3,
            0xBF, 0x3E, 0x40, 0xD3, 0xBF, 0x3E, 0xA5, 0xD3, 0xBE, 0x3E, 0x00, 0xD3, 0xBF, 0x3E,
            0x00, 0xD3, 0xBF, 0xDB, 0xBE, 0x18, 0xFE,
        ]);

        let build = |owner: u64| {
            let media = SmsRuntimeMedia::from_bytes("two-frame-boot.sms", rom.clone()).unwrap();
            let runtime =
                SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, owner).unwrap();
            assert_eq!(
                runtime.machine().vdp().snapshot().registers,
                [0; REGISTER_COUNT]
            );
            let sink = FakeSink::new(usize::MAX);
            let config = SmsAudioSessionConfig {
                source_rate: RationalRate::new(1, 1).unwrap(),
                coefficients: [[1.0; 1]; 1],
                transfer: PsgOutputTransfer::ares_v148_master_system(),
                analog_stage: None,
                capture_capacity: 32,
                pcm_capacity: 32,
            };
            SmsAudioSession::new(runtime, sink, config).unwrap()
        };

        let mut session_a = build(801);
        let mut session_b = build(802);

        let wait_ok = |_| {
            Some(WaitSampleInput {
                source: WaitSource::Fixture,
                asserted: false,
            })
        };

        // Frame 0: finishes cleanly as Unconfigured, publishes PSG audio, resets assembler.
        let frame0_a = session_a
            .run_software_modeled_frame_with_audio(0, wait_ok)
            .unwrap();
        let frame0_b = session_b
            .run_software_modeled_frame_with_audio(0, wait_ok)
            .unwrap();

        let (unconfigured_lines, mode4_lines, total_lines, audio0) = match frame0_a {
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame:
                    SmsRuntimeCompletedFrame::Unconfigured {
                        frame_index,
                        unconfigured_lines,
                        mode4_lines,
                        total_lines,
                    },
                audio,
                ..
            } => {
                assert_eq!(frame_index, 0);
                (unconfigured_lines, mode4_lines, total_lines, audio)
            }
            SmsAudioSessionFrameOutcome::StoppedBeforeBoundary {
                frame_index,
                scanline_index,
                stop_reason,
                stop_at,
                ..
            } => panic!(
                "Frame 0 stopped at frame {frame_index} line {scanline_index} ({stop_at:?}): {stop_reason:?}"
            ),
            SmsAudioSessionFrameOutcome::FrameComplete { frame, .. } => {
                panic!("expected Frame 0 to finish as Unconfigured, got {frame:?}")
            }
        };
        assert!(unconfigured_lines > 0);
        assert!(mode4_lines > 0);
        assert_eq!(unconfigured_lines + mode4_lines, 192);
        assert_eq!(total_lines, 262);
        let frame0_counters = session_a.runtime_performance_counters();
        assert_eq!(frame0_counters.frames_completed, 1);
        assert_eq!(frame0_counters.scanlines_dispatched, 262);
        assert_eq!(
            frame0_counters.unconfigured_scanlines,
            u64::from(unconfigured_lines)
        );
        assert_eq!(
            frame0_counters.vdp_scanlines_rendered,
            u64::from(mode4_lines)
        );
        assert!(audio0.psg_samples_captured > 0);
        assert_eq!(audio0.psg_samples_captured, audio0.psg_samples_consumed);
        assert!(audio0.pcm_frames_delivered > 0);
        assert_eq!(session_a.staged_frame_psg_samples(), 0);
        assert_eq!(
            session_a.runtime().raster_cursor().unwrap().next_position(),
            (1, 0)
        );
        let vdp_after_f0 = session_a.runtime().machine().vdp().snapshot();
        assert_eq!(vdp_after_f0.registers[0], 0x06);
        assert_eq!(vdp_after_f0.registers[1], 0x40);
        assert_eq!(vdp_after_f0.cram[0], 0x3F);
        assert_eq!(vdp_after_f0.vram[0], 0xA5);
        assert_eq!(
            session_a.runtime().machine().bridge().cpu().registers().a,
            0xA5
        );
        assert!(matches!(
            frame0_b,
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Unconfigured { frame_index: 0, .. },
                ..
            }
        ));
        assert_eq!(session_a.sink.samples, session_b.sink.samples);

        // Frame 1: starts at line 0 already in Mode 4 and emits a complete deterministic frame.
        let frame1_a = session_a
            .run_software_modeled_frame_with_audio(0, wait_ok)
            .unwrap();
        let frame1_b = session_b
            .run_software_modeled_frame_with_audio(0, wait_ok)
            .unwrap();

        let (frame_a, audio1_a) = match frame1_a {
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Mode4(frame),
                audio,
                ..
            } => (frame, audio),
            _ => panic!("expected Frame 1 to emit a complete Mode4 frame"),
        };
        let (frame_b, audio1_b) = match frame1_b {
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Mode4(frame),
                audio,
                ..
            } => (frame, audio),
            _ => panic!("expected Frame 1 (replica) to emit a complete Mode4 frame"),
        };
        assert_eq!(frame_a.frame_index(), 1);
        assert_eq!(frame_a.scanlines().len(), 192);
        let frame1_counters = session_a.runtime_performance_counters();
        assert_eq!(frame1_counters.frames_completed, 2);
        assert_eq!(frame1_counters.scanlines_dispatched, 524);
        assert_eq!(
            frame1_counters.unconfigured_scanlines,
            u64::from(unconfigured_lines)
        );
        assert_eq!(
            frame1_counters.vdp_scanlines_rendered,
            u64::from(mode4_lines) + 192
        );
        let pixel = frame_a.scanline(0).unwrap().pixels[0];
        assert!(
            pixel.red > 0 && pixel.green > 0 && pixel.blue > 0,
            "expected CRAM[0]=0x3F pixel distinct from initial black, got {pixel:?}"
        );
        assert_eq!(frame_a, frame_b);
        assert_eq!(audio1_a, audio1_b);
        assert!(audio1_a.psg_samples_captured > audio0.psg_samples_captured);
        assert_eq!(session_a.sink.samples, session_b.sink.samples);
        assert_eq!(session_a.current_time(), session_b.current_time());
        assert_eq!(
            session_a.runtime().raster_cursor().unwrap().next_position(),
            (2, 0)
        );
    }

    #[test]
    fn software_modeled_wait_is_deterministic_and_chunk_invariant_for_frames_and_psg() {
        let mut rom = vec![0u8; 0x8000];
        rom[..0x18].copy_from_slice(&[
            0x3E, 0x06, 0xD3, 0xBF, 0x3E, 0x80, 0xD3, 0xBF, // R#0 <- 0x06
            0x3E, 0x40, 0xD3, 0xBF, 0x3E, 0x81, 0xD3, 0xBF, // R#1 <- 0x40
            0x3E, 0x00, 0xD3, 0xBF, 0x3E, 0xC0, 0x18, 0xFE, // CRAM addr 0; JR -2
        ]);

        let build = |owner: u64, capture_capacity: usize| {
            let media = SmsRuntimeMedia::from_bytes("software-wait-det.sms", rom.clone()).unwrap();
            let runtime =
                SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, owner).unwrap();
            let sink = FakeSink::new(usize::MAX);
            let config = SmsAudioSessionConfig {
                source_rate: RationalRate::new(1, 1).unwrap(),
                coefficients: [[1.0; 1]; 1],
                transfer: PsgOutputTransfer::ares_v148_master_system(),
                analog_stage: None,
                capture_capacity,
                pcm_capacity: capture_capacity.max(32),
            };
            SmsAudioSession::new(runtime, sink, config).unwrap()
        };

        let mut whole = build(901, 32);
        let mut split = build(902, 1);

        let whole_f0 = whole
            .run_software_modeled_frame_with_software_wait(0)
            .unwrap();
        let split_f0 = split
            .run_software_modeled_frame_with_software_wait(0)
            .unwrap();
        assert!(matches!(
            whole_f0,
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Unconfigured { frame_index: 0, .. },
                ..
            }
        ));
        assert!(matches!(
            split_f0,
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Unconfigured { frame_index: 0, .. },
                ..
            }
        ));
        assert_eq!(whole.sink.samples, split.sink.samples);

        let whole_f1 = whole
            .run_software_modeled_frame_with_software_wait(0)
            .unwrap();
        let split_f1 = split
            .run_software_modeled_frame_with_software_wait(0)
            .unwrap();
        let (frame_w, audio_w) = match whole_f1 {
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Mode4(frame),
                audio,
                ..
            } => (frame, audio),
            _ => panic!("expected Mode4 frame 1 for whole session"),
        };
        let (frame_s, audio_s) = match split_f1 {
            SmsAudioSessionFrameOutcome::FrameComplete {
                frame: SmsRuntimeCompletedFrame::Mode4(frame),
                audio,
                ..
            } => (frame, audio),
            _ => panic!("expected Mode4 frame 1 for chunked capture session"),
        };
        assert_eq!(frame_w, frame_s);
        assert_eq!(audio_w, audio_s);
        assert_eq!(whole.sink.samples, split.sink.samples);
        assert_eq!(whole.current_time(), split.current_time());
    }
}
