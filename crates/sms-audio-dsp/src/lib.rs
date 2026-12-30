#![forbid(unsafe_code)]

//! Deterministic, allocation-free SMS source alignment and linear mixing.
//!
//! This crate deliberately does not define chip amplitude, board transfer
//! functions, resampling coefficients, or host-device timing. Callers provide
//! already reconstructed mono source blocks on the same virtual audio timeline
//! and explicit profile gains.

use core::fmt;

/// Canonical digital output snapshot emitted by the SMS PSG core.
pub use sun_sms_psg::PsgDigitalOutput as PsgDigitalFrame;

/// A mono source block on a caller-defined common audio timeline.
///
/// start_frame is an integer frame position in the declared sample_rate_hz
/// timeline. The block does not infer or convert machine-clock timestamps.
#[derive(Debug, Clone, Copy)]
pub struct AudioBlock<'a> {
    start_frame: u64,
    sample_rate_hz: u32,
    samples: &'a [f32],
}

impl<'a> AudioBlock<'a> {
    /// Creates a source block after validating its non-zero sample rate.
    pub fn new(
        start_frame: u64,
        sample_rate_hz: u32,
        samples: &'a [f32],
    ) -> Result<Self, MixError> {
        if sample_rate_hz == 0 {
            return Err(MixError::InvalidSampleRate);
        }
        Ok(Self {
            start_frame,
            sample_rate_hz,
            samples,
        })
    }

    /// Returns the first frame's index on the block's declared timeline.
    pub const fn start_frame(self) -> u64 {
        self.start_frame
    }

    /// Returns the timeline's declared sample rate.
    pub const fn sample_rate_hz(self) -> u32 {
        self.sample_rate_hz
    }

    /// Returns the immutable mono sample slice.
    pub const fn samples(self) -> &'a [f32] {
        self.samples
    }
}

/// Explicit linear source and master gains.
///
/// Gains are deliberately not selected by this crate. The values must come
/// from a separately reviewed output profile/calibration. A zero source gain
/// mutes its contribution without changing the chip's clock or state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixGains {
    psg: f32,
    fm: f32,
    master: f32,
}

impl MixGains {
    /// Validates finite, non-negative gain values.
    pub fn new(psg: f32, fm: f32, master: f32) -> Result<Self, MixError> {
        if !psg.is_finite()
            || !fm.is_finite()
            || !master.is_finite()
            || psg < 0.0
            || fm < 0.0
            || master < 0.0
        {
            return Err(MixError::InvalidGain);
        }
        Ok(Self { psg, fm, master })
    }

    /// Returns the PSG source gain.
    pub const fn psg(self) -> f32 {
        self.psg
    }

    /// Returns the FM source gain.
    pub const fn fm(self) -> f32 {
        self.fm
    }

    /// Returns the final master gain.
    pub const fn master(self) -> f32 {
        self.master
    }
}

/// Errors returned by source alignment and mixing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixError {
    NoSources,
    InvalidSampleRate,
    InvalidGain,
    InvalidTransfer,
    InvalidAttenuation { channel: usize, value: u8 },
    TimelineMismatch,
    SampleCountMismatch,
    OutputLengthMismatch,
    ScratchBufferTooSmall { required: usize, provided: usize },
    NonFiniteInput { source: Source, index: usize },
    NonFiniteOutput { index: usize },
}

impl fmt::Display for MixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSources => write!(f, "at least one audio source is required"),
            Self::InvalidSampleRate => write!(f, "audio sample rate must be non-zero"),
            Self::InvalidGain => write!(f, "mix gains must be finite and non-negative"),
            Self::InvalidTransfer => write!(f, "PSG transfer values must all be finite"),
            Self::InvalidAttenuation { channel, value } => {
                write!(f, "PSG channel {channel} has invalid attenuation {value}")
            }
            Self::TimelineMismatch => {
                write!(f, "audio source blocks do not share one timeline")
            }
            Self::SampleCountMismatch => {
                write!(f, "audio source blocks have different lengths")
            }
            Self::OutputLengthMismatch => {
                write!(f, "output length does not match source block length")
            }
            Self::ScratchBufferTooSmall { required, provided } => {
                write!(
                    f,
                    "scratch buffer too small: required {required}, provided {provided}"
                )
            }
            Self::NonFiniteInput { source, index } => {
                write!(
                    f,
                    "{source:?} source contains a non-finite sample at index {index}"
                )
            }
            Self::NonFiniteOutput { index } => {
                write!(f, "mixed output is non-finite at index {index}")
            }
        }
    }
}

impl std::error::Error for MixError {}

/// Identity of an input to the linear mixer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Psg,
    Fm,
}

/// Deterministic measurements for one successfully mixed block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixReport {
    pub start_frame: u64,
    pub sample_rate_hz: u32,
    pub frames: usize,
    /// Peak absolute PSG input before its configured gain.
    pub psg_peak: f32,
    /// Peak absolute FM input before its configured gain.
    pub fm_peak: f32,
    pub mixed_peak: f32,
    pub mixed_rms: f32,
}

/// Mixes optional PSG/FM mono blocks into output without allocation.
///
/// Present sources must have identical start frame, sample rate and frame
/// count. The output length must equal that count. Validation and finite-value
/// preflight complete before the first output write, so errors leave output
/// unchanged. The function performs linear summation and does not clamp,
/// normalize, compress, filter, or resample.
///
/// This is a host/DSP operation: never call it from a chip tick or CHRONOS
/// transition. Source buffers should be prepared at a non-real-time boundary.
pub fn mix_aligned_mono_into(
    psg: Option<AudioBlock<'_>>,
    fm: Option<AudioBlock<'_>>,
    gains: MixGains,
    output: &mut [f32],
) -> Result<MixReport, MixError> {
    if !gains.psg.is_finite()
        || !gains.fm.is_finite()
        || !gains.master.is_finite()
        || gains.psg < 0.0
        || gains.fm < 0.0
        || gains.master < 0.0
    {
        return Err(MixError::InvalidGain);
    }

    let reference = psg.or(fm).ok_or(MixError::NoSources)?;
    if output.len() != reference.samples.len() {
        return Err(MixError::OutputLengthMismatch);
    }

    if let Some(other) = fm {
        if other.start_frame != reference.start_frame
            || other.sample_rate_hz != reference.sample_rate_hz
        {
            return Err(MixError::TimelineMismatch);
        }
        if other.samples.len() != reference.samples.len() {
            return Err(MixError::SampleCountMismatch);
        }
    }

    if let Some(source) = psg {
        if source.start_frame != reference.start_frame
            || source.sample_rate_hz != reference.sample_rate_hz
        {
            return Err(MixError::TimelineMismatch);
        }
        if source.samples.len() != reference.samples.len() {
            return Err(MixError::SampleCountMismatch);
        }
    }

    let mut psg_peak = 0.0_f32;
    let mut fm_peak = 0.0_f32;
    let mut mixed_peak = 0.0_f32;
    let mut sum_squares = 0.0_f64;

    // Preflight ensures no partial output mutation on invalid input/overflow.
    for (index, _) in output.iter().enumerate() {
        let psg_sample = if let Some(source) = psg {
            let sample = source.samples[index];
            if !sample.is_finite() {
                return Err(MixError::NonFiniteInput {
                    source: Source::Psg,
                    index,
                });
            }
            psg_peak = psg_peak.max(sample.abs());
            sample * gains.psg
        } else {
            0.0
        };

        let fm_sample = if let Some(source) = fm {
            let sample = source.samples[index];
            if !sample.is_finite() {
                return Err(MixError::NonFiniteInput {
                    source: Source::Fm,
                    index,
                });
            }
            fm_peak = fm_peak.max(sample.abs());
            sample * gains.fm
        } else {
            0.0
        };

        let mixed = (psg_sample + fm_sample) * gains.master;
        if !mixed.is_finite() {
            return Err(MixError::NonFiniteOutput { index });
        }
        mixed_peak = mixed_peak.max(mixed.abs());
        sum_squares += f64::from(mixed) * f64::from(mixed);
    }

    for (index, destination) in output.iter_mut().enumerate() {
        let psg_sample = psg.map_or(0.0, |source| source.samples[index] * gains.psg);
        let fm_sample = fm.map_or(0.0, |source| source.samples[index] * gains.fm);
        *destination = (psg_sample + fm_sample) * gains.master;
    }

    let mixed_rms = if output.is_empty() {
        0.0
    } else {
        (sum_squares / output.len() as f64).sqrt() as f32
    };

    Ok(MixReport {
        start_frame: reference.start_frame,
        sample_rate_hz: reference.sample_rate_hz,
        frames: output.len(),
        psg_peak,
        fm_peak,
        mixed_peak,
        mixed_rms,
    })
}

/// Mixes aligned sources using caller-owned staging storage.
///
/// This variant performs the sample arithmetic once. It writes into
/// `staging`, validates every result, and copies to `output` only after the
/// entire block succeeds. A failed call may alter the staging prefix but
/// leaves the externally visible output unchanged. The caller should reuse a
/// preallocated staging buffer on the host audio path.
pub fn mix_aligned_mono_into_with_scratch(
    psg: Option<AudioBlock<'_>>,
    fm: Option<AudioBlock<'_>>,
    gains: MixGains,
    staging: &mut [f32],
    output: &mut [f32],
) -> Result<MixReport, MixError> {
    if !gains.psg.is_finite()
        || !gains.fm.is_finite()
        || !gains.master.is_finite()
        || gains.psg < 0.0
        || gains.fm < 0.0
        || gains.master < 0.0
    {
        return Err(MixError::InvalidGain);
    }

    let reference = psg.or(fm).ok_or(MixError::NoSources)?;
    if output.len() != reference.samples.len() {
        return Err(MixError::OutputLengthMismatch);
    }
    if staging.len() < reference.samples.len() {
        return Err(MixError::ScratchBufferTooSmall {
            required: reference.samples.len(),
            provided: staging.len(),
        });
    }

    if let Some(other) = fm {
        if other.start_frame != reference.start_frame
            || other.sample_rate_hz != reference.sample_rate_hz
        {
            return Err(MixError::TimelineMismatch);
        }
        if other.samples.len() != reference.samples.len() {
            return Err(MixError::SampleCountMismatch);
        }
    }
    if let Some(source) = psg {
        if source.start_frame != reference.start_frame
            || source.sample_rate_hz != reference.sample_rate_hz
        {
            return Err(MixError::TimelineMismatch);
        }
        if source.samples.len() != reference.samples.len() {
            return Err(MixError::SampleCountMismatch);
        }
    }

    let mut psg_peak = 0.0_f32;
    let mut fm_peak = 0.0_f32;
    let mut mixed_peak = 0.0_f32;
    let mut sum_squares = 0.0_f64;

    for index in 0..reference.samples.len() {
        let psg_sample = if let Some(source) = psg {
            let sample = source.samples[index];
            if !sample.is_finite() {
                return Err(MixError::NonFiniteInput {
                    source: Source::Psg,
                    index,
                });
            }
            psg_peak = psg_peak.max(sample.abs());
            sample * gains.psg
        } else {
            0.0
        };

        let fm_sample = if let Some(source) = fm {
            let sample = source.samples[index];
            if !sample.is_finite() {
                return Err(MixError::NonFiniteInput {
                    source: Source::Fm,
                    index,
                });
            }
            fm_peak = fm_peak.max(sample.abs());
            sample * gains.fm
        } else {
            0.0
        };

        let mixed = (psg_sample + fm_sample) * gains.master;
        if !mixed.is_finite() {
            return Err(MixError::NonFiniteOutput { index });
        }
        staging[index] = mixed;
        mixed_peak = mixed_peak.max(mixed.abs());
        sum_squares += f64::from(mixed) * f64::from(mixed);
    }

    output.copy_from_slice(&staging[..reference.samples.len()]);
    let frames = reference.samples.len();
    let mixed_rms = if frames == 0 {
        0.0
    } else {
        (sum_squares / frames as f64).sqrt() as f32
    };

    Ok(MixReport {
        start_frame: reference.start_frame,
        sample_rate_hz: reference.sample_rate_hz,
        frames,
        psg_peak,
        fm_peak,
        mixed_peak,
        mixed_rms,
    })
}

