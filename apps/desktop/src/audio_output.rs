//! Desktop construction boundary for an admitted SMS audio session.
//!
//! The GUI never performs DSP or advances CHRONOS. A session owner calls this
//! factory only after the caller has selected an explicit SMS software-profile
//! boot mode. Unresolved mapper/I/O operations remain fail-closed in the runtime.

pub use sun_sms_audio_host::{
    AnalogStageConfig, OutputConfig, OutputError, OutputInfo, OutputStats, OutputStatus,
    PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline, PsgPcmPipelineError, PsgPcmReport,
    DisabledPcmSink, RationalRate, SmsAudioOutput, SmsAudioOutputError, SmsAudioOutputReport, WasapiOutput,
    WasapiPcmSink, WriteReport,
};
pub use sun_sms_audio_session::{
    PcmSink, PcmSinkStats, PcmSinkStatus, PcmWriteReport, SmsAudioCounters, SmsAudioSession,
    SmsAudioSessionConfig, SmsAudioSessionError, SmsAudioSessionFrameError,
    SmsAudioSessionFrameOutcome, SmsAudioSessionReport,
};

/// Desktop sink selection. Disabled has no endpoint, worker, queue, or PCM buffer.
pub enum DesktopPcmSink {
    Wasapi(WasapiPcmSink),
    Disabled(DisabledPcmSink),
}

impl PcmSink for DesktopPcmSink {
    type Error = String;

    fn output_rate(&self) -> Option<RationalRate> {
        match self {
            Self::Wasapi(sink) => sink.output_rate(),
            Self::Disabled(sink) => sink.output_rate(),
        }
    }

    fn try_submit(&mut self, samples: &[f32]) -> Result<PcmWriteReport, Self::Error> {
        match self {
            Self::Wasapi(sink) => sink.try_submit(samples).map_err(|error| error.to_string()),
            Self::Disabled(sink) => sink.try_submit(samples).map_err(|error| match error {}),
        }
    }

    fn stats(&self) -> PcmSinkStats {
        match self {
            Self::Wasapi(sink) => sink.stats(),
            Self::Disabled(sink) => sink.stats(),
        }
    }

    fn set_master_volume(&mut self, volume: f32) -> bool {
        match self {
            Self::Wasapi(sink) => sink.set_master_volume(volume),
            Self::Disabled(sink) => sink.set_master_volume(volume),
        }
    }

    fn set_muted(&mut self, muted: bool) {
        match self {
            Self::Wasapi(sink) => sink.set_muted(muted),
            Self::Disabled(sink) => sink.set_muted(muted),
        }
    }

    fn stop(&mut self) -> Result<(), Self::Error> {
        match self {
            Self::Wasapi(sink) => sink.stop().map_err(|error| error.to_string()),
            Self::Disabled(sink) => sink.stop().map_err(|error| match error {}),
        }
    }
}

/// Construct an SMS session according to the project-wide audio policy.
pub fn create_sms1_session_with_audio_policy(
    runtime: sun_sms_runtime::SmsRuntime,
    host_config: OutputConfig,
    audio_policy: sun_audio_policy::AudioProcessingMode,
) -> Result<SmsAudioSession<DesktopPcmSink, 32, 64>, String> {
    if audio_policy.is_disabled() {
        return Ok(SmsAudioSession::new_without_audio(
            runtime,
            DesktopPcmSink::Disabled(DisabledPcmSink),
        ));
    }

    const CAPTURE_CAPACITY: usize = 1024;
    const PCM_CAPACITY: usize = 4096;
    let sink = WasapiPcmSink::new(host_config, PCM_CAPACITY).map_err(|error| error.to_string())?;
    let source_rate = RationalRate::new(3_579_545, 16)
        .map_err(|error| format!("Invalid SMS1 PSG source rate: {error}"))?;
    let coefficients = software_modeled_fir_coefficients(source_rate, sink.output_rate());
    let config = SmsAudioSessionConfig {
        source_rate,
        coefficients,
        transfer: PsgOutputTransfer::ares_v148_master_system(),
        analog_stage: None,
        capture_capacity: CAPTURE_CAPACITY,
        pcm_capacity: PCM_CAPACITY,
    };
    SmsAudioSession::new(runtime, DesktopPcmSink::Wasapi(sink), config)
        .map_err(|error| error.to_string())
}

