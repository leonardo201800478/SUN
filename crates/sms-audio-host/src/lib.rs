//! Host-side SMS PSG PCM output adapter.
//!
//! This crate consumes digital PSG snapshots already committed by CHRONOS.
//! It performs only host-side conversion/resampling and non-blocking WASAPI
//! submission. It never advances the SMS machine or derives virtual time.
//!
//! The caller must provide the source rate, digital transfer, FIR coefficients,
//! optional analog conditioning and bounded buffer capacities. No SMS clock,
//! filter, board transfer or sample-rate default is inferred here.

#![forbid(unsafe_code)]

pub use sun_sms_audio_dsp::{
    AnalogStageConfig, PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline, PsgPcmPipelineError,
    PsgPcmReport, RationalRate,
};
use sun_sms_audio_session::{PcmSink, PcmSinkStats, PcmSinkStatus, PcmWriteReport};
use sun_sms_runtime::SmsPsgCaptureSample;

pub use sun_host_wasapi::{
    OutputConfig, OutputError, OutputInfo, OutputStats, OutputStatus, WasapiOutput, WriteReport,
};

/// Inert sink used when global audio processing is disabled.
///
/// It owns no endpoint, thread, queue, or PCM buffer. The session's disabled
/// constructor does not query its sample rate or call try_submit.
#[derive(Debug, Default, Clone, Copy)]
pub struct DisabledPcmSink;

impl PcmSink for DisabledPcmSink {
    type Error = core::convert::Infallible;

    fn output_rate(&self) -> RationalRate {
        unreachable!("disabled sink must never negotiate an output rate")
    }

    fn try_submit(&mut self, _samples: &[f32]) -> Result<PcmWriteReport, Self::Error> {
        Ok(PcmWriteReport::default())
    }

    fn stats(&self) -> PcmSinkStats {
        PcmSinkStats {
            status: PcmSinkStatus::Disabled,
            ..PcmSinkStats::default()
        }
    }

    fn set_master_volume(&mut self, volume: f32) -> bool {
        volume.is_finite() && (0.0..=1.0).contains(&volume)
    }

    fn set_muted(&mut self, _muted: bool) {}