/// Relative linear amplitude for each SN76489 attenuation code.
///
/// Codes 0..=14 are spaced by 2 dB. Code 15 is the hardware off state.
/// These values are normalized to full-scale code 0; they are not an
/// absolute board-output calibration or a PCM master gain.
pub const SN76489_ATTENUATION_2DB_GAIN: [f32; 16] = [
    1.0,
    0.794_328_2,
    0.630_957_37,
    0.501_187_2,
    0.398_107_17,
    0.316_227_76,
    0.251_188_64,
    0.199_526_24,
    0.158_489_32,
    0.125_892_53,
    0.1,
    0.079_432_82,
    0.063_095_73,
    0.050_118_722,
    0.039_810_717,
    0.0,
];

/// Ares v148 Master System PSG attenuation table, rounded to f32.
///
/// Ares computes `pow(2, level * -2.0 / 6.0)` in its SMS PSG source.
/// This is intentionally separate from the mathematically exact 2 dB table
/// above because the two curves differ slightly.
pub const ARES_V148_SN76489_ATTENUATION_GAIN: [f32; 16] = [
    1.0,
    0.793_700_5,
    0.629_960_54,
    0.5,
    0.396_850_26,
    0.314_980_27,
    0.25,
    0.198_425_13,
    0.157_490_13,
    0.125,
    0.099_212_565,
    0.078_745_07,
    0.0625,
    0.049_606_282,
    0.039_372_534,
    0.0,
];

/// Caller-supplied low/high output values for one PSG channel and attenuation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsgChannelTransfer {
    low: [f32; 16],
    high: [f32; 16],
}

impl PsgChannelTransfer {
    /// Creates a channel transfer table without assuming output polarity or scale.
    pub fn new(low: [f32; 16], high: [f32; 16]) -> Result<Self, MixError> {
        if low
            .iter()
            .chain(high.iter())
            .any(|value| !value.is_finite())
        {
            return Err(MixError::InvalidTransfer);
        }
        Ok(Self { low, high })
    }

    /// Builds a channel table using the documented 2 dB SN76489 attenuation
    /// steps while leaving the absolute low/high output levels to the caller.
    ///
    /// The caller supplies the channel's low and high values at attenuation
    /// code 0. Codes 1..=14 scale those values by the relative attenuation
    /// table; code 15 maps both states to silence. No board gain or polarity is
    /// inferred.
    pub fn from_sn76489_2db_attenuation(
        low_full_scale: f32,
        high_full_scale: f32,
    ) -> Result<Self, MixError> {
        let mut low = [0.0_f32; 16];
        let mut high = [0.0_f32; 16];

        for ((low_value, high_value), gain) in low
            .iter_mut()
            .zip(high.iter_mut())
            .zip(SN76489_ATTENUATION_2DB_GAIN)
        {
            *low_value = low_full_scale * gain;
            *high_value = high_full_scale * gain;
        }

        Self::new(low, high)
    }

    fn value(self, high: bool, attenuation: u8) -> f32 {
        if high {
            self.high[usize::from(attenuation)]
        } else {
            self.low[usize::from(attenuation)]
        }
    }
}

/// Explicit four-channel digital-to-source transfer profile for the PSG.
///
/// This is a caller-supplied model boundary, not a built-in SMS electrical
/// calibration. Low and high logical states may map to any finite values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsgOutputTransfer {
    channels: [PsgChannelTransfer; 4],
}

impl PsgOutputTransfer {
    /// Creates a transfer profile from four independently specified channels.
    pub const fn new(channels: [PsgChannelTransfer; 4]) -> Self {
        Self { channels }
    }

    /// Source-level Ares v148 Master System PSG normalization.
    ///
    /// Ares sums the four channel values and divides by four. Each channel
    /// therefore contributes at most 0.25, with the Ares-specific attenuation
    /// curve and silence for either a low logic output or attenuation code 15.
    /// This matches the pre-filter mono source sample, not a measured board
    /// voltage or the final host-resampled PCM.
    pub fn ares_v148_master_system() -> Self {
        let mut high = [0.0_f32; 16];
        for (destination, gain) in high.iter_mut().zip(ARES_V148_SN76489_ATTENUATION_GAIN) {
            *destination = 0.25 * gain;
        }
        let channel = PsgChannelTransfer {
            low: [0.0; 16],
            high,
        };
        Self::new([channel; 4])
    }

    /// Unipolar exact 2 dB SN76489 attenuation curve (0.0 low, +0.25 full-scale high per channel).
    pub fn sn76489_2db_unipolar() -> Self {
        let mut high = [0.0_f32; 16];
        for (destination, gain) in high.iter_mut().zip(SN76489_ATTENUATION_2DB_GAIN) {
            *destination = 0.25 * gain;
        }
        let channel = PsgChannelTransfer {
            low: [0.0; 16],
            high,
        };
        Self::new([channel; 4])
    }

    /// Bipolar exact 2 dB SN76489 attenuation curve (-0.25 low, +0.25 high per channel, zero DC offset).
    pub fn sn76489_2db_bipolar() -> Self {
        let mut low = [0.0_f32; 16];
        let mut high = [0.0_f32; 16];
        for ((low_dst, high_dst), gain) in low
            .iter_mut()
            .zip(high.iter_mut())
            .zip(SN76489_ATTENUATION_2DB_GAIN)
        {
            *low_dst = -0.25 * gain;
            *high_dst = 0.25 * gain;
        }
        let channel = PsgChannelTransfer { low, high };
        Self::new([channel; 4])
    }

    /// Returns a copy of this transfer profile with any disabled PSG channels
    /// muted (mapped to 0.0). Purely host-side DSP; never alters PSG chip state.
    pub fn with_channel_mask(mut self, enabled: [bool; 4]) -> Self {
        let silent = PsgChannelTransfer {
            low: [0.0; 16],
            high: [0.0; 16],
        };
        for (channel, is_enabled) in enabled.iter().copied().enumerate() {
            if !is_enabled {
                self.channels[channel] = silent;
            }
        }
        self
    }
}

/// Deterministic metrics for one converted PSG source block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsgAdapterReport {
    pub frames: usize,
    pub peak: f32,
    pub rms: f32,
}

/// Converts logical PSG snapshots to a mono source using an explicit transfer.
///
/// The transfer is provided by the caller; no unipolarity, absolute amplitude,
/// board revision, filter, or attenuation-to-voltage assumption is embedded.
/// The entire block is validated before output is mutated.
pub fn adapt_psg_digital_into(
    input: &[PsgDigitalFrame],
    transfer: PsgOutputTransfer,
    output: &mut [f32],
) -> Result<PsgAdapterReport, MixError> {
    if output.len() != input.len() {
        return Err(MixError::OutputLengthMismatch);
    }

    let mut peak = 0.0_f32;
    let mut sum_squares = 0.0_f64;
    for (index, frame) in input.iter().enumerate() {
        let mut sample = 0.0_f32;
        for (channel, (level, attenuation)) in frame
            .channel_logic_levels
            .iter()
            .zip(frame.attenuation.iter())
            .enumerate()
        {
            if *attenuation > 15 {
                return Err(MixError::InvalidAttenuation {
                    channel,
                    value: *attenuation,
                });
            }
            sample += transfer.channels[channel].value(*level, *attenuation);
        }
        if !sample.is_finite() {
            return Err(MixError::NonFiniteOutput { index });
        }
        peak = peak.max(sample.abs());
        sum_squares += f64::from(sample) * f64::from(sample);
    }

    for (destination, frame) in output.iter_mut().zip(input.iter()) {
        let mut sample = 0.0_f32;
        for (channel, (level, attenuation)) in frame
            .channel_logic_levels
            .iter()
            .zip(frame.attenuation.iter())
            .enumerate()
        {
            sample += transfer.channels[channel].value(*level, *attenuation);
        }
        *destination = sample;
    }

    let rms = if output.is_empty() {
        0.0
    } else {
        (sum_squares / output.len() as f64).sqrt() as f32
    };
    Ok(PsgAdapterReport {
        frames: output.len(),
        peak,
        rms,
    })
}

/// Single-pass staged PSG adapter for private pipeline scratch storage.
///
/// Validates attenuation and finiteness while writing directly into `staging`.
/// On error, the staging prefix may be partially written; callers must keep
/// `staging` private until the enclosing pipeline commits.
fn adapt_psg_digital_into_staged(
    input: &[PsgDigitalFrame],
    transfer: PsgOutputTransfer,
    staging: &mut [f32],
) -> Result<PsgAdapterReport, MixError> {
    if staging.len() != input.len() {
        return Err(MixError::OutputLengthMismatch);
    }

    let c0 = &transfer.channels[0];
    let c1 = &transfer.channels[1];
    let c2 = &transfer.channels[2];
    let c3 = &transfer.channels[3];

    let mut peak = 0.0_f32;
    let mut sum_squares = 0.0_f64;
    for (index, (destination, frame)) in staging.iter_mut().zip(input.iter()).enumerate() {
        let a0 = frame.attenuation[0];
        let a1 = frame.attenuation[1];
        let a2 = frame.attenuation[2];
        let a3 = frame.attenuation[3];
        if (a0 | a1 | a2 | a3) > 15 {
            for (channel, value) in frame.attenuation.iter().copied().enumerate() {
                if value > 15 {
                    return Err(MixError::InvalidAttenuation { channel, value });
                }
            }
        }
        let sample = c0.value(frame.channel_logic_levels[0], a0)
            + c1.value(frame.channel_logic_levels[1], a1)
            + c2.value(frame.channel_logic_levels[2], a2)
            + c3.value(frame.channel_logic_levels[3], a3);
        if !sample.is_finite() {
            return Err(MixError::NonFiniteOutput { index });
        }
        *destination = sample;
        peak = peak.max(sample.abs());
        sum_squares += f64::from(sample) * f64::from(sample);
    }

    let rms = if staging.is_empty() {
        0.0
    } else {
        (sum_squares / staging.len() as f64).sqrt() as f32
    };
    Ok(PsgAdapterReport {
        frames: staging.len(),
        peak,
        rms,
    })
}