/// Construct the SMS1 software-modeled PSG session with the negotiated endpoint rate.
///
/// The source rate is the explicit software-profile nominal Z80 clock divided
/// by the PSG /16 input divider. The FIR bank is a host anti-alias reconstruction
/// filter, not a claim about the physical board's analog response. The analog
/// stage remains disabled because its per-board transfer is not calibrated.
pub fn create_sms1_software_audio_session(
    runtime: sun_sms_runtime::SmsRuntime,
    host_config: OutputConfig,
) -> Result<SmsAudioSession<WasapiPcmSink, 32, 64>, String> {
    const CAPTURE_CAPACITY: usize = 1024;
    const PCM_CAPACITY: usize = 4096;
    let sink = WasapiPcmSink::new(host_config, PCM_CAPACITY).map_err(|error| error.to_string())?;
    let source_rate = RationalRate::new(3_579_545, 16)
        .map_err(|error| format!("Invalid SMS1 PSG source rate: {error}"))?;
    let coefficients = software_modeled_fir_coefficients(source_rate, sink.output_rate());
    let config = SmsAudioSessionConfig {
        source_rate,
        coefficients,
        transfer: PsgOutputTransfer::ares_v148_master_system(),
        analog_stage: None,
        capture_capacity: CAPTURE_CAPACITY,
        pcm_capacity: PCM_CAPACITY,
    };
    SmsAudioSession::new(runtime, sink, config).map_err(|error| error.to_string())
}

/// Build a normalized Blackman-windowed low-pass polyphase bank for the exact
/// rational source/endpoint ratio. This is host reconstruction only; it does
/// not alter PSG state or claim to reproduce a board-specific analog circuit.
fn software_modeled_fir_coefficients(
    source_rate: RationalRate,
    output_rate: RationalRate,
) -> [[f32; 32]; 64] {
    const TAPS: usize = 32;
    const PHASES: usize = 64;
    let source_hz = source_rate.numerator() as f64 / source_rate.denominator() as f64;
    let output_hz = output_rate.numerator() as f64 / output_rate.denominator() as f64;
    let ratio = (output_hz / source_hz).min(1.0);
    let cutoff = 0.5 * ratio * 0.90;
    let center = (TAPS as f64 - 1.0) * 0.5;

    std::array::from_fn(|phase| {
        let fractional_delay = phase as f64 / PHASES as f64;
        let mut coefficients = [0.0_f32; TAPS];
        let mut sum = 0.0_f64;
        for (tap, coefficient) in coefficients.iter_mut().enumerate() {
            let x = tap as f64 - center - fractional_delay;
            let sinc = if x.abs() < f64::EPSILON {
                2.0 * cutoff
            } else {
                (2.0 * std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * x)
            };
            let position = tap as f64 / (TAPS as f64 - 1.0);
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

/// Open WASAPI and compose the host-independent runtime audio session.
///
/// `config.pcm_capacity` is also the maximum host submission block, ensuring
/// one non-blocking sink call per successfully converted capture block.
pub fn create_sms_audio_session<const TAPS: usize, const PHASES: usize>(
    runtime: sun_sms_runtime::SmsRuntime,
    config: SmsAudioSessionConfig<TAPS, PHASES>,
    host_config: OutputConfig,
) -> Result<SmsAudioSession<WasapiPcmSink, TAPS, PHASES>, String> {
    let sink =
        WasapiPcmSink::new(host_config, config.pcm_capacity).map_err(|error| error.to_string())?;
    SmsAudioSession::new(runtime, sink, config).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{RationalRate, software_modeled_fir_coefficients};

    #[test]
    fn software_profile_fir_bank_is_finite_and_unity_normalized_per_phase() {
        let source = RationalRate::new(3_579_545, 16).unwrap();
        let output = RationalRate::new(48_000, 1).unwrap();
        let coefficients = software_modeled_fir_coefficients(source, output);
        for phase in coefficients {
            assert!(phase.iter().all(|coefficient| coefficient.is_finite()));
            let sum: f32 = phase.iter().sum();
            assert!((sum - 1.0).abs() < 1.0e-5);
        }
    }
}