    fn stop(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// WASAPI-backed implementation of the host-independent PCM sink contract.
///
/// The session owns the DSP pipeline; this adapter owns only endpoint
/// negotiation, host-only volume/mute, and non-blocking PCM submission.
pub struct WasapiPcmSink {
    output: WasapiOutput,
    output_rate: RationalRate,
    scratch: Vec<f32>,
    stereo_scratch: Vec<[f32; 2]>,
    master_volume: f32,
    muted: bool,
}

impl WasapiPcmSink {
    /// Open the negotiated default endpoint and preallocate one bounded submit buffer.
    pub fn new(config: OutputConfig, max_pcm_frames: usize) -> Result<Self, SmsAudioOutputError> {
        if max_pcm_frames == 0 {
            return Err(SmsAudioOutputError::InvalidPcmCapacity);
        }
        let output = WasapiOutput::new(config).map_err(SmsAudioOutputError::Output)?;
        let info = output
            .info()
            .ok_or(SmsAudioOutputError::OutputInfoUnavailable)?;
        let output_rate = RationalRate::new(u64::from(info.sample_rate), 1)
            .map_err(|error| SmsAudioOutputError::Pcm(PsgPcmPipelineError::Resampler(error)))?;
        Ok(Self {
            output,
            output_rate,
            scratch: vec![0.0; max_pcm_frames],
            stereo_scratch: vec![[0.0, 0.0]; max_pcm_frames],
            master_volume: 1.0,
            muted: false,
        })
    }

    /// Negotiated endpoint format and latency information.
    pub fn info(&self) -> Option<OutputInfo> {
        self.output.info()
    }

    /// Full WASAPI adaptive telemetry stats (recent underruns, margin, recoveries, state).
    pub fn output_stats(&self) -> OutputStats {
        self.output.stats()
    }

    /// Submit true stereo `[left, right]` PCM frames with host-only volume/mute.
    pub fn try_submit_stereo(
        &mut self,
        frames: &[[f32; 2]],
    ) -> Result<PcmWriteReport, OutputError> {
        if frames.len() > self.stereo_scratch.len() {
            return Err(OutputError::InvalidConfig);
        }
        let gain = if self.muted { 0.0 } else { self.master_volume };
        for (dst, [l, r]) in self.stereo_scratch.iter_mut().zip(frames.iter().copied()) {
            *dst = [l * gain, r * gain];
        }
        let write = self
            .output
            .try_write_stereo(&self.stereo_scratch[..frames.len()])?;
        Ok(PcmWriteReport {
            accepted_frames: write.accepted_frames,
            dropped_frames: write.dropped_frames,
        })
    }
}

impl PcmSink for WasapiPcmSink {
    type Error = OutputError;

    fn output_rate(&self) -> RationalRate {
        self.output_rate
    }

    fn try_submit(&mut self, samples: &[f32]) -> Result<PcmWriteReport, Self::Error> {
        if samples.len() > self.scratch.len() {
            return Err(OutputError::InvalidConfig);
        }
        let gain = if self.muted { 0.0 } else { self.master_volume };
        for (destination, source) in self.scratch.iter_mut().zip(samples.iter().copied()) {
            *destination = source * gain;
        }
        let write = self.output.try_write_mono(&self.scratch[..samples.len()])?;
        Ok(PcmWriteReport {
            accepted_frames: write.accepted_frames,
            dropped_frames: write.dropped_frames,
        })
    }

    fn stats(&self) -> PcmSinkStats {
        let stats = self.output.stats();
        let status = match stats.status {
            OutputStatus::Starting => PcmSinkStatus::Starting,
            OutputStatus::Running => PcmSinkStatus::Running,
            OutputStatus::Stopped => PcmSinkStatus::Stopped,
            OutputStatus::Failed => PcmSinkStatus::Failed,
        };
        PcmSinkStats {
            status,
            queued_frames: stats.queued_frames,
            underrun_frames: stats.underrun_frames,
            overflow_frames: stats.overflow_frames,
            rendered_frames: stats.rendered_frames,
        }
    }

    fn set_master_volume(&mut self, volume: f32) -> bool {
        if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
            return false;
        }
        self.master_volume = volume;
        true
    }

    fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    fn stop(&mut self) -> Result<(), Self::Error> {
        self.output.stop()
    }
}

/// Error while converting or submitting committed PSG capture samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsAudioOutputError {
    Output(OutputError),
    OutputInfoUnavailable,
    InvalidCaptureCapacity,
    InvalidPcmCapacity,
    CaptureBufferTooLarge {
        required: usize,
        provided: usize,
    },
    NonMonotonicTimestamp {
        index: usize,
        previous_ticks: u128,
        current_ticks: u128,
    },
    Pcm(PsgPcmPipelineError),
    Host(OutputError),
    HostAfterPcm {
        error: OutputError,
        input_frames_consumed: usize,
        pcm_frames_produced: usize,
    },
}

impl core::fmt::Display for SmsAudioOutputError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsAudioOutputError {}

/// Result of submitting one bounded capture block to the host queue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmsAudioOutputReport {
    pub pcm_report: sun_sms_audio_dsp::PsgPcmReport,
    pub write_report: sun_host_wasapi::WriteReport,
}

/// Explicit host-side PSG-to-PCM pipeline backed by the negotiated WASAPI rate.
///
/// Capture timestamps are checked for strict monotonicity but are not converted
/// into seconds or used to pace the host. Queue overflow is reported; it never
/// blocks or changes CHRONOS.
pub struct SmsAudioOutput<const TAPS: usize, const PHASES: usize> {
    sink: WasapiOutput,
    pipeline: PsgPcmPipeline<TAPS, PHASES>,
    digital_scratch: Vec<PsgDigitalFrame>,
    pcm_scratch: Vec<f32>,
    last_capture_ticks: Option<u128>,
}