/// Exact rational sample-rate ratio. Numerator and denominator describe
/// samples per second; they are not floating-point approximations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalRate {
    numerator: u64,
    denominator: u64,
}

impl RationalRate {
    /// Creates a positive rational rate and reduces it to lowest terms.
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, ResamplerError> {
        if numerator == 0 || denominator == 0 {
            return Err(ResamplerError::InvalidRate);
        }
        let divisor = gcd_u64(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub const fn numerator(self) -> u64 {
        self.numerator
    }

    pub const fn denominator(self) -> u64 {
        self.denominator
    }
}

/// Errors from the caller-configured rational FIR resampler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResamplerError {
    InvalidRate,
    EmptyFilter,
    InvalidCoefficients,
    ArithmeticOverflow,
    OutputBufferTooSmall { required: usize, provided: usize },
    NonFiniteInput { index: usize },
    NonFiniteOutput { index: usize },
}

impl fmt::Display for ResamplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRate => write!(f, "resampler rates must be positive"),
            Self::EmptyFilter => write!(f, "resampler requires at least one tap and phase"),
            Self::InvalidCoefficients => write!(f, "resampler coefficients must be finite"),
            Self::ArithmeticOverflow => write!(f, "resampler rational arithmetic overflowed"),
            Self::OutputBufferTooSmall { required, provided } => write!(
                f,
                "resampler output buffer is too small: need {required}, have {provided}"
            ),
            Self::NonFiniteInput { index } => {
                write!(f, "resampler input is non-finite at index {index}")
            }
            Self::NonFiniteOutput { index } => {
                write!(f, "resampler output is non-finite at index {index}")
            }
        }
    }
}

impl std::error::Error for ResamplerError {}

/// Metrics for one successfully processed resampler input block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResamplerReport {
    pub input_frames: usize,
    pub output_frames: usize,
}

/// Stateful rational-rate FIR resampler with caller-supplied phase coefficients.
///
/// Coefficients are indexed as [fractional_phase][tap], with tap zero applied
/// to the newest input sample. The phase bank, passband, stopband, gain and
/// window are caller decisions; this type does not invent an SMS filter.
///
/// The rational phase accumulator and FIR history are persistent state.
/// Processing the same input as one block or multiple consecutive chunks
/// produces the same output sequence. Startup history is zero-padded. This is
/// a causal FIR interface; callers must supply a bank designed for their
/// source/destination ratio and desired response before treating its output as
/// production-quality anti-aliased PCM.
///
/// The implementation allocates no memory and takes no locks. The caller owns
/// the coefficient bank and output buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RationalFirResampler<const TAPS: usize, const PHASES: usize> {
    coefficients: [[f32; TAPS]; PHASES],
    /// Doubled ring buffer so `history.as_flattened()[history_pos..history_pos + history_len]`
    /// is always a contiguous newest-to-oldest slice without per-sample `copy_within`.
    history: [[f32; TAPS]; 2],
    history_pos: usize,
    history_len: usize,
    /// Signed distance from the current input sample to the next output time,
    /// in units of 1 / step_den input frames.
    next_output_offset_num: i128,
    /// Input frames per output frame = step_num / step_den.
    step_num: i128,
    step_den: i128,
    has_input_sample: bool,
}

impl<const TAPS: usize, const PHASES: usize> RationalFirResampler<TAPS, PHASES> {
    /// Creates a resampler for exact rational source and destination rates.
    ///
    /// For example, a source clock of 3,579,545 / 16 samples per second is
    /// represented by RationalRate::new(3_579_545, 16), without rounding it
    /// to an integer or floating-point clock.
    pub fn new(
        source_rate: RationalRate,
        output_rate: RationalRate,
        coefficients: [[f32; TAPS]; PHASES],
    ) -> Result<Self, ResamplerError> {
        if TAPS == 0 || PHASES == 0 {
            return Err(ResamplerError::EmptyFilter);
        }
        if coefficients
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
        {
            return Err(ResamplerError::InvalidCoefficients);
        }

        let raw_step_num = u128::from(source_rate.numerator)
            .checked_mul(u128::from(output_rate.denominator))
            .ok_or(ResamplerError::ArithmeticOverflow)?;
        let raw_step_den = u128::from(source_rate.denominator)
            .checked_mul(u128::from(output_rate.numerator))
            .ok_or(ResamplerError::ArithmeticOverflow)?;
        let divisor = gcd_u128(raw_step_num, raw_step_den);

        let step_num = i128::try_from(raw_step_num / divisor)
            .map_err(|_| ResamplerError::ArithmeticOverflow)?;
        let step_den = i128::try_from(raw_step_den / divisor)
            .map_err(|_| ResamplerError::ArithmeticOverflow)?;

        Ok(Self {
            coefficients,
            history: [[0.0; TAPS]; 2],
            history_pos: 0,
            history_len: 0,
            next_output_offset_num: 0,
            step_num,
            step_den,
            has_input_sample: false,
        })
    }

    /// Returns the exact number of output frames required for an input block.
    /// The query does not mutate phase or filter history.
    pub fn required_output_frames(&self, input_frames: usize) -> Result<usize, ResamplerError> {
        let mut offset = self.next_output_offset_num;
        let mut has_input_sample = self.has_input_sample;
        let mut required = 0_usize;

        for _ in 0..input_frames {
            if has_input_sample {
                offset = offset
                    .checked_sub(self.step_den)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
            } else {
                has_input_sample = true;
            }

            while offset <= 0 {
                required = required
                    .checked_add(1)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
                offset = offset
                    .checked_add(self.step_num)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
            }
        }

        Ok(required)
    }
    /// Processes a block into caller-owned storage.
    ///
    /// The output may be larger than required; only the returned prefix is
    /// written. Capacity, input finiteness and every computed output are
    /// preflighted on a copy of the state, so errors leave both this resampler
    /// and the caller's output buffer unchanged.
    pub fn process_into(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<ResamplerReport, ResamplerError> {
        let required = self.required_output_frames(input.len())?;
        if output.len() < required {
            return Err(ResamplerError::OutputBufferTooSmall {
                required,
                provided: output.len(),
            });
        }

        let mut preflight = *self;
        preflight.process_inner(input, &mut [], false)?;

        let output_frames = self.process_inner(input, &mut output[..required], true)?;
        Ok(ResamplerReport {
            input_frames: input.len(),
            output_frames,
        })
    }

    /// Processes into caller-owned staging storage in one pass.
    ///
    /// This is intentionally private: callers must run it on a copy of the
    /// resampler and write only to disposable scratch storage. If processing
    /// fails, that copy and scratch prefix may be partially changed, while the
    /// owning pipeline state and externally visible output remain untouched.
    fn process_into_staged(
        &mut self,
        input: &[f32],
        staging: &mut [f32],
    ) -> Result<ResamplerReport, ResamplerError> {
        // Capacity is checked at the exact emission point inside process_inner,
        // avoiding a separate input traversal to count the output frames.
        let output_frames = self.process_inner(input, staging, true)?;
        Ok(ResamplerReport {
            input_frames: input.len(),
            output_frames,
        })
    }

    fn process_inner(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        write_output: bool,
    ) -> Result<usize, ResamplerError> {
        // Fast i64 path when rates and phase multiplication fit without overflow
        // (covers all standard audio rates and avoids i128 software division).
        let can_use_i64 = self.step_num <= (i64::MAX / 4) as i128
            && self.step_den <= (i64::MAX / (PHASES.max(1) as i64).saturating_mul(4)) as i128
            && self.next_output_offset_num.abs() <= (i64::MAX / 4) as i128;

        if can_use_i64 {
            return self.process_inner_i64(input, output, write_output);
        }

        let mut output_index = 0_usize;

        for (input_index, sample) in input.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(ResamplerError::NonFiniteInput { index: input_index });
            }

            if self.has_input_sample {
                self.next_output_offset_num = self
                    .next_output_offset_num
                    .checked_sub(self.step_den)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
            } else {
                self.has_input_sample = true;
            }

            self.history_pos = if self.history_pos == 0 {
                TAPS - 1
            } else {
                self.history_pos - 1
            };
            self.history[0][self.history_pos] = sample;
            self.history[1][self.history_pos] = sample;
            self.history_len = self.history_len.saturating_add(1).min(TAPS);

            // Emit every output whose timestamp is now reachable. A negative
            // offset is the fractional delay from this newest input sample
            // back to the requested output time.
            while self.next_output_offset_num <= 0 {
                let delay = self
                    .next_output_offset_num
                    .checked_neg()
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
                let phase_numerator = delay
                    .checked_mul(PHASES as i128)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
                let phase = usize::try_from(phase_numerator / self.step_den)
                    .map_err(|_| ResamplerError::ArithmeticOverflow)?
                    .min(PHASES - 1);

                let flat = self.history.as_flattened();
                let window = &flat[self.history_pos..self.history_pos + self.history_len];
                let coeffs = &self.coefficients[phase][..self.history_len];
                let mut value = 0.0_f32;
                for (&history_sample, &coefficient) in window.iter().zip(coeffs.iter()) {
                    value += history_sample * coefficient;
                }
                if !value.is_finite() {
                    return Err(ResamplerError::NonFiniteOutput {
                        index: output_index,
                    });
                }
                let next_output_index = output_index
                    .checked_add(1)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
                if write_output {
                    if output_index >= output.len() {
                        return Err(ResamplerError::OutputBufferTooSmall {
                            required: next_output_index,
                            provided: output.len(),
                        });
                    }
                    output[output_index] = value;
                }
                output_index = next_output_index;
                self.next_output_offset_num = self
                    .next_output_offset_num
                    .checked_add(self.step_num)
                    .ok_or(ResamplerError::ArithmeticOverflow)?;
            }
        }

