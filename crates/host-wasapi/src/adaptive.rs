//! Adaptive WASAPI period negotiation and host-side PCM buffering policy.
//!
//! Operates strictly downstream of CHRONOS and never alters emulated clocks,
//! PSG/FM synthesis, or snapshot determinism.

/// Current operating state of the adaptive buffering policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AdaptiveBufferState {
    /// Queue margin is stable with no recent underruns.
    Stable = 0,
    /// Recent underruns were observed; safety margin is being increased gradually.
    GrowingMargin = 1,
    /// Margin was increased and is being held until sustained stability is proven.
    HoldingMargin = 2,
    /// Endpoint recovery / reinitialization is in progress.
    Recovering = 3,
}

impl AdaptiveBufferState {
    pub const fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Stable,
            1 => Self::GrowingMargin,
            2 => Self::HoldingMargin,
            _ => Self::Recovering,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => "Estável",
            Self::GrowingMargin => "Expandindo margem",
            Self::HoldingMargin => "Estabilizando",
            Self::Recovering => "Recuperando endpoint",
        }
    }
}

/// Capabilities reported by `IAudioClient3::GetSharedModeEnginePeriod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedPeriodCapabilities {
    pub default_frames: u32,
    pub fundamental_frames: u32,
    pub min_frames: u32,
    pub max_frames: u32,
}

/// Result of selecting a stability-first shared-mode period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedPeriod {
    pub period_frames: u32,
    pub prefer_default_mode: bool,
}

/// Select a stability-first shared-mode period from endpoint capabilities.
///
/// Prioritizes stability across diverse machines rather than chasing the
/// lowest possible period (`min_frames`, which can be 2.67 ms on some drivers).
/// Targets ~10 ms aligned to `fundamental_frames` within `[min_frames, max_frames]`,
/// preferring `default_frames` when it is already >= 8 ms and <= 20 ms.
pub fn select_stable_shared_period(
    caps: SharedPeriodCapabilities,
    sample_rate: u32,
) -> SelectedPeriod {
    let rate = sample_rate.max(8_000);
    let min_f = caps.min_frames.max(1);
    let max_f = caps.max_frames.max(min_f);
    let fund = caps.fundamental_frames.max(1);
    let default_f = caps.default_frames.clamp(min_f, max_f);

    // 8 ms ..= 20 ms window for default period stability.
    let eight_ms = (u64::from(rate) * 8 / 1000).max(1) as u32;
    let ten_ms = (u64::from(rate) * 10 / 1000).max(1) as u32;
    let twenty_ms = (u64::from(rate) * 20 / 1000).max(1) as u32;

    if default_f >= eight_ms && default_f <= twenty_ms {
        return SelectedPeriod {
            period_frames: default_f,
            prefer_default_mode: true,
        };
    }

    // Align target (~10 ms) upward to a multiple of `fundamental_frames` inside [min, max].
    let target = ten_ms.clamp(min_f, max_f);
    let aligned = target
        .div_ceil(fund)
        .saturating_mul(fund)
        .clamp(min_f, max_f);
    SelectedPeriod {
        period_frames: aligned,
        prefer_default_mode: aligned == default_f,
    }
}

/// Compute a safe, pre-allocated ring buffer capacity (in stereo frames) scaled to
/// the endpoint's sample rate and negotiated period.
pub fn recommended_ring_capacity_frames(
    requested_frames: usize,
    sample_rate: u32,
    period_frames: u32,
) -> usize {
    let rate = sample_rate.max(8_000) as usize;
    // At least 160 ms of headroom and at least 16 periods, capped to [4096, 65536] unless user requested larger.
    let min_by_time = (rate * 160) / 1000;
    let min_by_period = (period_frames.max(64) as usize).saturating_mul(16);
    let baseline = min_by_time.max(min_by_period).clamp(4_096, 65_536);
    requested_frames.max(baseline).min(1_048_576)
}

