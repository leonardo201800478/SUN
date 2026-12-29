#![forbid(unsafe_code)]

//! Opt-in, fixed-capacity wall-clock profiling for SUN V2.
//!
//! Measurements are host execution costs only. They are not guest clocks,
//! CHRONOS timestamps, hardware phases, or evidence about physical microtiming.
//! The caller defines non-overlapping component regions when recording
//! exclusive costs. Inclusive runtime/frame spans are measured independently
//! and must never be calculated by summing component metrics.

use std::time::Instant;

/// Independently attributed backend and host-pipeline regions.
///
/// Component values are exclusive only when callers instrument non-overlapping
/// regions. CHRONOS, MachineTotal, PsgCaptureRun, VdpFrame, BackendFrame and
/// IntegratedMachineFrame are inclusive spans and must be recorded independently, never
/// calculated by
/// summing component metrics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum ProfileMetric {
    Chronos = 0,
    Z80 = 1,
    BusMemory = 2,
    Vdp = 3,
    Psg = 4,
    MachineTotal = 5,
    PsgCaptureRun = 6,
    AudioDsp = 7,
    VdpFrame = 8,
    PresenterPack = 9,
    PresenterUpload = 10,
    AudioHostPipeline = 11,
    IntegratedMachineFrame = 12,
    BusIo = 13,
    BackendFrame = 14,
}

impl ProfileMetric {
    pub const COUNT: usize = 15;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Chronos,
        Self::Z80,
        Self::BusMemory,
        Self::Vdp,
        Self::Psg,
        Self::MachineTotal,
        Self::PsgCaptureRun,
        Self::AudioDsp,
        Self::VdpFrame,
        Self::PresenterPack,
        Self::PresenterUpload,
        Self::AudioHostPipeline,
        Self::IntegratedMachineFrame,
        Self::BusIo,
        Self::BackendFrame,
    ];

    /// Stable machine-readable label for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Chronos => "chronos_grant_path_inclusive",
            Self::Z80 => "z80_completion",
            Self::BusMemory => "bus_memory_endpoint",
            Self::Vdp => "vdp_scanline_render",
            Self::Psg => "psg_input_clock",
            Self::MachineTotal => "machine_runtime_slice_inclusive",
            Self::PsgCaptureRun => "psg_capture_run_inclusive",
            Self::AudioDsp => "audio_dsp",
            Self::VdpFrame => "vdp_frame_path_inclusive",
            Self::PresenterPack => "presenter_pack",
            Self::PresenterUpload => "presenter_upload",
            Self::AudioHostPipeline => "audio_host_pipeline",
            Self::IntegratedMachineFrame => "integrated_machine_frame_inclusive",
            Self::BusIo => "bus_io_transaction",
            Self::BackendFrame => "backend_frame_host_submit_excluded",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// Fixed-size aggregate for one metric.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MetricSnapshot {
    pub samples: u64,
    /// Total workload units associated with these duration samples.
    pub work_units: u64,
    pub total_ns: u64,
    /// Exact for cumulative snapshots; interval deltas contain the upper bound
    /// of the highest non-empty histogram bucket because cumulative histogram
    /// counts cannot recover an exact interval maximum.
    pub max_ns: u64,
    /// Log2 histogram. Bucket 0 represents 0–1 ns; bucket N>0 represents
    /// (2^(N-1), 2^N] ns. Bucket 63 saturates through u64::MAX.
    pub histogram: [u64; 64],
}

impl Default for MetricSnapshot {
    fn default() -> Self {
        Self {
            samples: 0,
            work_units: 0,
            total_ns: 0,
            max_ns: 0,
            histogram: [0; 64],
        }
    }
}

impl MetricSnapshot {
    /// Arithmetic mean in nanoseconds, or None when no sample was recorded.
    pub fn mean_ns(self) -> Option<u64> {
        (self.samples != 0).then(|| self.total_ns / self.samples)
    }