        Ok(output_index)
    }

    fn process_inner_i64(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        write_output: bool,
    ) -> Result<usize, ResamplerError> {
        let mut output_index = 0_usize;
        let step_num = self.step_num as i64;
        let step_den = self.step_den as i64;
        let mut offset = self.next_output_offset_num as i64;
        let mut pos = self.history_pos;
        let mut len = self.history_len;
        let mut has_input_sample = self.has_input_sample;
        let phases_i64 = PHASES as i64;

        for (input_index, sample) in input.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(ResamplerError::NonFiniteInput { index: input_index });
            }

            if has_input_sample {
                offset -= step_den;
            } else {
                has_input_sample = true;
            }

            pos = if pos == 0 { TAPS - 1 } else { pos - 1 };
            self.history[0][pos] = sample;
            self.history[1][pos] = sample;
            if len < TAPS {
                len += 1;
            }

            while offset <= 0 {
                let delay = -offset;
                let phase = ((delay * phases_i64) / step_den).min(phases_i64 - 1) as usize;
                let flat = self.history.as_flattened();
                let window = &flat[pos..pos + len];
                let coeffs = &self.coefficients[phase][..len];
                let mut value = 0.0_f32;
                for (&history_sample, &coefficient) in window.iter().zip(coeffs.iter()) {
                    value += history_sample * coefficient;
                }
                if !value.is_finite() {
                    return Err(ResamplerError::NonFiniteOutput {
                        index: output_index,
                    });
                }
                let next_output_index = output_index + 1;
                if write_output {
                    if output_index >= output.len() {
                        return Err(ResamplerError::OutputBufferTooSmall {
                            required: next_output_index,
                            provided: output.len(),
                        });
                    }
                    output[output_index] = value;
                }
                output_index = next_output_index;
                offset += step_num;
            }
        }

        self.next_output_offset_num = i128::from(offset);
        self.history_pos = pos;
        self.history_len = len;
        self.has_input_sample = has_input_sample;
        Ok(output_index)
    }
}

const fn gcd_u64(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

const fn gcd_u128(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// Configuration errors for the caller-selected post-chip analog stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogStageError {
    InvalidSampleRate,
    InvalidHighPassCutoff,
    InvalidLowPassCutoff,
    InvalidSoftClipKnee,
    OutputLengthMismatch,
    NonFiniteInput { index: usize },
    NonFiniteOutput { index: usize },
}

impl fmt::Display for AnalogStageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for AnalogStageError {}

/// Caller-selected one-pole post-chip conditioning parameters.
///
/// Cutoffs and knee are intentionally explicit. The suggested SMS board values
/// in the supplied proposal are not treated as measured hardware constants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogStageConfig {
    sample_rate_hz: u32,
    high_pass_coefficient: Option<f32>,
    low_pass_coefficient: Option<f32>,
    soft_clip_knee: Option<f32>,
}

impl AnalogStageConfig {
    /// Builds stable first-order RC coefficients from explicit cutoff values.
    ///
    /// The high-pass coefficient is exp(-2*pi*fc/fs) and the low-pass
    /// coefficient is 1-exp(-2*pi*fc/fs).
    pub fn new(
        sample_rate_hz: u32,
        high_pass_cutoff_hz: Option<f32>,
        low_pass_cutoff_hz: Option<f32>,
        soft_clip_knee: Option<f32>,
    ) -> Result<Self, AnalogStageError> {
        if sample_rate_hz == 0 {
            return Err(AnalogStageError::InvalidSampleRate);
        }
        let nyquist = sample_rate_hz as f32 * 0.5;
        let high_pass_coefficient = match high_pass_cutoff_hz {
            Some(cutoff) if cutoff.is_finite() && cutoff > 0.0 && cutoff < nyquist => {
                Some((-core::f32::consts::TAU * cutoff / sample_rate_hz as f32).exp())
            }
            Some(_) => return Err(AnalogStageError::InvalidHighPassCutoff),
            None => None,
        };
        let low_pass_coefficient = match low_pass_cutoff_hz {
            Some(cutoff) if cutoff.is_finite() && cutoff > 0.0 && cutoff < nyquist => {
                Some(1.0 - (-core::f32::consts::TAU * cutoff / sample_rate_hz as f32).exp())
            }
            Some(_) => return Err(AnalogStageError::InvalidLowPassCutoff),
            None => None,
        };
        if soft_clip_knee.is_some_and(|knee| !knee.is_finite() || knee <= 0.0) {
            return Err(AnalogStageError::InvalidSoftClipKnee);
        }

        Ok(Self {
            sample_rate_hz,
            high_pass_coefficient,
            low_pass_coefficient,
            soft_clip_knee,
        })
    }

    pub const fn sample_rate_hz(self) -> u32 {
        self.sample_rate_hz
    }
}

/// Stateful, copyable and allocation-free post-chip conditioning stage.
///
/// It is designed to run on already reconstructed/resampled samples, not on
/// CHRONOS transitions or individual PSG clocks. The rational soft clip is a
/// generic bounded transfer (x / (1 + |x| / knee)), not a claim about the
/// exact transistor transfer of a particular SMS motherboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmsAnalogStage {
    config: AnalogStageConfig,
    high_pass_previous_input: f32,
    high_pass_previous_output: f32,
    low_pass_previous_output: f32,
}

impl SmsAnalogStage {
    pub const fn new(config: AnalogStageConfig) -> Self {
        Self {
            config,
            high_pass_previous_input: 0.0,
            high_pass_previous_output: 0.0,
            low_pass_previous_output: 0.0,
        }
    }

    pub const fn config(self) -> AnalogStageConfig {
        self.config
    }

    /// Clears filter history without changing the selected coefficients.
    pub fn reset(&mut self) {
        self.high_pass_previous_input = 0.0;
        self.high_pass_previous_output = 0.0;
        self.low_pass_previous_output = 0.0;
    }

    /// Processes one finite sample and commits state only on success.
    pub fn process_sample(&mut self, input: f32) -> Result<f32, AnalogStageError> {
        if !input.is_finite() {
            return Err(AnalogStageError::NonFiniteInput { index: 0 });
        }
        let mut next = *self;
        let output = next.process_unchecked(input);
        if !output.is_finite() {
            return Err(AnalogStageError::NonFiniteOutput { index: 0 });
        }
        *self = next;
        Ok(output)
    }

