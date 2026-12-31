#![deny(unsafe_code)]

pub mod adaptive;

#[cfg(any(windows, test))]
mod format;

#[cfg(windows)]
mod windows;

pub use adaptive::{
    AdaptiveBufferPolicy, AdaptiveBufferState, SelectedPeriod, SharedPeriodCapabilities,
    recommended_ring_capacity_frames, select_stable_shared_period,
};

#[cfg(windows)]
pub use windows::WasapiOutput;

/// PCM sample representation accepted by the host endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSampleFormat {
    Float32,
    Float64,
    PcmInteger {
        valid_bits: u16,
        container_bytes: u8,
    },
}

/// WASAPI shared-mode period selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyMode {
    /// IAudioClient3 accepted the endpoint's minimum shared-mode period.
    IAudioClient3Minimum,
    /// IAudioClient3 was available, but the default period was required.
    IAudioClient3Default,
    /// The IAudioClient3 path was unavailable or could not be initialized; standard event-driven shared mode was used.
    SharedEventsDefault,
}

/// Negotiated endpoint format and timing information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub channel_mask: u32,
    pub sample_format: HostSampleFormat,
    /// Selected IAudioClient3 period, or endpoint-reported default period on fallback.
    pub period_frames: u32,
    pub buffer_frames: u32,
    /// WASAPI maximum stream latency in 100-nanosecond units.
    pub stream_latency_100ns: i64,
    pub latency_mode: LatencyMode,
}

/// Configuration for the bounded mono PCM queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputConfig {
    /// Queue capacity in mono frames. Default: 1024 frames.
    pub ring_capacity_frames: usize,
    /// Event wait timeout, used only to observe stop requests.
    pub event_timeout_ms: u32,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            ring_capacity_frames: 1024,
            event_timeout_ms: 10,
        }
    }
}

/// Result of a non-blocking mono PCM write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteReport {
    pub accepted_frames: usize,
    pub dropped_frames: usize,
}

/// Lifecycle state of the host audio worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OutputStatus {
    Starting = 0,
    Running = 1,
    Stopped = 2,
    Failed = 3,
}

/// Lock-free worker counters. These counters do not affect emulated time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputStats {
    pub status: OutputStatus,
    pub queued_frames: usize,
    pub underrun_frames: u64,
    pub overflow_frames: u64,
    pub rendered_frames: u64,
    pub out_of_range_samples: u64,
    /// Underrun frames observed in the most recent ~1 s window.
    pub recent_underrun_frames: u64,
    /// Peak queue occupancy observed in the most recent ~1 s window.
    pub peak_queued_frames: usize,
    /// Average queue occupancy observed in the most recent ~1 s window.
    pub avg_queued_frames: usize,
    /// Current adaptive safety margin target in frames.
    pub target_margin_frames: usize,
    /// Number of automatic endpoint recoveries performed during this session.
    pub recovery_count: u64,
    /// Current state of the adaptive buffering policy.
    pub adaptive_state: AdaptiveBufferState,
}

/// Errors from configuring or using the host output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputError {
    UnsupportedPlatform,
    InvalidConfig,
    NonFiniteInput { index: usize },
    WorkerStart(String),
    WorkerFailed(String),
    WorkerStopped,
    WorkerPanicked,
    Format(String),
}

impl std::fmt::Display for OutputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for OutputError {}

#[cfg(not(windows))]
#[derive(Debug)]
pub struct WasapiOutput;

#[cfg(not(windows))]
impl WasapiOutput {
    pub fn new(_config: OutputConfig) -> Result<Self, OutputError> {
        Err(OutputError::UnsupportedPlatform)
    }

    pub fn try_write_mono(&mut self, _samples: &[f32]) -> Result<WriteReport, OutputError> {
        Err(OutputError::UnsupportedPlatform)
    }

    pub fn try_write_stereo(&mut self, _frames: &[[f32; 2]]) -> Result<WriteReport, OutputError> {
        Err(OutputError::UnsupportedPlatform)
    }

    pub fn info(&self) -> Option<OutputInfo> {
        None
    }

    pub fn status(&self) -> OutputStatus {
        OutputStatus::Failed
    }

    pub fn stats(&self) -> OutputStats {
        OutputStats {
            status: OutputStatus::Failed,
            queued_frames: 0,
            underrun_frames: 0,
            overflow_frames: 0,
            rendered_frames: 0,
            out_of_range_samples: 0,
            recent_underrun_frames: 0,
            peak_queued_frames: 0,
            avg_queued_frames: 0,
            target_margin_frames: 0,
            recovery_count: 0,
            adaptive_state: AdaptiveBufferState::Recovering,
        }
    }

    pub fn stop(&mut self) -> Result<(), OutputError> {
        Err(OutputError::UnsupportedPlatform)
    }
}