/// Adaptive safety-margin controller evaluated once per observation window (~1 s).
///
/// Uses hysteresis to avoid oscillations:
/// - Grows margin immediately (in bounded steps) when recent underruns exceed 0.
/// - Holds margin for `stable_windows_before_shrink` consecutive zero-underrun windows
///   before shrinking gradually back toward `min_margin_frames`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptiveBufferPolicy {
    sample_rate: u32,
    period_frames: u32,
    min_margin_frames: usize,
    max_margin_frames: usize,
    step_frames: usize,
    target_margin_frames: usize,
    stable_windows_before_shrink: u32,
    consecutive_stable_windows: u32,
    state: AdaptiveBufferState,
    window_frames_rendered: u64,
    window_underrun_frames: u64,
    last_window_underrun_frames: u64,
    window_peak_queued: usize,
    window_queued_sum: u64,
    window_queued_samples: u64,
    last_window_peak_queued: usize,
    last_window_avg_queued: usize,
}

impl AdaptiveBufferPolicy {
    pub fn new(sample_rate: u32, period_frames: u32, ring_capacity_frames: usize) -> Self {
        let rate = sample_rate.max(8_000) as usize;
        let period = (period_frames.max(64) as usize).min(ring_capacity_frames / 4);
        // Initial margin: ~24 ms or 2.5 periods, bounded within the preallocated ring.
        let min_margin = ((rate * 20) / 1000)
            .max(period.saturating_mul(2))
            .min(ring_capacity_frames / 3);
        let max_margin = ((rate * 120) / 1000)
            .max(min_margin.saturating_mul(3))
            .min((ring_capacity_frames * 2) / 3);
        let step = ((rate * 10) / 1000).max(period).max(256);
        let initial = min_margin.clamp(min_margin, max_margin);

        Self {
            sample_rate: sample_rate.max(8_000),
            period_frames: period_frames.max(1),
            min_margin_frames: min_margin,
            max_margin_frames: max_margin,
            step_frames: step,
            target_margin_frames: initial,
            stable_windows_before_shrink: 6,
            consecutive_stable_windows: 0,
            state: AdaptiveBufferState::Stable,
            window_frames_rendered: 0,
            window_underrun_frames: 0,
            last_window_underrun_frames: 0,
            window_peak_queued: 0,
            window_queued_sum: 0,
            window_queued_samples: 0,
            last_window_peak_queued: 0,
            last_window_avg_queued: 0,
        }
    }

    pub const fn target_margin_frames(&self) -> usize {
        self.target_margin_frames
    }

    pub const fn min_margin_frames(&self) -> usize {
        self.min_margin_frames
    }

    pub const fn max_margin_frames(&self) -> usize {
        self.max_margin_frames
    }

    pub const fn state(&self) -> AdaptiveBufferState {
        self.state
    }

    pub const fn last_window_underrun_frames(&self) -> u64 {
        self.last_window_underrun_frames
    }

    pub const fn last_window_peak_queued(&self) -> usize {
        self.last_window_peak_queued
    }

    pub const fn last_window_avg_queued(&self) -> usize {
        self.last_window_avg_queued
    }

    pub const fn period_frames(&self) -> u32 {
        self.period_frames
    }