    /// Processes a complete block with no allocation and no partial mutation.
    ///
    /// Both the filter state and destination remain unchanged if any input or
    /// computed output is non-finite, or if the destination length is wrong.
    pub fn process_into(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), AnalogStageError> {
        if output.len() != input.len() {
            return Err(AnalogStageError::OutputLengthMismatch);
        }

        let mut preflight = *self;
        for (index, sample) in input.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(AnalogStageError::NonFiniteInput { index });
            }
            if !preflight.process_unchecked(sample).is_finite() {
                return Err(AnalogStageError::NonFiniteOutput { index });
            }
        }

        let mut committed = *self;
        for (destination, sample) in output.iter_mut().zip(input.iter().copied()) {
            *destination = committed.process_unchecked(sample);
        }
        *self = committed;
        Ok(())
    }

    /// Processes into disposable staging storage in one pass.
    ///
    /// The caller must invoke this on a copied stage and keep the destination
    /// private until the enclosing pipeline commits. On failure, this stage
    /// copy and staging buffer may be partially changed.
    fn process_into_staged(
        &mut self,
        input: &[f32],
        staging: &mut [f32],
    ) -> Result<(), AnalogStageError> {
        if staging.len() != input.len() {
            return Err(AnalogStageError::OutputLengthMismatch);
        }

        for (index, (destination, sample)) in
            staging.iter_mut().zip(input.iter().copied()).enumerate()
        {
            if !sample.is_finite() {
                return Err(AnalogStageError::NonFiniteInput { index });
            }
            let value = self.process_unchecked(sample);
            if !value.is_finite() {
                return Err(AnalogStageError::NonFiniteOutput { index });
            }
            *destination = value;
        }
        Ok(())
    }

    fn process_unchecked(&mut self, input: f32) -> f32 {
        let high_passed = if let Some(coefficient) = self.config.high_pass_coefficient {
            let output = input - self.high_pass_previous_input
                + coefficient * self.high_pass_previous_output;
            self.high_pass_previous_input = input;
            self.high_pass_previous_output = output;
            output
        } else {
            input
        };

        let low_passed = if let Some(coefficient) = self.config.low_pass_coefficient {
            let output = self.low_pass_previous_output
                + coefficient * (high_passed - self.low_pass_previous_output);
            self.low_pass_previous_output = output;
            output
        } else {
            high_passed
        };

        if let Some(knee) = self.config.soft_clip_knee {
            low_passed / (1.0 + low_passed.abs() / knee)
        } else {
            low_passed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_resampler() -> RationalFirResampler<2, 2> {
        RationalFirResampler::new(
            RationalRate::new(3, 1).unwrap(),
            RationalRate::new(2, 1).unwrap(),
            [[1.0, 0.0], [0.5, 0.5]],
        )
        .unwrap()
    }

    #[test]
    fn rational_fir_resampler_preserves_fractional_phase() {
        let mut resampler = test_resampler();
        let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut output = [0.0; 4];

        let report = resampler.process_into(&input, &mut output).unwrap();

        assert_eq!(report.input_frames, 6);
        assert_eq!(report.output_frames, 4);
        assert_eq!(output, [1.0, 2.5, 4.0, 5.5]);
    }

    #[test]
    fn rational_fir_resampler_is_chunk_invariant() {
        let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut whole = test_resampler();
        let mut chunked = test_resampler();
        let mut whole_output = [0.0; 4];
        let mut chunked_output = [0.0; 4];

        whole.process_into(&input, &mut whole_output).unwrap();
        let first_count = chunked.required_output_frames(2).unwrap();
        let first_report = chunked
            .process_into(&input[..2], &mut chunked_output[..first_count])
            .unwrap();
        let second_count = chunked.required_output_frames(4).unwrap();
        let second_report = chunked
            .process_into(
                &input[2..],
                &mut chunked_output[first_count..first_count + second_count],
            )
            .unwrap();

        assert_eq!(first_report.output_frames + second_report.output_frames, 4);
        assert_eq!(chunked_output, whole_output);
    }

    #[test]
    fn rational_fir_resampler_staged_path_matches_atomic_public_path() {
        let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut staged = test_resampler();
        let mut atomic = test_resampler();
        let mut staged_output = [0.0; 4];
        let mut atomic_output = [0.0; 4];

        let staged_report = staged
            .process_into_staged(&input, &mut staged_output)
            .unwrap();
        let atomic_report = atomic.process_into(&input, &mut atomic_output).unwrap();

        assert_eq!(staged_report, atomic_report);
        assert_eq!(staged_output, atomic_output);
        assert_eq!(staged, atomic);
    }

    #[test]
    fn analog_stage_staged_path_matches_atomic_public_path() {
        let config = AnalogStageConfig::new(48_000, Some(20.0), Some(8_000.0), Some(2.0)).unwrap();
        let input = [0.25, -0.5, 0.75, -1.0];
        let mut staged = SmsAnalogStage::new(config);
        let mut atomic = SmsAnalogStage::new(config);
        let mut staged_output = [0.0; 4];
        let mut atomic_output = [0.0; 4];

        staged
            .process_into_staged(&input, &mut staged_output)
            .unwrap();
        atomic.process_into(&input, &mut atomic_output).unwrap();

        assert_eq!(staged_output, atomic_output);
        assert_eq!(staged, atomic);
    }

    #[test]
    fn rational_fir_resampler_interpolates_upsampled_timestamps() {
        let mut resampler = RationalFirResampler::<2, 2>::new(
            RationalRate::new(1, 1).unwrap(),
            RationalRate::new(2, 1).unwrap(),
            [[1.0, 0.0], [0.5, 0.5]],
        )
        .unwrap();
        let mut output = [0.0; 5];

        let report = resampler
            .process_into(&[1.0, 3.0, 5.0], &mut output)
            .unwrap();

        assert_eq!(report.output_frames, 5);
        assert_eq!(output, [1.0, 2.0, 3.0, 4.0, 5.0]);
    }

    #[test]
    fn rational_fir_resampler_rejects_short_output_atomically() {
        let mut resampler = test_resampler();
        let before = resampler;
        let mut output = [9.0; 1];

        assert_eq!(
            resampler.process_into(&[1.0, 2.0, 3.0], &mut output),
            Err(ResamplerError::OutputBufferTooSmall {
                required: 2,
                provided: 1
            })
        );
        assert_eq!(resampler, before);
        assert_eq!(output, [9.0]);
    }

    #[test]
    fn rational_fir_resampler_rejects_non_finite_input_atomically() {
        let mut resampler = test_resampler();
        let before = resampler;
        let mut output = [9.0; 2];

        assert_eq!(
            resampler.process_into(&[1.0, f32::NAN, 3.0], &mut output),
            Err(ResamplerError::NonFiniteInput { index: 1 })
        );
        assert_eq!(resampler, before);
        assert_eq!(output, [9.0; 2]);
    }

    #[test]
    fn rational_fir_resampler_requires_finite_coefficients() {
        assert_eq!(
            RationalFirResampler::<1, 1>::new(
                RationalRate::new(1, 1).unwrap(),
                RationalRate::new(1, 1).unwrap(),
                [[f32::NAN]],
            ),
            Err(ResamplerError::InvalidCoefficients)
        );
    }

    #[test]
    fn mixes_aligned_sources_with_explicit_gains_without_clipping() {
        let psg = [0.25, -0.5, 0.0, 0.75];
        let fm = [0.5, 0.25, -0.25, 0.0];
        let psg_block = AudioBlock::new(120, 48_000, &psg).unwrap();
        let fm_block = AudioBlock::new(120, 48_000, &fm).unwrap();
        let gains = MixGains::new(0.5, 2.0, 0.25).unwrap();
        let mut output = [99.0; 4];

        let report =
            mix_aligned_mono_into(Some(psg_block), Some(fm_block), gains, &mut output).unwrap();

        assert_eq!(output, [0.28125, 0.0625, -0.125, 0.09375]);
        assert_eq!(report.start_frame, 120);
        assert_eq!(report.sample_rate_hz, 48_000);
        assert_eq!(report.frames, 4);
        assert_eq!(report.psg_peak, 0.75);
        assert_eq!(report.fm_peak, 0.5);
        assert_eq!(report.mixed_peak, 0.28125);
    }

    #[test]
    fn scratch_mixer_matches_atomic_mixer_and_preserves_output_on_overflow() {
        let psg = [0.25, -0.5, 0.0, 0.75];
        let fm = [0.5, 0.25, -0.25, 0.0];
        let psg_block = AudioBlock::new(120, 48_000, &psg).unwrap();
        let fm_block = AudioBlock::new(120, 48_000, &fm).unwrap();
        let gains = MixGains::new(0.5, 2.0, 0.25).unwrap();
        let mut staged_output = [99.0; 4];
        let mut scratch = [0.0; 4];
        let mut atomic_output = [99.0; 4];

        let staged_report = mix_aligned_mono_into_with_scratch(
            Some(psg_block),
            Some(fm_block),
            gains,
            &mut scratch,
            &mut staged_output,
        )
        .unwrap();
        let atomic_report =
            mix_aligned_mono_into(Some(psg_block), Some(fm_block), gains, &mut atomic_output)
                .unwrap();

        assert_eq!(staged_output, atomic_output);
        assert_eq!(staged_report, atomic_report);

        let overflowing = AudioBlock::new(0, 48_000, &[1.0, f32::MAX]).unwrap();
        let mut output = [7.0, 8.0];
        let mut scratch = [0.0; 2];
        assert_eq!(
            mix_aligned_mono_into_with_scratch(
                Some(overflowing),
                None,
                MixGains::new(2.0, 0.0, 1.0).unwrap(),
                &mut scratch,
                &mut output,
            ),
            Err(MixError::NonFiniteOutput { index: 1 })
        );
        assert_eq!(output, [7.0, 8.0]);
    }

    #[test]
    fn scratch_mixer_rejects_short_scratch_before_output_mutation() {
        let psg = AudioBlock::new(0, 48_000, &[0.25, 0.5]).unwrap();
        let mut scratch = [0.0; 1];
        let mut output = [7.0, 8.0];

        assert_eq!(
            mix_aligned_mono_into_with_scratch(
                Some(psg),
                None,
                MixGains::new(1.0, 0.0, 1.0).unwrap(),
                &mut scratch,
                &mut output,
            ),
            Err(MixError::ScratchBufferTooSmall {
                required: 2,
                provided: 1
            })
        );
        assert_eq!(output, [7.0, 8.0]);
    }

    #[test]
    fn rejects_misaligned_sources_without_mutating_output() {
        let psg = AudioBlock::new(0, 48_000, &[0.25, 0.5]).unwrap();
        let fm = AudioBlock::new(1, 48_000, &[0.25, 0.5]).unwrap();
        let mut output = [7.0, 8.0];

        assert_eq!(
            mix_aligned_mono_into(
                Some(psg),
                Some(fm),
                MixGains::new(1.0, 1.0, 1.0).unwrap(),
                &mut output,
            ),
            Err(MixError::TimelineMismatch)
        );
        assert_eq!(output, [7.0, 8.0]);
    }

    #[test]
    fn rejects_different_rates_and_lengths() {
        let psg = AudioBlock::new(0, 48_000, &[0.0, 0.0]).unwrap();
        let other_rate = AudioBlock::new(0, 44_100, &[0.0, 0.0]).unwrap();
        let other_length = AudioBlock::new(0, 48_000, &[0.0]).unwrap();
        let mut output = [0.0; 2];
        let gains = MixGains::new(1.0, 1.0, 1.0).unwrap();

        assert_eq!(
            mix_aligned_mono_into(Some(psg), Some(other_rate), gains, &mut output),
            Err(MixError::TimelineMismatch)
        );
        assert_eq!(
            mix_aligned_mono_into(Some(psg), Some(other_length), gains, &mut output),
            Err(MixError::SampleCountMismatch)
        );
    }

    #[test]
    fn muted_source_does_not_change_the_other_source() {
        let psg = AudioBlock::new(0, 48_000, &[0.1, -0.2]).unwrap();
        let fm = AudioBlock::new(0, 48_000, &[0.9, 0.8]).unwrap();
        let mut psg_only = [0.0; 2];
        let mut fm_muted = [0.0; 2];

        mix_aligned_mono_into(
            Some(psg),
            None,
            MixGains::new(1.0, 0.0, 1.0).unwrap(),
            &mut psg_only,
        )
        .unwrap();
        mix_aligned_mono_into(
            Some(psg),
            Some(fm),
            MixGains::new(1.0, 0.0, 1.0).unwrap(),
            &mut fm_muted,
        )
        .unwrap();
        assert_eq!(psg_only, fm_muted);
    }

    #[test]
    fn non_finite_input_is_rejected_atomically() {
        let psg = AudioBlock::new(0, 48_000, &[0.1, f32::NAN]).unwrap();
        let mut output = [3.0, 4.0];
        let result = mix_aligned_mono_into(
            Some(psg),
            None,
            MixGains::new(1.0, 0.0, 1.0).unwrap(),
            &mut output,
        );
        assert_eq!(
            result,
            Err(MixError::NonFiniteInput {
                source: Source::Psg,
                index: 1
            })
        );
        assert_eq!(output, [3.0, 4.0]);
    }

    #[test]
    fn empty_aligned_block_is_valid_and_reports_zero_rms() {
        let psg = AudioBlock::new(0, 48_000, &[]).unwrap();
        let mut output = [];
        let report = mix_aligned_mono_into(
            Some(psg),
            None,
            MixGains::new(1.0, 0.0, 1.0).unwrap(),
            &mut output,
        )
        .unwrap();
        assert_eq!(report.frames, 0);
        assert_eq!(report.mixed_rms, 0.0);
    }

    #[test]
    fn psg_adapter_uses_explicit_low_and_high_transfer_values() {
        let channel = PsgChannelTransfer::new([-0.5; 16], [0.25; 16]).unwrap();
        let transfer = PsgOutputTransfer::new([channel; 4]);
        let frames: [sun_sms_psg::PsgDigitalOutput; 2] = [
            sun_sms_psg::PsgDigitalOutput {
                channel_logic_levels: [false, false, false, false],
                attenuation: [0; 4],
            },
            sun_sms_psg::PsgDigitalOutput {
                channel_logic_levels: [true, false, true, false],
                attenuation: [1; 4],
            },
        ];
        let mut output = [0.0; 2];

        let report = adapt_psg_digital_into(&frames, transfer, &mut output).unwrap();

        assert_eq!(output, [-2.0, -0.5]);
        assert_eq!(report.frames, 2);
        assert_eq!(report.peak, 2.0);
    }

    #[test]
    fn ares_v148_master_system_transfer_matches_source_gain_and_attenuation() {
        let transfer = PsgOutputTransfer::ares_v148_master_system();
        let frames = [
            PsgDigitalFrame {
                channel_logic_levels: [true; 4],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [true, false, false, false],
                attenuation: [1, 0, 0, 0],
            },
            PsgDigitalFrame {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [true; 4],
                attenuation: [15; 4],
            },
        ];
        let mut output = [0.0_f32; 4];

        let report = adapt_psg_digital_into(&frames, transfer, &mut output).unwrap();

        assert_eq!(output[0], 1.0);
        assert_eq!(
            output[1].to_bits(),
            (0.25 * ARES_V148_SN76489_ATTENUATION_GAIN[1]).to_bits()
        );
        assert_eq!(output[2], 0.0);
        assert_eq!(output[3], 0.0);
        assert_eq!(report.peak, 1.0);
    }

    #[test]
    fn psg_adapter_rejects_invalid_attenuation_atomically() {
        let channel = PsgChannelTransfer::new([0.0; 16], [1.0; 16]).unwrap();
        let transfer = PsgOutputTransfer::new([channel; 4]);
        let frames = [PsgDigitalFrame {
            channel_logic_levels: [true; 4],
            attenuation: [0, 1, 2, 16],
        }];
        let mut output = [7.0];

        assert_eq!(
            adapt_psg_digital_into(&frames, transfer, &mut output),
            Err(MixError::InvalidAttenuation {
                channel: 3,
                value: 16
            })
        );
        assert_eq!(output, [7.0]);
    }

    #[test]
    fn rejects_gain_overflow_without_mutating_output() {
        let psg = AudioBlock::new(0, 48_000, &[2.0]).unwrap();
        let mut output = [7.0];
        let result = mix_aligned_mono_into(
            Some(psg),
            None,
            MixGains::new(f32::MAX, 0.0, 1.0).unwrap(),
            &mut output,
        );
        assert_eq!(result, Err(MixError::NonFiniteOutput { index: 0 }));
        assert_eq!(output, [7.0]);
    }

    #[test]
    fn analog_stage_validates_explicit_configuration() {
        assert_eq!(
            AnalogStageConfig::new(0, None, None, None),
            Err(AnalogStageError::InvalidSampleRate)
        );
        assert_eq!(
            AnalogStageConfig::new(48_000, Some(24_000.0), None, None),
            Err(AnalogStageError::InvalidHighPassCutoff)
        );
        assert_eq!(
            AnalogStageConfig::new(48_000, None, Some(f32::NAN), None),
            Err(AnalogStageError::InvalidLowPassCutoff)
        );
        assert_eq!(
            AnalogStageConfig::new(48_000, None, None, Some(0.0)),
            Err(AnalogStageError::InvalidSoftClipKnee)
        );
    }
    #[test]
    fn analog_stage_dc_blocker_rejects_constant_offset_over_time() {
        let config = AnalogStageConfig::new(48_000, Some(35.0), None, None).unwrap();
        let mut stage = SmsAnalogStage::new(config);
        let mut last = 1.0;
        for _ in 0..4096 {
            last = stage.process_sample(0.5).unwrap();
        }
        assert!(last.abs() < 0.0001, "remaining DC: {last}");
    }

    #[test]
    fn analog_stage_low_pass_has_expected_first_order_impulse_shape() {
        let config = AnalogStageConfig::new(48_000, None, Some(7_500.0), None).unwrap();
        let mut stage = SmsAnalogStage::new(config);
        let mut output = [0.0; 3];
        stage.process_into(&[1.0, 0.0, 0.0], &mut output).unwrap();

        assert!(output[0] > output[1]);
        assert!(output[1] > output[2]);
        assert!(output[2] > 0.0);
    }

    #[test]
    fn analog_stage_soft_clip_is_bounded_and_preserves_small_signal_slope() {
        let config = AnalogStageConfig::new(48_000, None, None, Some(1.0)).unwrap();
        let mut stage = SmsAnalogStage::new(config);
        let small = stage.process_sample(0.001).unwrap();
        let large = stage.process_sample(10.0).unwrap();

        assert!((small - 0.001).abs() < 0.00001);
        assert!(large > 0.0 && large < 1.0);
    }

    #[test]
    fn analog_stage_is_chunk_invariant() {
        let config = AnalogStageConfig::new(48_000, Some(35.0), Some(7_500.0), Some(0.9)).unwrap();
        let mut whole = SmsAnalogStage::new(config);
        let mut chunked = SmsAnalogStage::new(config);
        let input = [0.2, 0.4, -0.1, 0.7, 0.0, -0.5];
        let mut whole_output = [0.0; 6];
        let mut chunked_output = [0.0; 6];

        whole.process_into(&input, &mut whole_output).unwrap();
        chunked
            .process_into(&input[..2], &mut chunked_output[..2])
            .unwrap();
        chunked
            .process_into(&input[2..], &mut chunked_output[2..])
            .unwrap();

        assert_eq!(chunked_output, whole_output);
        assert_eq!(chunked, whole);
    }

    #[test]
    fn analog_stage_rejects_non_finite_input_atomically() {
        let config = AnalogStageConfig::new(48_000, Some(35.0), Some(7_500.0), None).unwrap();
        let mut stage = SmsAnalogStage::new(config);
        let before = stage;
        let mut output = [8.0, 9.0];

        assert_eq!(
            stage.process_into(&[0.25, f32::NAN], &mut output),
            Err(AnalogStageError::NonFiniteInput { index: 1 })
        );
        assert_eq!(stage, before);
        assert_eq!(output, [8.0, 9.0]);
    }

    #[test]
    fn analog_stage_rejects_wrong_output_length_without_mutation() {
        let config = AnalogStageConfig::new(48_000, Some(35.0), None, None).unwrap();
        let mut stage = SmsAnalogStage::new(config);
        let before = stage;
        let mut output = [8.0];

        assert_eq!(
            stage.process_into(&[0.25, 0.5], &mut output),
            Err(AnalogStageError::OutputLengthMismatch)
        );
        assert_eq!(stage, before);
        assert_eq!(output, [8.0]);
    }
}

/// Errors returned while expanding a mono stream to interleaved stereo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoExpandError {
    OutputLengthOverflow,
    OutputLengthMismatch { expected: usize, actual: usize },
    NonFiniteInput { index: usize },
}

