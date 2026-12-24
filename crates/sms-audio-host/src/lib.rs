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

use sun_host_wasapi::OutputError;
use sun_sms_audio_dsp::{
    AnalogStageConfig, PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline,
    PsgPcmPipelineError, RationalRate,
};
use sun_sms_runtime::SmsPsgCaptureSample;

pub use sun_host_wasapi::{OutputConfig, OutputInfo, OutputStats, OutputStatus, WasapiOutput};
pub use sun_sms_audio_dsp::{
    AnalogStageConfig as SmsAnalogStageConfig, PsgDigitalFrame as SmsPsgDigitalFrame,
    PsgOutputTransfer as SmsPsgOutputTransfer, RationalRate as SmsPsgRate,
};

/// Error while converting or submitting committed PSG capture samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsAudioOutputError {
    InvalidCaptureCapacity,
    InvalidPcmCapacity,
    OutputInfoUnavailable,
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
    pub input_samples: usize,
    pub pcm_frames: usize,
    pub accepted_frames: usize,
    pub dropped_frames: usize,
    pub source_peak: f32,
    pub source_rms: f32,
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
        let sink = WasapiOutput::new(host_config).map_err(SmsAudioOutputError::Host)?;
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
                input_samples: 0,
                pcm_frames: 0,
                accepted_frames: 0,
                dropped_frames: 0,
                source_peak: 0.0,
                source_rms: 0.0,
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
            input_samples: pcm_report.input_frames,
            pcm_frames: pcm_report.output_frames,
            accepted_frames: write.accepted_frames,
            dropped_frames: write.dropped_frames,
            source_peak: pcm_report.source_peak,
            source_rms: pcm_report.source_rms,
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