    /// Approximate percentile as the upper bound of its logarithmic bucket.
    ///
    /// percentile must be in 1..=100. The result is an upper bound, not an
    /// interpolated estimate; the raw histogram remains available for audits.
    pub fn percentile_upper_bound_ns(self, percentile: u8) -> Option<u64> {
        if self.samples == 0 || !(1..=100).contains(&percentile) {
            return None;
        }

        let rank = self
            .samples
            .saturating_mul(u64::from(percentile))
            .saturating_add(99)
            / 100;
        let mut cumulative = 0_u64;

        for (bucket, count) in self.histogram.iter().copied().enumerate() {
            cumulative = cumulative.saturating_add(count);
            if cumulative >= rank {
                return Some(if bucket == 63 {
                    u64::MAX
                } else {
                    1_u64 << bucket
                });
            }
        }

        None
    }
}

/// Copyable point-in-time report; no allocation is required to obtain it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProfileSnapshot {
    pub metrics: [MetricSnapshot; ProfileMetric::COUNT],
}

impl ProfileSnapshot {
    pub const fn metric(&self, metric: ProfileMetric) -> &MetricSnapshot {
        &self.metrics[metric.index()]
    }

    /// Merge independent recorder snapshots. Durations are aggregated, never
    /// interpreted as exclusive unless their callers used disjoint regions.
    pub fn merge(&mut self, other: &Self) {
        for (current, additional) in self.metrics.iter_mut().zip(other.metrics.iter()) {
            current.samples = current.samples.saturating_add(additional.samples);
            current.work_units = current.work_units.saturating_add(additional.work_units);
            current.total_ns = current.total_ns.saturating_add(additional.total_ns);
            current.max_ns = current.max_ns.max(additional.max_ns);
            for (bucket, count) in current
                .histogram
                .iter_mut()
                .zip(additional.histogram.iter())
            {
                *bucket = bucket.saturating_add(*count);
            }
        }
    }

    /// Return non-negative per-interval deltas from a prior cumulative snapshot.
    pub fn delta_since(&self, previous: &Self) -> Self {
        let mut delta = Self::default();
        for ((current, prior), output) in self
            .metrics
            .iter()
            .zip(previous.metrics.iter())
            .zip(delta.metrics.iter_mut())
        {
            output.samples = current.samples.saturating_sub(prior.samples);
            output.work_units = current.work_units.saturating_sub(prior.work_units);
            output.total_ns = current.total_ns.saturating_sub(prior.total_ns);
            for ((current_count, prior_count), output_count) in current
                .histogram
                .iter()
                .zip(prior.histogram.iter())
                .zip(output.histogram.iter_mut())
            {
                *output_count = current_count.saturating_sub(*prior_count);
            }
            // The interval's exact maximum is not derivable from cumulative
            // histogram deltas; retain the upper bound of its highest bucket.
            output.max_ns = output
                .histogram
                .iter()
                .rposition(|count| *count != 0)
                .map_or(0, |bucket| {
                    if bucket == 63 {
                        u64::MAX
                    } else {
                        1_u64 << bucket
                    }
                });
        }
        delta
    }
}

/// Runtime observability modes. NORMAL retains cheap counters but disables
/// duration timing; PROFILE and DEEP enable host-duration measurements.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ProfileMode {
    #[default]
    Normal,
    Profile,
    Deep,
}

/// Single-owner profiler. It performs no allocation, locking, or I/O.
///
/// Disabled mode is the default. In that mode measure executes the supplied
/// operation directly without reading the wall clock or updating histograms.
#[derive(Debug)]
pub struct ProfileRecorder {
    mode: ProfileMode,
    metrics: [MetricSnapshot; ProfileMetric::COUNT],
}

impl ProfileRecorder {
    pub const fn new(enabled: bool) -> Self {
        Self {
            mode: if enabled {
                ProfileMode::Profile
            } else {
                ProfileMode::Normal
            },
            metrics: [MetricSnapshot {
                samples: 0,
                work_units: 0,
                total_ns: 0,
                max_ns: 0,
                histogram: [0; 64],
            }; ProfileMetric::COUNT],
        }
    }

    pub const fn is_enabled(&self) -> bool {
        !matches!(self.mode, ProfileMode::Normal)
    }