impl fmt::Display for StereoExpandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for StereoExpandError {}

/// Duplicates each mono sample into an interleaved stereo output buffer.
///
/// The contract is exact: for every frame n, output[2*n] and output[2*n + 1]
/// receive the same input sample without gain, pan, normalization, filtering,
/// resampling, or clipping. The output must contain exactly two samples per
/// input frame. Validation completes before the first output write, so an
/// error leaves the destination unchanged.
///
/// This is a host-format conversion helper. It does not create a device stream
/// or advance emulated time.
pub fn duplicate_mono_to_stereo_into(
    input: &[f32],
    output: &mut [f32],
) -> Result<(), StereoExpandError> {
    let expected = input
        .len()
        .checked_mul(2)
        .ok_or(StereoExpandError::OutputLengthOverflow)?;
    if output.len() != expected {
        return Err(StereoExpandError::OutputLengthMismatch {
            expected,
            actual: output.len(),
        });
    }

    for (index, sample) in input.iter().copied().enumerate() {
        if !sample.is_finite() {
            return Err(StereoExpandError::NonFiniteInput { index });
        }
    }

    let (frames, _remainder) = output.as_chunks_mut::<2>();
    for (sample, frame) in input.iter().copied().zip(frames) {
        frame[0] = sample;
        frame[1] = sample;
    }

    Ok(())
}

#[cfg(test)]
mod stereo_expansion_tests {
    use super::{StereoExpandError, duplicate_mono_to_stereo_into};

    #[test]
    fn mono_is_duplicated_bit_exactly_to_left_and_right() {
        let input = [0.0_f32, 0.25, -0.5, 1.0, -1.0];
        let mut output = [9.0_f32; 10];

        duplicate_mono_to_stereo_into(&input, &mut output).unwrap();

        for (index, sample) in input.iter().copied().enumerate() {
            assert_eq!(output[index * 2].to_bits(), sample.to_bits());
            assert_eq!(output[index * 2 + 1].to_bits(), sample.to_bits());
        }
    }

    #[test]
    fn wrong_stereo_buffer_length_is_rejected_without_mutation() {
        let input = [0.25_f32, -0.5];
        let mut output = [7.0_f32; 3];

        assert_eq!(
            duplicate_mono_to_stereo_into(&input, &mut output),
            Err(StereoExpandError::OutputLengthMismatch {
                expected: 4,
                actual: 3,
            })
        );
        assert_eq!(output, [7.0; 3]);
    }

    #[test]
    fn non_finite_mono_input_is_rejected_without_mutation() {
        let input = [0.25_f32, f32::NAN];
        let mut output = [7.0_f32; 4];

        assert_eq!(
            duplicate_mono_to_stereo_into(&input, &mut output),
            Err(StereoExpandError::NonFiniteInput { index: 1 })
        );
        assert_eq!(output, [7.0; 4]);
    }

    #[test]
    fn empty_mono_stream_expands_to_empty_stereo_stream() {
        let mut output = [];
        duplicate_mono_to_stereo_into(&[], &mut output).unwrap();
        assert!(output.is_empty());
    }
}

#[cfg(test)]
mod sn76489_attenuation_tests {
    use super::{PsgChannelTransfer, SN76489_ATTENUATION_2DB_GAIN};

    #[test]
    fn attenuation_curve_matches_two_db_steps_and_hardware_off_code() {
        let one_step = 10.0_f32.powf(-2.0 / 20.0);
        assert_eq!(SN76489_ATTENUATION_2DB_GAIN[0], 1.0);
        for pair in SN76489_ATTENUATION_2DB_GAIN[..15].windows(2) {
            let ratio = pair[1] / pair[0];
            assert!((ratio - one_step).abs() < 1.0e-6);
        }
        assert_eq!(SN76489_ATTENUATION_2DB_GAIN[15], 0.0);
    }

    #[test]
    fn transfer_constructor_scales_both_logic_levels_and_mutes_code_fifteen() {
        let transfer = PsgChannelTransfer::from_sn76489_2db_attenuation(-0.5, 0.75).unwrap();

        assert_eq!(transfer.value(false, 0), -0.5);
        assert_eq!(transfer.value(true, 0), 0.75);
        assert!(
            (transfer.value(false, 1) - (-0.5 * SN76489_ATTENUATION_2DB_GAIN[1])).abs() < 1.0e-7
        );
        assert!(
            (transfer.value(true, 14) - (0.75 * SN76489_ATTENUATION_2DB_GAIN[14])).abs() < 1.0e-7
        );
        assert_eq!(transfer.value(false, 15), 0.0);
        assert_eq!(transfer.value(true, 15), 0.0);
    }

    #[test]
    fn transfer_constructor_rejects_non_finite_full_scale() {
        assert!(PsgChannelTransfer::from_sn76489_2db_attenuation(f32::NAN, 1.0).is_err());
        assert!(PsgChannelTransfer::from_sn76489_2db_attenuation(0.0, f32::INFINITY).is_err());
    }
}

/// Result of converting one caller-owned block of digital PSG snapshots to PCM.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsgPcmReport {
    pub input_frames: usize,
    pub output_frames: usize,
    pub source_peak: f32,
    pub source_rms: f32,
}

/// Errors returned by the explicit digital-PSG-to-PCM pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsgPcmPipelineError {
    InvalidCapacity,
    InputBufferTooLarge { required: usize, provided: usize },
    OutputBufferTooSmall { required: usize, provided: usize },
    AnalogStageRequiresIntegerOutputRate,
    AnalogStageSampleRateMismatch { expected: u32, actual: u32 },
    Transfer(MixError),
    Resampler(ResamplerError),
    AnalogStage(AnalogStageError),
}

impl fmt::Display for PsgPcmPipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PsgPcmPipelineError {}