impl<const TAPS: usize, const PHASES: usize> SmsAudioOutput<TAPS, PHASES> {
    /// Opens WASAPI and builds a PCM pipeline for the endpoint's negotiated rate.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        source_rate: RationalRate,
        coefficients: [[f32; TAPS]; PHASES],
        transfer: PsgOutputTransfer,
        analog_stage: Option<AnalogStageConfig>,
        max_capture_frames: usize,
        max_pcm_frames: usize,
        host_config: OutputConfig,
    ) -> Result<Self, SmsAudioOutputError> {
        validate_capacities(max_capture_frames, max_pcm_frames)?;
        let sink = WasapiOutput::new(host_config).map_err(SmsAudioOutputError::Output)?;
        Self::from_sink(
            sink,
            source_rate,
            coefficients,
            transfer,
            analog_stage,
            max_capture_frames,
            max_pcm_frames,
        )
    }

    /// Builds the adapter around an already-open sink.
    ///
    /// This allows a caller to inspect the actual endpoint format before
    /// explicitly selecting a source-rate ratio. The sink is owned by the
    /// adapter and is dropped if pipeline construction fails.
    #[allow(clippy::too_many_arguments)]
    pub fn from_sink(
        sink: WasapiOutput,
        source_rate: RationalRate,
        coefficients: [[f32; TAPS]; PHASES],
        transfer: PsgOutputTransfer,
        analog_stage: Option<AnalogStageConfig>,
        max_capture_frames: usize,
        max_pcm_frames: usize,
    ) -> Result<Self, SmsAudioOutputError> {
        validate_capacities(max_capture_frames, max_pcm_frames)?;
        let info = sink
            .info()
            .ok_or(SmsAudioOutputError::OutputInfoUnavailable)?;
        let output_rate = RationalRate::new(u64::from(info.sample_rate), 1)
            .map_err(|error| SmsAudioOutputError::Pcm(PsgPcmPipelineError::Resampler(error)))?;
        let pipeline = PsgPcmPipeline::new(
            source_rate,
            output_rate,
            coefficients,
            transfer,
            analog_stage,
            max_capture_frames,
            max_pcm_frames,
        )
        .map_err(SmsAudioOutputError::Pcm)?;

        Ok(Self {
            sink,
            pipeline,
            digital_scratch: vec![
                PsgDigitalFrame {
                    channel_logic_levels: [false; 4],
                    attenuation: [15; 4],
                };
                max_capture_frames
            ],
            pcm_scratch: vec![0.0; max_pcm_frames],
            last_capture_ticks: None,
        })
    }

    /// Converts one committed capture block and submits its PCM without blocking.
    ///
    /// Conversion errors leave the pipeline state unchanged. Once conversion
    /// succeeds, the capture block is consumed even if the host worker fails;
    /// HostAfterPcm reports that condition so callers do not replay samples
    /// through an already-advanced resampler.
    pub fn submit_capture(
        &mut self,
        samples: &[SmsPsgCaptureSample],
    ) -> Result<SmsAudioOutputReport, SmsAudioOutputError> {
        if samples.len() > self.digital_scratch.len() {
            return Err(SmsAudioOutputError::CaptureBufferTooLarge {
                required: samples.len(),
                provided: self.digital_scratch.len(),
            });
        }
        if samples.is_empty() {
            return Ok(SmsAudioOutputReport {
                pcm_report: sun_sms_audio_dsp::PsgPcmReport {
                    input_frames: 0,
                    output_frames: 0,
                    source_peak: 0.0,
                    source_rms: 0.0,
                },
                write_report: sun_host_wasapi::WriteReport {
                    accepted_frames: 0,
                    dropped_frames: 0,
                },
            });
        }
        if self.sink.status() != OutputStatus::Running {
            return Err(SmsAudioOutputError::Host(OutputError::WorkerStopped));
        }

        let next_capture_ticks = validate_capture_timestamps(
            self.last_capture_ticks,
            samples.iter().map(|sample| sample.at.ticks()),
        )?;

        for (destination, sample) in self.digital_scratch.iter_mut().zip(samples) {
            *destination = sample.output;
        }

        let pcm_report = self
            .pipeline
            .process_into(
                &self.digital_scratch[..samples.len()],
                &mut self.pcm_scratch,
            )
            .map_err(SmsAudioOutputError::Pcm)?;

        self.last_capture_ticks = next_capture_ticks;

        let write = self
            .sink
            .try_write_mono(&self.pcm_scratch[..pcm_report.output_frames])
            .map_err(|error| SmsAudioOutputError::HostAfterPcm {
                error,
                input_frames_consumed: pcm_report.input_frames,
                pcm_frames_produced: pcm_report.output_frames,
            })?;

        Ok(SmsAudioOutputReport {
            pcm_report,
            write_report: write,
        })
    }

    /// Negotiated endpoint format and latency information.
    pub fn info(&self) -> Option<OutputInfo> {
        self.sink.info()
    }

    /// Current host worker state.
    pub fn status(&self) -> OutputStatus {
        self.sink.status()
    }

    /// Host queue and worker counters; these never affect emulated time.
    pub fn stats(&self) -> OutputStats {
        self.sink.stats()
    }

    /// Requests bounded shutdown of the dedicated WASAPI worker.
    pub fn stop(&mut self) -> Result<(), SmsAudioOutputError> {
        self.sink.stop().map_err(SmsAudioOutputError::Host)
    }
}

