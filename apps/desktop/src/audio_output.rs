//! Desktop construction boundary for an admitted SMS audio session.
//!
//! The GUI never performs DSP or advances CHRONOS. A session owner calls this
//! factory only after the caller has selected an explicit SMS software-profile
//! boot mode. Unresolved mapper/I/O operations remain fail-closed in the runtime.

pub use sun_sms_audio_host::{
    AnalogStageConfig, DisabledPcmSink, OutputConfig, OutputError, OutputInfo, OutputStats,
    OutputStatus, PsgDigitalFrame, PsgOutputTransfer, PsgPcmPipeline, PsgPcmPipelineError,
    PsgPcmReport, RationalRate, SmsAudioOutput, SmsAudioOutputError, SmsAudioOutputReport,
    WasapiOutput, WasapiPcmSink, WriteReport,
};
pub use sun_sms_audio_session::{
    FmDeviceMode, PcmSink, PcmSinkStats, PcmSinkStatus, PcmWriteReport, SmsAudioCounters,
    SmsAudioSession, SmsAudioSessionConfig, SmsAudioSessionError, SmsAudioSessionFrameError,
    SmsAudioSessionFrameOutcome, SmsAudioSessionReport,
};
use sun_sms_runtime::{
    SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL, SmsSoftwareProfile,
};

/// Host-side PSG DSP and conditioning preferences.
///
/// Every parameter here operates strictly downstream of committed CHRONOS PSG
/// snapshots; it never alters CPU/VDP/PSG timing or chip registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDspSettings {
    pub volume_percent: u8,
    pub muted: bool,
    /// YM2413 (OPLL) FM Sound Unit mode: `"off"`, `"auto"`, or `"on"`.
    pub fm_mode: String,
    /// Relative FM mix gain percentage (0..=200; 0 silences FM, 100 = 1.0x).
    pub fm_gain_percent: u16,
    /// `"ares_v148"`, `"sn76489_2db_unipolar"`, or `"sn76489_2db_bipolar"`.
    pub transfer_curve: String,
    /// Individual host-side channel enable flags: [Tone0, Tone1, Tone2, Noise].
    pub channel_enabled: [bool; 4],
    pub high_pass_enabled: bool,
    pub high_pass_hz: u32,
    pub low_pass_enabled: bool,
    pub low_pass_hz: u32,
    pub soft_clip_enabled: bool,
    /// Soft-clip knee in hundredths (e.g. 100 => 1.00).
    pub soft_clip_knee_hundredths: u32,
}

impl Default for AudioDspSettings {
    fn default() -> Self {
        Self {
            volume_percent: 85,
            muted: false,
            fm_mode: "auto".to_owned(),
            fm_gain_percent: 100,
            transfer_curve: "ares_v148".to_owned(),
            channel_enabled: [true; 4],
            high_pass_enabled: true,
            high_pass_hz: 35,
            low_pass_enabled: false,
            low_pass_hz: 7_500,
            soft_clip_enabled: false,
            soft_clip_knee_hundredths: 100,
        }
    }
}

impl AudioDspSettings {
    pub fn build_transfer(&self) -> PsgOutputTransfer {
        let base = match self.transfer_curve.as_str() {
            "sn76489_2db_unipolar" => PsgOutputTransfer::sn76489_2db_unipolar(),
            "sn76489_2db_bipolar" => PsgOutputTransfer::sn76489_2db_bipolar(),
            _ => PsgOutputTransfer::ares_v148_master_system(),
        };
        base.with_channel_mask(self.channel_enabled)
    }

    pub fn build_analog_stage(
        &self,
        sample_rate_hz: u32,
    ) -> Result<Option<AnalogStageConfig>, String> {
        if !self.high_pass_enabled && !self.low_pass_enabled && !self.soft_clip_enabled {
            return Ok(None);
        }
        let hpf = self.high_pass_enabled.then_some(self.high_pass_hz as f32);
        let lpf = self.low_pass_enabled.then_some(self.low_pass_hz as f32);
        let knee = self
            .soft_clip_enabled
            .then_some(self.soft_clip_knee_hundredths as f32 / 100.0);
        AnalogStageConfig::new(sample_rate_hz, hpf, lpf, knee)
            .map(Some)
            .map_err(|error| format!("Configuração de estágio analógico inválida: {error}"))
    }
}

/// Nominal Z80 / PSG input clock rate in Hz for the selected SMS software profile.
pub fn profile_z80_clock_hz(profile: SmsSoftwareProfile) -> u64 {
    if profile == SMS1_PAL_EUROPE || profile == SMS2_PAL_EUROPE {
        3_546_893
    } else if profile == SMS1_PAL_M_BRAZIL || profile == SMS2_PAL_M_BRAZIL {
        3_575_611
    } else {
        3_579_545
    }
}

/// Desktop sink selection. Disabled has no endpoint, worker, queue, or PCM buffer.
pub enum DesktopPcmSink {
    Wasapi(Box<WasapiPcmSink>),
    Disabled(DisabledPcmSink),
}