/// Stateful, allocation-free bridge from committed digital PSG snapshots to PCM.
///
/// Every hardware-dependent or output-dependent choice is explicit: the source
/// and destination rates, digital-to-mono transfer, FIR coefficient bank and
/// optional post-resample conditioning stage. No SMS clock, board voltage,
/// analog filter, sample rate or host pacing is inferred by this type.
///
/// The constructor allocates bounded scratch storage once. process_into does
/// not allocate or lock. It validates input capacity, checks output capacity
/// as frames are emitted into private scratch, and processes copies of the
/// stateful resampler/filter before committing either state. A conversion
/// error leaves temporal DSP state and caller-visible output unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct PsgPcmPipeline<const TAPS: usize, const PHASES: usize> {
    output_rate: RationalRate,
    transfer: PsgOutputTransfer,
    resampler: RationalFirResampler<TAPS, PHASES>,
    analog_stage: Option<SmsAnalogStage>,
    source_scratch: Vec<f32>,
    resampled_scratch: Vec<f32>,
    analog_scratch: Vec<f32>,
}

impl<const TAPS: usize, const PHASES: usize> PsgPcmPipeline<TAPS, PHASES> {
    /// Creates a pipeline using only caller-supplied audio parameters.
    ///
    /// source_rate describes the rate of captured PSG digital snapshots; it
    /// must be selected by an accepted profile/caller and is not derived from
    /// CHRONOS timestamps. output_rate should normally be the rate negotiated
    /// by the host endpoint. FIR coefficients and optional analog conditioning
    /// are likewise caller-owned decisions.
    pub fn new(
        source_rate: RationalRate,
        output_rate: RationalRate,
        coefficients: [[f32; TAPS]; PHASES],
        transfer: PsgOutputTransfer,
        analog_stage: Option<AnalogStageConfig>,
        max_input_frames: usize,
        max_output_frames: usize,
    ) -> Result<Self, PsgPcmPipelineError> {
        if max_input_frames == 0 || max_output_frames == 0 {
            return Err(PsgPcmPipelineError::InvalidCapacity);
        }

        let analog_stage = match analog_stage {
            Some(config) => {
                let expected = if output_rate.denominator() == 1 {
                    u32::try_from(output_rate.numerator()).ok()
                } else {
                    None
                }
                .ok_or(PsgPcmPipelineError::AnalogStageRequiresIntegerOutputRate)?;
                if config.sample_rate_hz() != expected {
                    return Err(PsgPcmPipelineError::AnalogStageSampleRateMismatch {
                        expected,
                        actual: config.sample_rate_hz(),
                    });
                }
                Some(SmsAnalogStage::new(config))
            }
            None => None,
        };

        let resampler = RationalFirResampler::new(source_rate, output_rate, coefficients)
            .map_err(PsgPcmPipelineError::Resampler)?;

        Ok(Self {
            output_rate,
            transfer,
            resampler,
            analog_stage,
            source_scratch: vec![0.0; max_input_frames],
            resampled_scratch: vec![0.0; max_output_frames],
            analog_scratch: if analog_stage.is_some() {
                vec![0.0; max_output_frames]
            } else {
                Vec::new()
            },
        })
    }

    /// Returns the rational output sample rate negotiated for this pipeline.
    pub const fn output_rate(&self) -> RationalRate {
        self.output_rate
    }

    /// Updates the host-side PSG digital-to-source transfer profile live
    /// (curve and/or channel mask) without altering resampler phase or PSG state.
    pub fn set_transfer(&mut self, transfer: PsgOutputTransfer) {
        self.transfer = transfer;
    }

    /// Updates the optional post-resample RC analog conditioning stage live
    /// without altering resampler phase or PSG state.
    pub fn set_analog_stage(
        &mut self,
        analog_stage: Option<AnalogStageConfig>,
    ) -> Result<(), PsgPcmPipelineError> {
        let next_stage = match analog_stage {
            Some(config) => {
                let expected = if self.output_rate.denominator() == 1 {
                    u32::try_from(self.output_rate.numerator()).ok()
                } else {
                    None
                }
                .ok_or(PsgPcmPipelineError::AnalogStageRequiresIntegerOutputRate)?;
                if config.sample_rate_hz() != expected {
                    return Err(PsgPcmPipelineError::AnalogStageSampleRateMismatch {
                        expected,
                        actual: config.sample_rate_hz(),
                    });
                }
                if self.analog_scratch.len() < self.resampled_scratch.len() {
                    self.analog_scratch
                        .resize(self.resampled_scratch.len(), 0.0);
                }
                Some(SmsAnalogStage::new(config))
            }
            None => None,
        };
        self.analog_stage = next_stage;
        Ok(())
    }

    /// Returns the maximum number of digital snapshots accepted per call.
    pub fn max_input_frames(&self) -> usize {
        self.source_scratch.len()
    }

    /// Returns the maximum number of PCM frames emitted per call.
    pub fn max_output_frames(&self) -> usize {
        self.resampled_scratch.len()
    }

    /// Converts digital snapshots into caller-owned PCM storage.
    ///
    /// The output slice may be larger than required; only the returned prefix
    /// is written. On error, output and the pipeline's resampler/filter state
    /// remain unchanged. This stage consumes samples in sequence order and
    /// does not interpret CHRONOS timestamps or pace the host.
    pub fn process_into(
        &mut self,
        input: &[PsgDigitalFrame],
        output: &mut [f32],
    ) -> Result<PsgPcmReport, PsgPcmPipelineError> {
        if input.len() > self.source_scratch.len() {
            return Err(PsgPcmPipelineError::InputBufferTooLarge {
                required: input.len(),
                provided: self.source_scratch.len(),
            });
        }

        let adapter = adapt_psg_digital_into_staged(
            input,
            self.transfer,
            &mut self.source_scratch[..input.len()],
        )
        .map_err(PsgPcmPipelineError::Transfer)?;

        // These state copies and scratch buffers form the transaction
        // boundary. The staged kernels therefore need only one arithmetic
        // pass; failed work is discarded without touching committed state or
        // caller-visible output.
        let mut next_resampler = self.resampler;
        let resampled = match next_resampler.process_into_staged(
            &self.source_scratch[..input.len()],
            &mut self.resampled_scratch,
        ) {
            Ok(report) => report,
            Err(ResamplerError::OutputBufferTooSmall { required, provided }) => {
                return Err(PsgPcmPipelineError::OutputBufferTooSmall { required, provided });
            }
            Err(error) => return Err(PsgPcmPipelineError::Resampler(error)),
        };
        if output.len() < resampled.output_frames {
            return Err(PsgPcmPipelineError::OutputBufferTooSmall {
                required: resampled.output_frames,
                provided: output.len(),
            });
        }

        let mut next_analog_stage = self.analog_stage;
        let final_samples = if let Some(stage) = &mut next_analog_stage {
            stage
                .process_into_staged(
                    &self.resampled_scratch[..resampled.output_frames],
                    &mut self.analog_scratch[..resampled.output_frames],
                )
                .map_err(PsgPcmPipelineError::AnalogStage)?;
            &self.analog_scratch[..resampled.output_frames]
        } else {
            &self.resampled_scratch[..resampled.output_frames]
        };

        // Commit state only after transfer, resampling and optional filtering
        // have all completed successfully.
        self.resampler = next_resampler;
        self.analog_stage = next_analog_stage;
        output[..final_samples.len()].copy_from_slice(final_samples);

        Ok(PsgPcmReport {
            input_frames: input.len(),
            output_frames: resampled.output_frames,
            source_peak: adapter.peak,
            source_rms: adapter.rms,
        })
    }

    /// Converts CHRONOS-aligned PSG digital snapshots and optional YM2413 FM
    /// digital sums (with `$F2` routing control) into caller-owned PCM storage.
    ///
    /// `$F2` low 2 bits follow SMS FM unit routing:
    /// - `0`: PSG only
    /// - `1`: FM only
    /// - `2`: Muted (both sources still advance their hardware clocks)
    /// - `3`: Hybrid PSG + FM
    ///
    /// Allocation-free and transactional: on error, resampler/filter state and
    /// caller output remain untouched.
    pub fn process_into_with_fm(
        &mut self,
        psg_input: &[PsgDigitalFrame],
        fm_input: &[Option<i32>],
        fm_audio_control: &[u8],
        fm_gain: f32,
        output: &mut [f32],
    ) -> Result<PsgPcmReport, PsgPcmPipelineError> {
        if psg_input.len() != fm_input.len() || psg_input.len() != fm_audio_control.len() {
            return Err(PsgPcmPipelineError::Transfer(MixError::SampleCountMismatch));
        }
        if !fm_gain.is_finite() || fm_gain < 0.0 {
            return Err(PsgPcmPipelineError::Transfer(MixError::InvalidGain));
        }
        if psg_input.len() > self.source_scratch.len() {
            return Err(PsgPcmPipelineError::InputBufferTooLarge {
                required: psg_input.len(),
                provided: self.source_scratch.len(),
            });
        }

        let _adapter = adapt_psg_digital_into_staged(
            psg_input,
            self.transfer,
            &mut self.source_scratch[..psg_input.len()],
        )
        .map_err(PsgPcmPipelineError::Transfer)?;

        // Linear YM2413 integer DAC sum normalization (9 channels * ~256 peak -> 1/2048 scale).
        const YM2413_DIGITAL_SCALE: f32 = 1.0 / 2048.0;
        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f64;

        for i in 0..psg_input.len() {
            let psg_sample = self.source_scratch[i];
            let mixed = if let Some(fm_sum) = fm_input[i] {
                let fm_sample = (fm_sum as f32) * YM2413_DIGITAL_SCALE * fm_gain;
                match fm_audio_control[i] & 0x03 {
                    0 => psg_sample,
                    1 => fm_sample,
                    2 => 0.0,
                    _ => psg_sample + fm_sample,
                }
            } else {
                psg_sample
            };
            self.source_scratch[i] = mixed;
            let abs = mixed.abs();
            if abs > peak {
                peak = abs;
            }
            sum_sq += f64::from(mixed) * f64::from(mixed);
        }

        let mut next_resampler = self.resampler;
        let resampled = match next_resampler.process_into_staged(
            &self.source_scratch[..psg_input.len()],
            &mut self.resampled_scratch,
        ) {
            Ok(report) => report,
            Err(ResamplerError::OutputBufferTooSmall { required, provided }) => {
                return Err(PsgPcmPipelineError::OutputBufferTooSmall { required, provided });
            }
            Err(error) => return Err(PsgPcmPipelineError::Resampler(error)),
        };
        if output.len() < resampled.output_frames {
            return Err(PsgPcmPipelineError::OutputBufferTooSmall {
                required: resampled.output_frames,
                provided: output.len(),
            });
        }

        let mut next_analog_stage = self.analog_stage;
        let final_samples = if let Some(stage) = &mut next_analog_stage {
            stage
                .process_into_staged(
                    &self.resampled_scratch[..resampled.output_frames],
                    &mut self.analog_scratch[..resampled.output_frames],
                )
                .map_err(PsgPcmPipelineError::AnalogStage)?;
            &self.analog_scratch[..resampled.output_frames]
        } else {
            &self.resampled_scratch[..resampled.output_frames]
        };

        self.resampler = next_resampler;
        self.analog_stage = next_analog_stage;
        output[..final_samples.len()].copy_from_slice(final_samples);

        let rms = if psg_input.is_empty() {
            0.0
        } else {
            (sum_sq / (psg_input.len() as f64)).sqrt() as f32
        };

        Ok(PsgPcmReport {
            input_frames: psg_input.len(),
            output_frames: resampled.output_frames,
            source_peak: peak,
            source_rms: rms,
        })
    }
}

