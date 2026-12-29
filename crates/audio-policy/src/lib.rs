#![forbid(unsafe_code)]

//! Shared, hardware-independent policy for optional emulated audio processing.
//!
//! This crate deliberately knows nothing about a console, sound chip, DSP,
//! audio endpoint, or host operating system. Machine runtimes consume this
//! policy to decide whether synthesis work is required while preserving the
//! machine's non-audio execution and CHRONOS authority.

/// Whether emulated audio synthesis and its downstream processing are active.
/// The selected mode is sampled at session construction and remains immutable
/// for that session's lifetime.
///
/// The default is Enabled to preserve existing machine behavior unless the
/// application explicitly opts out.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum AudioProcessingMode {
    /// Advance emulated sound generators and permit capture/DSP/host output.
    #[default]
    Enabled = 0,
    /// Omit synthesis clocks, capture, DSP/resampling, PCM submission and host endpoint creation.
    /// CPU-visible register writes and all non-audio machine behavior remain active.
    Disabled = 1,
}

impl AudioProcessingMode {
    /// Return whether emulated synthesis and downstream audio processing run.
    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
    }

    /// Return whether the mode suppresses emulated synthesis and output work.
    pub const fn is_disabled(self) -> bool {
        matches!(self, Self::Disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::AudioProcessingMode;

    #[test]
    fn default_preserves_audio_and_disabled_is_explicit() {
        assert_eq!(AudioProcessingMode::default(), AudioProcessingMode::Enabled);
        assert!(AudioProcessingMode::Enabled.is_enabled());
        assert!(!AudioProcessingMode::Enabled.is_disabled());
        assert!(AudioProcessingMode::Disabled.is_disabled());
        assert!(!AudioProcessingMode::Disabled.is_enabled());
    }
}