    pub const fn mode(&self) -> ProfileMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: ProfileMode) {
        self.mode = mode;
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.mode = if enabled {
            ProfileMode::Profile
        } else {
            ProfileMode::Normal
        };
    }

    /// Record an externally measured host duration in nanoseconds.
    ///
    /// Saturating counters avoid wraparound. This method is intentionally
    /// explicit so callers can use a platform-specific clock or pre-measured
    /// spans without coupling profiling to virtual time.
    pub fn record_ns(&mut self, metric: ProfileMetric, elapsed_ns: u64) {
        self.record_work(metric, elapsed_ns, 0);
    }

    /// Record a host duration together with the amount of work it covered.
    /// Work units are metadata only; they never affect emulated state or time.
    pub fn record_work(&mut self, metric: ProfileMetric, elapsed_ns: u64, work_units: u64) {
        if !self.is_enabled() {
            return;
        }

        let stats = &mut self.metrics[metric.index()];
        stats.samples = stats.samples.saturating_add(1);
        stats.work_units = stats.work_units.saturating_add(work_units);
        stats.total_ns = stats.total_ns.saturating_add(elapsed_ns);
        stats.max_ns = stats.max_ns.max(elapsed_ns);
        let bucket = if elapsed_ns <= 1 {
            0
        } else {
            ((u64::BITS - (elapsed_ns - 1).leading_zeros()) as usize).min(63)
        };
        stats.histogram[bucket] = stats.histogram[bucket].saturating_add(1);
    }

    /// Time one host-side operation when enabled; otherwise call it directly.
    ///
    /// Nested calls are inclusive. Do not use nested metric spans as exclusive
    /// attribution; instrument disjoint regions for component-cost accounting.
    #[inline]
    pub fn measure<R>(&mut self, metric: ProfileMetric, operation: impl FnOnce() -> R) -> R {
        self.measure_work(metric, 0, operation)
    }

    /// Time one host-side operation and associate its measured workload units.
    ///
    /// Units describe the workload associated with the call; if it returns an
    /// error, they may represent attempted rather than completed work.
    #[inline]
    pub fn measure_work<R>(
        &mut self,
        metric: ProfileMetric,
        work_units: u64,
        operation: impl FnOnce() -> R,
    ) -> R {
        if !self.is_enabled() {
            return operation();
        }

        let start = Instant::now();
        let result = operation();
        let elapsed = start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        self.record_work(metric, elapsed, work_units);
        result
    }

    pub fn snapshot(&self) -> ProfileSnapshot {
        ProfileSnapshot {
            metrics: self.metrics,
        }
    }

    pub fn reset(&mut self) {
        self.metrics = [MetricSnapshot::default(); ProfileMetric::COUNT];
    }
}

impl Default for ProfileRecorder {
    fn default() -> Self {
        Self::new(false)
    }
}

#[cfg(test)]
mod tests {
    use super::{ProfileMetric, ProfileRecorder};