#[cfg(test)]
mod psg_pcm_pipeline_tests {
    use super::{
        AnalogStageConfig, MixError, PsgChannelTransfer, PsgDigitalFrame, PsgOutputTransfer,
        PsgPcmPipeline, PsgPcmPipelineError, RationalRate,
    };

    fn transfer() -> PsgOutputTransfer {
        let channel = PsgChannelTransfer::new([0.0; 16], [0.25; 16]).unwrap();
        PsgOutputTransfer::new([channel; 4])
    }

    fn frames() -> [PsgDigitalFrame; 6] {
        [
            PsgDigitalFrame {
                channel_logic_levels: [true; 4],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [true, false, true, false],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [true; 4],
                attenuation: [1; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [true; 4],
                attenuation: [15; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [false, true, false, true],
                attenuation: [0; 4],
            },
        ]
    }

    fn pipeline() -> PsgPcmPipeline<2, 2> {
        PsgPcmPipeline::new(
            RationalRate::new(3, 1).unwrap(),
            RationalRate::new(2, 1).unwrap(),
            [[1.0, 0.0], [0.5, 0.5]],
            transfer(),
            None,
            6,
            8,
        )
        .unwrap()
    }

    // The transaction contract covers committed DSP state and caller-visible
    // output. Private scratch is reusable staging storage and may be overwritten
    // by a failed attempt without advancing the emulated/audio stream state.
    fn assert_committed_state_eq<const TAPS: usize, const PHASES: usize>(
        actual: &PsgPcmPipeline<TAPS, PHASES>,
        expected: &PsgPcmPipeline<TAPS, PHASES>,
    ) {
        assert_eq!(actual.transfer, expected.transfer);
        assert_eq!(actual.resampler, expected.resampler);
        assert_eq!(actual.analog_stage, expected.analog_stage);
    }

    #[test]
    fn digital_to_pcm_pipeline_is_chunk_invariant() {
        let input = frames();
        let mut whole = pipeline();
        let mut chunked = pipeline();
        let mut whole_output = [0.0; 8];
        let mut chunked_output = [0.0; 8];

        let whole_report = whole.process_into(&input, &mut whole_output).unwrap();
        let first = chunked
            .process_into(&input[..2], &mut chunked_output)
            .unwrap();
        let second = chunked
            .process_into(&input[2..], &mut chunked_output[first.output_frames..])
            .unwrap();

        assert_eq!(
            whole_report.output_frames,
            first.output_frames + second.output_frames
        );
        assert_eq!(
            &chunked_output[..whole_report.output_frames],
            &whole_output[..whole_report.output_frames]
        );
        assert_eq!(chunked.transfer, whole.transfer);
        assert_eq!(chunked.resampler, whole.resampler);
        assert_eq!(chunked.analog_stage, whole.analog_stage);
    }

    #[test]
    fn invalid_digital_input_does_not_advance_pipeline_state_or_output() {
        let mut pipeline = pipeline();
        let before = pipeline.clone();
        let invalid = [PsgDigitalFrame {
            channel_logic_levels: [true; 4],
            attenuation: [0, 1, 2, 16],
        }];
        let mut output = [9.0; 8];

        assert_eq!(
            pipeline.process_into(&invalid, &mut output),
            Err(PsgPcmPipelineError::Transfer(
                MixError::InvalidAttenuation {
                    channel: 3,
                    value: 16,
                }
            ))
        );
        assert_committed_state_eq(&pipeline, &before);
        assert_eq!(output, [9.0; 8]);
    }

    #[test]
    fn insufficient_output_capacity_does_not_advance_pipeline_state() {
        let mut pipeline = pipeline();
        let before = pipeline.clone();
        let input = frames();
        let mut output = [9.0; 1];

        assert!(matches!(
            pipeline.process_into(&input, &mut output),
            Err(PsgPcmPipelineError::OutputBufferTooSmall { .. })
        ));
        assert_committed_state_eq(&pipeline, &before);
        assert_eq!(output, [9.0]);
    }

    #[test]
    fn staged_resampler_failure_does_not_commit_pipeline_state_or_output() {
        let channel = PsgChannelTransfer::new([0.0; 16], [1.0e20; 16]).unwrap();
        let transfer = PsgOutputTransfer::new([channel; 4]);
        let mut pipeline = PsgPcmPipeline::new(
            RationalRate::new(1, 1).unwrap(),
            RationalRate::new(1, 1).unwrap(),
            [[1.0e20, 1.0e20]],
            transfer,
            None,
            2,
            2,
        )
        .unwrap();
        let before = pipeline.clone();
        let input = [PsgDigitalFrame {
            channel_logic_levels: [true; 4],
            attenuation: [0; 4],
        }];
        let mut output = [9.0; 2];

        assert_eq!(
            pipeline.process_into(&input, &mut output),
            Err(PsgPcmPipelineError::Resampler(
                super::ResamplerError::NonFiniteOutput { index: 0 }
            ))
        );
        assert_committed_state_eq(&pipeline, &before);
        assert_eq!(output, [9.0; 2]);
    }

    #[test]
    fn staged_analog_failure_does_not_commit_pipeline_state_or_output() {
        let channel = PsgChannelTransfer::new([-8.0e37; 16], [8.0e37; 16]).unwrap();
        let transfer = PsgOutputTransfer::new([channel; 4]);
        let analog = AnalogStageConfig::new(48_000, Some(20.0), None, None).unwrap();
        let mut pipeline = PsgPcmPipeline::new(
            RationalRate::new(48_000, 1).unwrap(),
            RationalRate::new(48_000, 1).unwrap(),
            [[1.0]],
            transfer,
            Some(analog),
            2,
            2,
        )
        .unwrap();
        let before = pipeline.clone();
        let input = [
            PsgDigitalFrame {
                channel_logic_levels: [true; 4],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
                channel_logic_levels: [false; 4],
                attenuation: [0; 4],
            },
        ];
        let mut output = [9.0; 2];

        assert_eq!(
            pipeline.process_into(&input, &mut output),
            Err(PsgPcmPipelineError::AnalogStage(
                super::AnalogStageError::NonFiniteOutput { index: 1 }
            ))
        );
        assert_committed_state_eq(&pipeline, &before);
        assert_eq!(output, [9.0; 2]);
    }

    #[test]
    fn optional_analog_stage_requires_the_exact_output_sample_rate() {
        let config = AnalogStageConfig::new(48_000, Some(20.0), None, None).unwrap();
        assert!(matches!(
            PsgPcmPipeline::<1, 1>::new(
                RationalRate::new(3, 1).unwrap(),
                RationalRate::new(44_100, 1).unwrap(),
                [[1.0]],
                transfer(),
                Some(config),
                16,
                64,
            ),
            Err(PsgPcmPipelineError::AnalogStageSampleRateMismatch {
                expected: 44_100,
                actual: 48_000,
            })
        ));
    }

    #[test]
    fn process_into_with_fm_honors_f2_routing_preserves_psg_and_is_chunk_invariant() {
        let rate = RationalRate::new(1, 1).unwrap();
        let coeffs = [[1.0f32; 1]; 1];
        let transfer = PsgOutputTransfer::ares_v148_master_system();

        let psg_frames = [
            PsgDigitalFrame {
                channel_logic_levels: [true, false, true, false],
                attenuation: [0, 15, 15, 15],
            },
            PsgDigitalFrame {
                channel_logic_levels: [false, false, true, false],
                attenuation: [0, 15, 15, 15],
            },
            PsgDigitalFrame {
                channel_logic_levels: [true, false, true, false],
                attenuation: [0, 15, 15, 15],
            },
            PsgDigitalFrame {
                channel_logic_levels: [false, false, true, false],
                attenuation: [0, 15, 15, 15],
            },
        ];
        let fm_samples = [Some(512), Some(-512), Some(1024), Some(-256)];
        let controls = [0u8, 1u8, 2u8, 3u8]; // PSG-only, FM-only, Muted, Hybrid

        let mut psg_only_pipe =
            PsgPcmPipeline::new(rate, rate, coeffs, transfer, None, 16, 16).unwrap();
        let mut psg_only_out = [0.0f32; 4];
        psg_only_pipe
            .process_into(&psg_frames, &mut psg_only_out)
            .unwrap();

        let mut hybrid_pipe =
            PsgPcmPipeline::new(rate, rate, coeffs, transfer, None, 16, 16).unwrap();
        let mut hybrid_out = [0.0f32; 4];
        let rep = hybrid_pipe
            .process_into_with_fm(&psg_frames, &fm_samples, &controls, 1.0, &mut hybrid_out)
            .unwrap();
        assert_eq!(rep.output_frames, 4);
        // Mode 0: PSG only -> bit-identical to PSG-only pipeline.
        assert_eq!(hybrid_out[0], psg_only_out[0]);
        // Mode 1: FM only -> -512 / 2048 = -0.25.
        assert!((hybrid_out[1] - (-0.25)).abs() < 1e-6);
        // Mode 2: Muted -> exact 0.0.
        assert_eq!(hybrid_out[2], 0.0);
        // Mode 3: Hybrid -> PSG + (-256 / 2048 = -0.125).
        assert!((hybrid_out[3] - (psg_only_out[3] - 0.125)).abs() < 1e-6);

        // Chunk invariance: split 4 samples into [1, 3] and verify identical PCM.
        let mut chunked_pipe =
            PsgPcmPipeline::new(rate, rate, coeffs, transfer, None, 16, 16).unwrap();
        let mut chunked_out = [0.0f32; 4];
        chunked_pipe
            .process_into_with_fm(
                &psg_frames[..1],
                &fm_samples[..1],
                &controls[..1],
                1.0,
                &mut chunked_out[..1],
            )
            .unwrap();
        chunked_pipe
            .process_into_with_fm(
                &psg_frames[1..],
                &fm_samples[1..],
                &controls[1..],
                1.0,
                &mut chunked_out[1..],
            )
            .unwrap();
        assert_eq!(hybrid_out, chunked_out);
    }
}