    /// Record one render callback observation. Returns `true` when a ~1 s window closed.
    pub fn observe_render(
        &mut self,
        rendered_frames: usize,
        underrun_frames: usize,
        queued_frames: usize,
    ) -> bool {
        self.window_frames_rendered = self
            .window_frames_rendered
            .saturating_add(rendered_frames as u64);
        self.window_underrun_frames = self
            .window_underrun_frames
            .saturating_add(underrun_frames as u64);
        if queued_frames > self.window_peak_queued {
            self.window_peak_queued = queued_frames;
        }
        self.window_queued_sum = self.window_queued_sum.saturating_add(queued_frames as u64);
        self.window_queued_samples = self.window_queued_samples.saturating_add(1);

        if self.window_frames_rendered < u64::from(self.sample_rate) {
            return false;
        }

        // Close observation window (~1 second of audio).
        self.last_window_underrun_frames = self.window_underrun_frames;
        self.last_window_peak_queued = self.window_peak_queued;
        self.last_window_avg_queued = self
            .window_queued_sum
            .checked_div(self.window_queued_samples)
            .unwrap_or(0) as usize;

        if self.window_underrun_frames > 0 {
            self.consecutive_stable_windows = 0;
            let grown = self
                .target_margin_frames
                .saturating_add(self.step_frames)
                .min(self.max_margin_frames);
            if grown > self.target_margin_frames {
                self.target_margin_frames = grown;
                self.state = AdaptiveBufferState::GrowingMargin;
            } else {
                self.state = AdaptiveBufferState::HoldingMargin;
            }
        } else {
            self.consecutive_stable_windows = self.consecutive_stable_windows.saturating_add(1);
            if self.target_margin_frames > self.min_margin_frames {
                if self.consecutive_stable_windows >= self.stable_windows_before_shrink {
                    // Shrink gently by half a step to avoid oscillation.
                    let shrink = (self.step_frames / 2).max(64);
                    self.target_margin_frames = self
                        .target_margin_frames
                        .saturating_sub(shrink)
                        .max(self.min_margin_frames);
                    self.consecutive_stable_windows = 0;
                    self.state = if self.target_margin_frames == self.min_margin_frames {
                        AdaptiveBufferState::Stable
                    } else {
                        AdaptiveBufferState::HoldingMargin
                    };
                } else {
                    self.state = AdaptiveBufferState::HoldingMargin;
                }
            } else {
                self.state = AdaptiveBufferState::Stable;
            }
        }

        self.window_frames_rendered = 0;
        self.window_underrun_frames = 0;
        self.window_peak_queued = 0;
        self.window_queued_sum = 0;
        self.window_queued_samples = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_period_selection_prefers_safe_default_over_aggressive_minimum() {
        let caps = SharedPeriodCapabilities {
            default_frames: 480, // 10 ms @ 48 kHz
            fundamental_frames: 128,
            min_frames: 128, // 2.67 ms (too aggressive for modest PCs)
            max_frames: 960,
        };
        let chosen = select_stable_shared_period(caps, 48_000);
        assert_eq!(chosen.period_frames, 480);
        assert!(chosen.prefer_default_mode);
    }

    #[test]
    fn stable_period_selection_aligns_to_fundamental_when_default_is_extreme() {
        let caps = SharedPeriodCapabilities {
            default_frames: 64, // unusually tiny default (< 8 ms)
            fundamental_frames: 128,
            min_frames: 64,
            max_frames: 1024,
        };
        let chosen = select_stable_shared_period(caps, 48_000);
        assert!(chosen.period_frames >= 480);
        assert_eq!(chosen.period_frames % 128, 0);
    }

    #[test]
    fn ring_capacity_scales_with_sample_rate_and_period() {
        let cap_44k = recommended_ring_capacity_frames(1024, 44_100, 441);
        let cap_96k = recommended_ring_capacity_frames(1024, 96_000, 960);
        assert!(cap_44k >= 4_096);
        assert!(cap_96k > cap_44k);
    }

    #[test]
    fn adaptive_policy_grows_on_underruns_holds_and_shrinks_without_oscillation() {
        let mut policy = AdaptiveBufferPolicy::new(48_000, 480, 16_384);
        let initial = policy.target_margin_frames();
        assert_eq!(policy.state(), AdaptiveBufferState::Stable);

        // Simulate 1 second with underruns.
        for _ in 0..100 {
            policy.observe_render(480, 48, 300);
        }
        assert!(policy.target_margin_frames() > initial);
        assert_eq!(policy.state(), AdaptiveBufferState::GrowingMargin);
        assert_eq!(policy.last_window_underrun_frames(), 4_800);
        let grown = policy.target_margin_frames();

        // 3 stable windows must NOT shrink yet (hysteresis anti-oscillation).
        for _ in 0..3 {
            for _ in 0..100 {
                policy.observe_render(480, 0, grown);
            }
            assert_eq!(policy.target_margin_frames(), grown);
            assert_eq!(policy.state(), AdaptiveBufferState::HoldingMargin);
        }

        // After 6 consecutive stable windows, margin shrinks gently (not all at once).
        for _ in 0..3 {
            for _ in 0..100 {
                policy.observe_render(480, 0, grown);
            }
        }
        assert!(policy.target_margin_frames() < grown);
        assert!(policy.target_margin_frames() >= initial);
    }

    #[test]
    fn adaptive_policy_respects_maximum_margin_bound_under_sustained_starvation() {
        let mut policy = AdaptiveBufferPolicy::new(48_000, 480, 16_384);
        let max_m = policy.max_margin_frames();
        for _ in 0..30 {
            for _ in 0..100 {
                policy.observe_render(480, 200, 0);
            }
        }
        assert_eq!(policy.target_margin_frames(), max_m);
    }
}
