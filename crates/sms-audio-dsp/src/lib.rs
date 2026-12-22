#![forbid(unsafe_code)]

//! Deterministic, allocation-free SMS source alignment and linear mixing.
//!
//! This crate deliberately does not define chip amplitude, board transfer
//! functions, resampling coefficients, or host-device timing. Callers provide
//! already reconstructed mono source blocks on the same virtual audio timeline
//! and explicit profile gains.

use core::fmt;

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
            },
            Self::TimelineMismatch => {
                write!(f, "audio source blocks do not share one timeline")
            }
            Self::SampleCountMismatch => {
                write!(f, "audio source blocks have different lengths")
            }
            Self::OutputLengthMismatch => {
                write!(f, "output length does not match source block length")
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


/// One logical PSG output snapshot captured after an internal PSG tick.
///
/// The fields mirror the digital information exposed by the SMS PSG core.
/// They are not voltages or PCM samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsgDigitalFrame {
    pub channel_logic_levels: [bool; 4],
    pub attenuation: [u8; 4],
}

/// Caller-supplied low/high output values for one PSG channel and attenuation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsgChannelTransfer {
    low: [f32; 16],
    high: [f32; 16],
}

impl PsgChannelTransfer {
    /// Creates a channel transfer table without assuming output polarity or scale.
    pub fn new(low: [f32; 16], high: [f32; 16]) -> Result<Self, MixError> {
        if low.iter().chain(high.iter()).any(|value| !value.is_finite()) {
            return Err(MixError::InvalidTransfer);
        }
        Ok(Self { low, high })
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

#[cfg(test)]
mod tests {
    use super::{
        AudioBlock, MixError, MixGains, PsgChannelTransfer, PsgDigitalFrame,
        PsgOutputTransfer, Source, adapt_psg_digital_into, mix_aligned_mono_into,
    };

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
        let channel = PsgChannelTransfer::new(
            [-0.5; 16],
            [0.25; 16],
        )
        .unwrap();
        let transfer = PsgOutputTransfer::new([channel; 4]);
        let frames = [
            PsgDigitalFrame {
                channel_logic_levels: [false, false, false, false],
                attenuation: [0; 4],
            },
            PsgDigitalFrame {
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
}