impl DesktopPcmSink {
    /// Submit true stereo `[left, right]` PCM frames (used by Game Gear stereo PSG).
    pub fn try_submit_stereo(&mut self, frames: &[[f32; 2]]) -> Result<PcmWriteReport, String> {
        match self {
            Self::Wasapi(sink) => sink
                .try_submit_stereo(frames)
                .map_err(|error| error.to_string()),
            Self::Disabled(_) => Ok(PcmWriteReport::default()),
        }
    }
}

impl PcmSink for DesktopPcmSink {
    type Error = String;

    fn output_rate(&self) -> RationalRate {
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

/// Construct an SG-1000 PSG PCM reconstruction pipeline using the exact same
/// 32-tap 64-phase Blackman-windowed anti-alias polyphase FIR, transfer curve,
/// and analog conditioning stage used by Master System sessions (no YM2413 FM).
pub fn create_sg1000_psg_pipeline(
    z80_clock_hz: u64,
    output_rate: RationalRate,
    dsp: &AudioDspSettings,
    capture_capacity: usize,
    pcm_capacity: usize,
) -> Result<PsgPcmPipeline<32, 64>, String> {
    let source_rate = RationalRate::new(z80_clock_hz, 16)
        .map_err(|error| format!("Invalid SG-1000 PSG source rate: {error}"))?;
    let coefficients = software_modeled_fir_coefficients(source_rate, output_rate);
    let sample_rate_hz = u32::try_from(output_rate.numerator()).unwrap_or(48_000);
    let analog_stage = dsp.build_analog_stage(sample_rate_hz)?;
    PsgPcmPipeline::new(
        source_rate,
        output_rate,
        coefficients,
        dsp.build_transfer(),
        analog_stage,
        capture_capacity,
        pcm_capacity,
    )
    .map_err(|error| format!("Invalid SG-1000 PSG pipeline: {error}"))
}

/// Construct an SMS session according to the project-wide audio policy,
/// using the selected profile's nominal PSG clock and host DSP settings.
pub fn create_desktop_pcm_sink(
    audio_policy: sun_audio_policy::AudioProcessingMode,
    dsp: &AudioDspSettings,
) -> Result<DesktopPcmSink, String> {
    if !audio_policy.is_enabled() {
        return Ok(DesktopPcmSink::Disabled(DisabledPcmSink));
    }
    const PCM_CAPACITY: usize = 4096;
    let host_config = OutputConfig {
        ring_capacity_frames: 16_384,
        event_timeout_ms: 10,
    };
    let mut sink =
        WasapiPcmSink::new(host_config, PCM_CAPACITY).map_err(|error| error.to_string())?;
    let _ = sink.set_master_volume(f32::from(dsp.volume_percent.min(100)) / 100.0);
    sink.set_muted(dsp.muted);
    Ok(DesktopPcmSink::Wasapi(Box::new(sink)))
}

pub fn create_sms1_session_with_audio_policy(
    runtime: sun_sms_runtime::SmsRuntime,
    profile: SmsSoftwareProfile,
    host_config: OutputConfig,
    audio_policy: sun_audio_policy::AudioProcessingMode,
    dsp: &AudioDspSettings,
) -> Result<SmsAudioSession<DesktopPcmSink, 32, 64>, String> {
    if audio_policy.is_disabled() {
        return Ok(SmsAudioSession::new_without_audio(
            runtime,
            DesktopPcmSink::Disabled(DisabledPcmSink),
        ));
    }

    const CAPTURE_CAPACITY: usize = 1024;
    const PCM_CAPACITY: usize = 4096;
    let mut sink =
        WasapiPcmSink::new(host_config, PCM_CAPACITY).map_err(|error| error.to_string())?;
    let _ = sink.set_master_volume(f32::from(dsp.volume_percent.min(100)) / 100.0);
    sink.set_muted(dsp.muted);
    let z80_clock_hz = profile_z80_clock_hz(profile);
    let source_rate = RationalRate::new(z80_clock_hz, 16)
        .map_err(|error| format!("Invalid SMS PSG source rate: {error}"))?;
    let output_rate = sink.output_rate();
    let coefficients = software_modeled_fir_coefficients(source_rate, output_rate);
    let sample_rate_hz = u32::try_from(output_rate.numerator()).unwrap_or(48_000);
    let analog_stage = dsp.build_analog_stage(sample_rate_hz)?;
    let config = SmsAudioSessionConfig {
        source_rate,
        coefficients,
        transfer: dsp.build_transfer(),
        analog_stage,
        capture_capacity: CAPTURE_CAPACITY,
        pcm_capacity: PCM_CAPACITY,
    };
    let mut session = SmsAudioSession::new(runtime, DesktopPcmSink::Wasapi(Box::new(sink)), config)
        .map_err(|error| error.to_string())?;
    let mode = match dsp.fm_mode.as_str() {
        "off" => FmDeviceMode::Off,
        "on" => FmDeviceMode::On,
        _ => FmDeviceMode::Auto,
    };
    session.set_fm_mode(mode);
    let _ = session.set_fm_gain(f32::from(dsp.fm_gain_percent.clamp(50, 200)) / 100.0);
    Ok(session)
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