    #[test]
    fn disabled_profiler_does_not_record_and_preserves_result() {
        let mut profiler = ProfileRecorder::default();
        let result = profiler.measure(ProfileMetric::Z80, || 42);
        assert_eq!(result, 42);
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Z80).samples, 0);
    }

    #[test]
    fn records_duration_and_logarithmic_percentiles() {
        let mut profiler = ProfileRecorder::new(true);
        for elapsed in [1, 2, 3, 4, 8, 16, 32, 64, 128, 256] {
            profiler.record_ns(ProfileMetric::Vdp, elapsed);
        }

        let snapshot = profiler.snapshot();
        let stats = snapshot.metric(ProfileMetric::Vdp);
        assert_eq!(stats.samples, 10);
        assert_eq!(stats.total_ns, 514);
        assert_eq!(stats.max_ns, 256);
        assert_eq!(stats.mean_ns(), Some(51));
        assert_eq!(stats.percentile_upper_bound_ns(50), Some(8));
        assert_eq!(stats.percentile_upper_bound_ns(95), Some(256));
        assert_eq!(stats.percentile_upper_bound_ns(99), Some(256));
    }

    #[test]
    fn machine_total_is_kept_separate_from_component_metrics() {
        let mut profiler = ProfileRecorder::new(true);
        profiler.record_ns(ProfileMetric::Z80, 100);
        profiler.record_ns(ProfileMetric::BusMemory, 50);
        profiler.record_ns(ProfileMetric::MachineTotal, 180);

        let snapshot = profiler.snapshot();
        assert_eq!(snapshot.metric(ProfileMetric::Z80).total_ns, 100);
        assert_eq!(snapshot.metric(ProfileMetric::BusMemory).total_ns, 50);
        assert_eq!(snapshot.metric(ProfileMetric::MachineTotal).total_ns, 180);
    }

    #[test]
    fn reset_clears_all_metrics_and_can_be_reused() {
        let mut profiler = ProfileRecorder::new(true);
        profiler.record_ns(ProfileMetric::Psg, 10);
        profiler.reset();
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Psg).samples, 0);
        profiler.record_ns(ProfileMetric::Psg, 20);
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Psg).total_ns, 20);
    }

    #[test]
    fn invalid_percentile_and_empty_metric_return_none() {
        let profiler = ProfileRecorder::new(true);
        let snapshot = profiler.snapshot();
        let stats = snapshot.metric(ProfileMetric::Chronos);
        assert_eq!(stats.percentile_upper_bound_ns(0), None);
        assert_eq!(stats.percentile_upper_bound_ns(101), None);
        assert_eq!(stats.percentile_upper_bound_ns(50), None);
    }

    #[test]
    fn maximum_duration_stays_inside_the_fixed_histogram() {
        let mut profiler = ProfileRecorder::new(true);
        profiler.record_ns(ProfileMetric::MachineTotal, u64::MAX);
        let snapshot = profiler.snapshot();
        let stats = snapshot.metric(ProfileMetric::MachineTotal);
        assert_eq!(stats.samples, 1);
        assert_eq!(stats.percentile_upper_bound_ns(99), Some(u64::MAX));
    }

    #[test]
    fn measure_work_records_the_associated_workload_units() {
        let mut profiler = ProfileRecorder::new(true);
        let result = profiler.measure_work(ProfileMetric::Z80, 4, || 42);
        assert_eq!(result, 42);
        let snapshot = profiler.snapshot();
        let stats = snapshot.metric(ProfileMetric::Z80);
        assert_eq!(stats.samples, 1);
        assert_eq!(stats.work_units, 4);
    }

    #[test]
    fn disabled_recording_is_a_noop() {
        let mut profiler = ProfileRecorder::new(false);
        profiler.record_ns(ProfileMetric::Psg, 123);
        profiler.record_work(ProfileMetric::Psg, 123, 4);
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Psg).samples, 0);
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Psg).work_units, 0);
    }

    #[test]
    fn snapshot_merge_and_interval_delta_preserve_work_and_histogram_counts() {
        let mut recorder = ProfileRecorder::new(true);
        recorder.record_work(ProfileMetric::Z80, 4, 2);
        let before = recorder.snapshot();
        recorder.record_work(ProfileMetric::Z80, 7, 3);
        let after = recorder.snapshot();

        let delta = after.delta_since(&before);
        let delta_stats = delta.metric(ProfileMetric::Z80);
        assert_eq!(delta_stats.samples, 1);
        assert_eq!(delta_stats.work_units, 3);
        assert_eq!(delta_stats.total_ns, 7);
        assert_eq!(delta_stats.max_ns, 8);
        assert_eq!(after.metric(ProfileMetric::Z80).max_ns, 7);

        let mut merged = before;
        merged.merge(&delta);
        let merged_stats = merged.metric(ProfileMetric::Z80);
        let after_stats = after.metric(ProfileMetric::Z80);
        assert_eq!(merged_stats.samples, after_stats.samples);
        assert_eq!(merged_stats.work_units, after_stats.work_units);
        assert_eq!(merged_stats.total_ns, after_stats.total_ns);
        assert_eq!(merged_stats.histogram, after_stats.histogram);
        assert_eq!(merged_stats.max_ns, 8);
    }

    #[test]
    fn profile_mode_switches_without_resetting_existing_samples() {
        let mut profiler = ProfileRecorder::default();
        profiler.set_mode(super::ProfileMode::Deep);
        profiler.record_work(ProfileMetric::Z80, 10, 3);
        assert_eq!(profiler.mode(), super::ProfileMode::Deep);
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Z80).work_units, 3);
        profiler.set_mode(super::ProfileMode::Normal);
        profiler.record_work(ProfileMetric::Z80, 20, 4);
        assert_eq!(profiler.snapshot().metric(ProfileMetric::Z80).work_units, 3);
    }
}