fn validate_capacities(
    max_capture_frames: usize,
    max_pcm_frames: usize,
) -> Result<(), SmsAudioOutputError> {
    if max_capture_frames == 0 {
        return Err(SmsAudioOutputError::InvalidCaptureCapacity);
    }
    if max_pcm_frames == 0 {
        return Err(SmsAudioOutputError::InvalidPcmCapacity);
    }
    Ok(())
}

fn validate_capture_timestamps(
    previous: Option<u128>,
    timestamps: impl IntoIterator<Item = u128>,
) -> Result<Option<u128>, SmsAudioOutputError> {
    let mut last = previous;
    for (index, current) in timestamps.into_iter().enumerate() {
        if let Some(previous_ticks) = last
            && current <= previous_ticks
        {
            return Err(SmsAudioOutputError::NonMonotonicTimestamp {
                index,
                previous_ticks,
                current_ticks: current,
            });
        }
        last = Some(current);
    }
    Ok(last)
}

#[cfg(test)]
mod tests {
    use super::{SmsAudioOutputError, validate_capture_timestamps};

    #[test]
    fn capture_timestamp_order_is_monotonic_across_blocks() {
        let first = validate_capture_timestamps(None, [0, 16, 32]).unwrap();
        assert_eq!(first, Some(32));
        assert_eq!(
            validate_capture_timestamps(first, [48, 64]).unwrap(),
            Some(64)
        );
    }

    #[test]
    fn duplicate_or_retrograde_capture_timestamps_are_rejected() {
        assert_eq!(
            validate_capture_timestamps(Some(16), [16, 32]),
            Err(SmsAudioOutputError::NonMonotonicTimestamp {
                index: 0,
                previous_ticks: 16,
                current_ticks: 16,
            })
        );
        assert_eq!(
            validate_capture_timestamps(Some(32), [48, 40]),
            Err(SmsAudioOutputError::NonMonotonicTimestamp {
                index: 1,
                previous_ticks: 48,
                current_ticks: 40,
            })
        );
    }
}

#[cfg(test)]
mod disabled_sink_tests {
    use super::DisabledPcmSink;
    use sun_sms_audio_session::{PcmSink, PcmSinkStatus};

    #[test]
    fn disabled_sink_has_no_running_endpoint_and_never_accepts_pcm() {
        let mut sink = DisabledPcmSink;
        assert_eq!(sink.stats().status, PcmSinkStatus::Disabled);
        assert_eq!(sink.try_submit(&[0.25, -0.25]).unwrap().accepted_frames, 0);
        assert_eq!(sink.try_submit(&[0.25, -0.25]).unwrap().dropped_frames, 0);
        assert!(sink.set_master_volume(0.5));
        sink.set_muted(true);
        sink.stop().unwrap();
        assert_eq!(sink.stats().status, PcmSinkStatus::Disabled);
    }
}
