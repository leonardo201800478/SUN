use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use sun_chronos_bench::{
    BTreeAgenda, BinaryHeapAgenda, SortedVecAgenda, WorkloadResult, run_workload,
    standard_workloads,
};
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};

const OPERATIONS_PER_SAMPLE: u64 = 10_000;
const WARMUP_RUNS: usize = 3;
const SAMPLES: usize = 101;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);
static CURRENT_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_BYTES: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

fn update_peak(value: usize) {
    let mut peak = PEAK_BYTES.load(Ordering::Relaxed);
    while value > peak {
        match PEAK_BYTES.compare_exchange_weak(peak, value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(observed) => peak = observed,
        }
    }
}

fn record_allocation(size: usize) {
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
    let current = CURRENT_BYTES.fetch_add(size, Ordering::Relaxed) + size;
    update_peak(current);
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            record_allocation(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
        CURRENT_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size, Ordering::Relaxed);
            if new_size >= layout.size() {
                let delta = new_size - layout.size();
                let current = CURRENT_BYTES.fetch_add(delta, Ordering::Relaxed) + delta;
                update_peak(current);
            } else {
                CURRENT_BYTES.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
            }
        }
        new_pointer
    }
}

#[derive(Clone, Copy)]
struct AllocationStats {
    allocations: usize,
    allocated_bytes: usize,
    peak_live_bytes: usize,
}

fn reset_allocation_stats() -> usize {
    let baseline = CURRENT_BYTES.load(Ordering::Relaxed);
    ALLOCATIONS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    PEAK_BYTES.store(baseline, Ordering::Relaxed);
    baseline
}

fn read_allocation_stats(baseline: usize) -> AllocationStats {
    AllocationStats {
        allocations: ALLOCATIONS.load(Ordering::Relaxed),
        allocated_bytes: ALLOCATED_BYTES.load(Ordering::Relaxed),
        peak_live_bytes: PEAK_BYTES.load(Ordering::Relaxed).saturating_sub(baseline),
    }
}

#[derive(Clone, Copy, Default)]
struct BenchOutput {
    digest: u64,
    storage_estimate_bytes: usize,
    peak_pending: usize,
    peak_stale: usize,
}

impl From<WorkloadResult> for BenchOutput {
    fn from(result: WorkloadResult) -> Self {
        Self {
            digest: result.digest,
            storage_estimate_bytes: result.peak_storage_estimate_bytes,
            peak_pending: result.peak_pending,
            peak_stale: result.peak_stale,
        }
    }
}

struct BenchStats {
    p50_ns_per_op: f64,
    p95_ns_per_op: f64,
    p99_ns_per_op: f64,
    average_allocations: f64,
    average_allocated_bytes: f64,
    peak_live_bytes: usize,
    output: BenchOutput,
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = ((sorted.len() - 1) as f64 * fraction).ceil() as usize;
    sorted[index]
}

fn measure<F>(operations: u64, samples: usize, mut run: F) -> BenchStats
where
    F: FnMut() -> BenchOutput,
{
    let mut durations = Vec::with_capacity(samples);
    let mut allocations = Vec::with_capacity(samples);
    let mut allocated_bytes = Vec::with_capacity(samples);
    let mut peak_live_bytes = Vec::with_capacity(samples);
    let mut last_output = None;
    let mut expected_digest = None;

    for _ in 0..WARMUP_RUNS {
        black_box(run());
    }

    for _ in 0..samples {
        let baseline = reset_allocation_stats();
        let started = Instant::now();
        let output = black_box(run());
        let elapsed = started.elapsed();
        let allocation_stats = read_allocation_stats(baseline);

        if let Some(expected) = expected_digest {
            assert_eq!(
                output.digest, expected,
                "benchmark output changed across samples"
            );
        } else {
            expected_digest = Some(output.digest);
        }
        last_output = Some(output);

        durations.push(elapsed.as_nanos() as f64 / operations as f64);
        allocations.push(allocation_stats.allocations as f64);
        allocated_bytes.push(allocation_stats.allocated_bytes as f64);
        peak_live_bytes.push(allocation_stats.peak_live_bytes);
    }

    durations.sort_by(f64::total_cmp);
    allocations.sort_by(f64::total_cmp);
    allocated_bytes.sort_by(f64::total_cmp);
    peak_live_bytes.sort_unstable();

    BenchStats {
        p50_ns_per_op: percentile(&durations, 0.50),
        p95_ns_per_op: percentile(&durations, 0.95),
        p99_ns_per_op: percentile(&durations, 0.99),
        average_allocations: allocations.iter().sum::<f64>() / samples as f64,
        average_allocated_bytes: allocated_bytes.iter().sum::<f64>() / samples as f64,
        peak_live_bytes: *peak_live_bytes.last().unwrap_or(&0),
        output: last_output.unwrap_or_default(),
    }
}

fn print_row(kind: &str, scenario: &str, candidate: &str, operations: u64, stats: &BenchStats) {
    println!(
        "{kind},{scenario},{candidate},{operations},{SAMPLES},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{},{},{}",
        stats.p50_ns_per_op,
        stats.p95_ns_per_op,
        stats.p99_ns_per_op,
        stats.average_allocations,
        stats.average_allocated_bytes,
        stats.peak_live_bytes,
        stats.output.storage_estimate_bytes,
        stats.output.peak_pending,
        stats.output.peak_stale,
        stats.output.digest
    );
}

#[derive(Clone, Copy)]
enum TimeOperation {
    Advance,
    Preview,
    FutureEdge,
    SnapshotRestore,
    RationalCompare,
}

impl TimeOperation {
    fn label(self) -> &'static str {
        match self {
            Self::Advance => "advance",
            Self::Preview => "preview",
            Self::FutureEdge => "future_edge",
            Self::SnapshotRestore => "snapshot_restore",
            Self::RationalCompare => "rational_compare",
        }
    }
}

fn run_time_operation(operation: TimeOperation, ratio: ClockRatio, start: u128) -> BenchOutput {
    let start_time = MachineTime::from_ticks(start);
    let mut digest = 0x8422_2325_cbf2_9ce4_u64;

    match operation {
        TimeOperation::Advance => {
            let mut domain = ClockDomain::new(ratio, start_time);
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let target = MachineTime::from_ticks(start + index);
                let cycles = domain.advance_to(target).unwrap();
                digest = digest.rotate_left(7) ^ cycles as u64;
            }
        }
        TimeOperation::Preview => {
            let domain = ClockDomain::new(ratio, start_time);
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let target = MachineTime::from_ticks(start + index);
                let preview = black_box(domain.preview_advance_to(target).unwrap());
                let next = preview.snapshot();
                digest = digest.rotate_left(3) ^ next.total_cycles as u64 ^ next.phase as u64;
            }
        }
        TimeOperation::FutureEdge => {
            let domain = ClockDomain::new(ratio, start_time);
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let edge = domain.edge_time_after(index).unwrap();
                digest = digest.rotate_left(5)
                    ^ edge.whole_ticks().ticks() as u64
                    ^ edge.fractional_numerator();
            }
        }
        TimeOperation::SnapshotRestore => {
            let mut domain = ClockDomain::new(ratio, start_time);
            domain
                .advance_to(MachineTime::from_ticks(
                    start + u128::from(OPERATIONS_PER_SAMPLE),
                ))
                .unwrap();
            let snapshot = domain.snapshot();
            for _ in 0..OPERATIONS_PER_SAMPLE {
                let restored = ClockDomain::restore(snapshot).unwrap();
                digest = digest.rotate_left(1) ^ restored.total_cycles() as u64;
            }
        }
        TimeOperation::RationalCompare => {
            use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use sun_chronos_bench::{
    BTreeAgenda, BinaryHeapAgenda, SortedVecAgenda, WorkloadResult, run_workload,
    standard_workloads,
};
use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};

const OPERATIONS_PER_SAMPLE: u64 = 10_000;
const WARMUP_RUNS: usize = 3;
const SAMPLES: usize = 101;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);
static CURRENT_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_BYTES: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

fn update_peak(value: usize) {
    let mut peak = PEAK_BYTES.load(Ordering::Relaxed);
    while value > peak {
        match PEAK_BYTES.compare_exchange_weak(peak, value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(observed) => peak = observed,
        }
    }
}

fn record_allocation(size: usize) {
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
    ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
    let current = CURRENT_BYTES.fetch_add(size, Ordering::Relaxed) + size;
    update_peak(current);
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            record_allocation(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
        CURRENT_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size, Ordering::Relaxed);
            if new_size >= layout.size() {
                let delta = new_size - layout.size();
                let current = CURRENT_BYTES.fetch_add(delta, Ordering::Relaxed) + delta;
                update_peak(current);
            } else {
                CURRENT_BYTES.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
            }
        }
        new_pointer
    }
}

#[derive(Clone, Copy)]
struct AllocationStats {
    allocations: usize,
    allocated_bytes: usize,
    peak_live_bytes: usize,
}

fn reset_allocation_stats() -> usize {
    let baseline = CURRENT_BYTES.load(Ordering::Relaxed);
    ALLOCATIONS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    PEAK_BYTES.store(baseline, Ordering::Relaxed);
    baseline
}

fn read_allocation_stats(baseline: usize) -> AllocationStats {
    AllocationStats {
        allocations: ALLOCATIONS.load(Ordering::Relaxed),
        allocated_bytes: ALLOCATED_BYTES.load(Ordering::Relaxed),
        peak_live_bytes: PEAK_BYTES.load(Ordering::Relaxed).saturating_sub(baseline),
    }
}

#[derive(Clone, Copy, Default)]
struct BenchOutput {
    digest: u64,
    storage_estimate_bytes: usize,
    peak_pending: usize,
    peak_stale: usize,
}

impl From<WorkloadResult> for BenchOutput {
    fn from(result: WorkloadResult) -> Self {
        Self {
            digest: result.digest,
            storage_estimate_bytes: result.peak_storage_estimate_bytes,
            peak_pending: result.peak_pending,
            peak_stale: result.peak_stale,
        }
    }
}

struct BenchStats {
    p50_ns_per_op: f64,
    p95_ns_per_op: f64,
    p99_ns_per_op: f64,
    average_allocations: f64,
    average_allocated_bytes: f64,
    peak_live_bytes: usize,
    output: BenchOutput,
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = ((sorted.len() - 1) as f64 * fraction).ceil() as usize;
    sorted[index]
}

fn measure<F>(operations: u64, samples: usize, mut run: F) -> BenchStats
where
    F: FnMut() -> BenchOutput,
{
    let mut durations = Vec::with_capacity(samples);
    let mut allocations = Vec::with_capacity(samples);
    let mut allocated_bytes = Vec::with_capacity(samples);
    let mut peak_live_bytes = Vec::with_capacity(samples);
    let mut last_output = None;
    let mut expected_digest = None;

    for _ in 0..WARMUP_RUNS {
        black_box(run());
    }

    for _ in 0..samples {
        let baseline = reset_allocation_stats();
        let started = Instant::now();
        let output = black_box(run());
        let elapsed = started.elapsed();
        let allocation_stats = read_allocation_stats(baseline);

        if let Some(expected) = expected_digest {
            assert_eq!(
                output.digest, expected,
                "benchmark output changed across samples"
            );
        } else {
            expected_digest = Some(output.digest);
        }
        last_output = Some(output);

        durations.push(elapsed.as_nanos() as f64 / operations as f64);
        allocations.push(allocation_stats.allocations as f64);
        allocated_bytes.push(allocation_stats.allocated_bytes as f64);
        peak_live_bytes.push(allocation_stats.peak_live_bytes);
    }

    durations.sort_by(f64::total_cmp);
    allocations.sort_by(f64::total_cmp);
    allocated_bytes.sort_by(f64::total_cmp);
    peak_live_bytes.sort_unstable();

    BenchStats {
        p50_ns_per_op: percentile(&durations, 0.50),
        p95_ns_per_op: percentile(&durations, 0.95),
        p99_ns_per_op: percentile(&durations, 0.99),
        average_allocations: allocations.iter().sum::<f64>() / samples as f64,
        average_allocated_bytes: allocated_bytes.iter().sum::<f64>() / samples as f64,
        peak_live_bytes: *peak_live_bytes.last().unwrap_or(&0),
        output: last_output.unwrap_or_default(),
    }
}

fn print_row(kind: &str, scenario: &str, candidate: &str, operations: u64, stats: &BenchStats) {
    println!(
        "{kind},{scenario},{candidate},{operations},{SAMPLES},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{},{},{}",
        stats.p50_ns_per_op,
        stats.p95_ns_per_op,
        stats.p99_ns_per_op,
        stats.average_allocations,
        stats.average_allocated_bytes,
        stats.peak_live_bytes,
        stats.output.storage_estimate_bytes,
        stats.output.peak_pending,
        stats.output.peak_stale,
        stats.output.digest
    );
}

#[derive(Clone, Copy)]
enum TimeOperation {
    Advance,
    Preview,
    FutureEdge,
    SnapshotRestore,
    RationalCompare,
}

impl TimeOperation {
    fn label(self) -> &'static str {
        match self {
            Self::Advance => "advance",
            Self::Preview => "preview",
            Self::FutureEdge => "future_edge",
            Self::SnapshotRestore => "snapshot_restore",
            Self::RationalCompare => "rational_compare",
        }
    }
}

fn run_time_operation(operation: TimeOperation, ratio: ClockRatio, start: u128) -> BenchOutput {
    let start_time = MachineTime::from_ticks(start);
    let mut digest = 0x8422_2325_cbf2_9ce4_u64;

    match operation {
        TimeOperation::Advance => {
            let mut domain = ClockDomain::new(ratio, start_time);
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let target = MachineTime::from_ticks(start + index);
                let cycles = domain.advance_to(target).unwrap();
                digest = digest.rotate_left(7) ^ cycles as u64;
            }
        }
        TimeOperation::Preview => {
            let domain = ClockDomain::new(ratio, start_time);
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let target = MachineTime::from_ticks(start + index);
                let preview = black_box(domain.preview_advance_to(target).unwrap());
                let next = preview.snapshot();
                digest = digest.rotate_left(3) ^ next.total_cycles as u64 ^ next.phase as u64;
            }
        }
        TimeOperation::FutureEdge => {
            let domain = ClockDomain::new(ratio, start_time);
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let edge = domain.edge_time_after(index).unwrap();
                digest = digest.rotate_left(5)
                    ^ edge.whole_ticks().ticks() as u64
                    ^ edge.fractional_numerator();
            }
        }
        TimeOperation::SnapshotRestore => {
            let mut domain = ClockDomain::new(ratio, start_time);
            domain
                .advance_to(MachineTime::from_ticks(
                    start + u128::from(OPERATIONS_PER_SAMPLE),
                ))
                .unwrap();
            let snapshot = domain.snapshot();
            for _ in 0..OPERATIONS_PER_SAMPLE {
                let restored = ClockDomain::restore(snapshot).unwrap();
                digest = digest.rotate_left(1) ^ restored.total_cycles() as u64;
            }
        }
        TimeOperation::RationalCompare => {
            let phase = if ratio.denominator() > 1 { 1 } else { 0 };
            let first_domain = ClockDomain::with_phase(ratio, start_time, 0).unwrap();
            let second_domain = ClockDomain::with_phase(ratio, start_time, phase).unwrap();
            let first = first_domain.edge_time_after(1).unwrap();
            let second = if ratio.denominator() == 1 {
                first_domain.edge_time_after(2).unwrap()
            } else {
                second_domain.edge_time_after(1).unwrap()
            };
            for _ in 0..OPERATIONS_PER_SAMPLE {
                let value = match black_box(&first).cmp(black_box(&second)) {
                    std::cmp::Ordering::Less => 1,
                    std::cmp::Ordering::Equal => 2,
                    std::cmp::Ordering::Greater => 3,
                };
                digest = digest.rotate_left(1) ^ value;
            }
        }
    }

    BenchOutput {
        digest,
        ..BenchOutput::default()
    }
}

trait WidthWord: Copy + Ord {
    fn from_u128(value: u128) -> Option<Self>;
    fn to_u128(self) -> u128;
    fn checked_add(self, rhs: Self) -> Option<Self>;
    fn checked_sub(self, rhs: Self) -> Option<Self>;
    fn checked_mul(self, rhs: Self) -> Option<Self>;
    fn div_word(self, rhs: Self) -> Self;
    fn rem_word(self, rhs: Self) -> Self;
}

impl WidthWord for u64 {
    fn from_u128(value: u128) -> Option<Self> {
        u64::try_from(value).ok()
    }

    fn to_u128(self) -> u128 {
        u128::from(self)
    }

    fn checked_add(self, rhs: Self) -> Option<Self> {
        u64::checked_add(self, rhs)
    }

    fn checked_sub(self, rhs: Self) -> Option<Self> {
        u64::checked_sub(self, rhs)
    }

    fn checked_mul(self, rhs: Self) -> Option<Self> {
        u64::checked_mul(self, rhs)
    }

    fn div_word(self, rhs: Self) -> Self {
        self / rhs
    }

    fn rem_word(self, rhs: Self) -> Self {
        self % rhs
    }
}

impl WidthWord for u128 {
    fn from_u128(value: u128) -> Option<Self> {
        Some(value)
    }

    fn to_u128(self) -> u128 {
        self
    }

    fn checked_add(self, rhs: Self) -> Option<Self> {
        u128::checked_add(self, rhs)
    }

    fn checked_sub(self, rhs: Self) -> Option<Self> {
        u128::checked_sub(self, rhs)
    }

    fn checked_mul(self, rhs: Self) -> Option<Self> {
        u128::checked_mul(self, rhs)
    }

    fn div_word(self, rhs: Self) -> Self {
        self / rhs
    }

    fn rem_word(self, rhs: Self) -> Self {
        self % rhs
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WidthSnapshot<W> {
    now: W,
    total_cycles: W,
    phase: W,
    numerator: u64,
    denominator: u64,
}

#[derive(Clone, Copy)]
struct WidthDomain<W> {
    state: WidthSnapshot<W>,
}

impl<W: WidthWord> WidthDomain<W> {
    fn new(ratio: ClockRatio, now: W, phase: W) -> Option<Self> {
        if phase.to_u128() >= u128::from(ratio.denominator()) {
            return None;
        }
        Some(Self {
            state: WidthSnapshot {
                now,
                total_cycles: W::from_u128(0)?,
                phase,
                numerator: ratio.numerator(),
                denominator: ratio.denominator(),
            },
        })
    }

    fn restore(snapshot: WidthSnapshot<W>) -> Self {
        Self { state: snapshot }
    }

    fn snapshot(self) -> WidthSnapshot<W> {
        self.state
    }

    fn preview_advance_to(&self, target: W) -> Option<WidthSnapshot<W>> {
        let numerator = W::from_u128(u128::from(self.state.numerator))?;
        let denominator = W::from_u128(u128::from(self.state.denominator))?;
        let elapsed = target.checked_sub(self.state.now)?;
        let whole = elapsed.div_word(denominator).checked_mul(numerator)?;
        let tail = elapsed
            .rem_word(denominator)
            .checked_mul(numerator)?
            .checked_add(self.state.phase)?;
        let delta_cycles = whole.checked_add(tail.div_word(denominator))?;
        let total_cycles = self.state.total_cycles.checked_add(delta_cycles)?;
        Some(WidthSnapshot {
            now: target,
            total_cycles,
            phase: tail.rem_word(denominator),
            ..self.state
        })
    }

    fn advance_to(&mut self, target: W) -> Option<W> {
        let previous_cycles = self.state.total_cycles;
        let next = self.preview_advance_to(target)?;
        let delta_cycles = next.total_cycles.checked_sub(previous_cycles)?;
        self.state = next;
        Some(delta_cycles)
    }

    fn edge_time_after(&self, index: W) -> Option<WidthRationalInstant<W>> {
        let numerator = W::from_u128(u128::from(self.state.numerator))?;
        let denominator = W::from_u128(u128::from(self.state.denominator))?;
        let quotient = index.div_word(numerator);
        let remainder = index.rem_word(numerator);
        let scaled_remainder = remainder.checked_mul(denominator)?;
        let base = quotient
            .checked_mul(denominator)?
            .checked_add(scaled_remainder.div_word(numerator))?;
        let edge_remainder = scaled_remainder.rem_word(numerator);
        let phase_quotient = self.state.phase.div_word(numerator);
        let phase_remainder = self.state.phase.rem_word(numerator);
        let mut whole_offset = base.checked_sub(phase_quotient)?;
        let fractional_numerator = if edge_remainder >= phase_remainder {
            edge_remainder.checked_sub(phase_remainder)?
        } else {
            whole_offset = whole_offset.checked_sub(W::from_u128(1)?)?;
            numerator
                .checked_add(edge_remainder)?
                .checked_sub(phase_remainder)?
        };
        let whole = self.state.now.checked_add(whole_offset)?;
        let fractional_numerator = u64::try_from(fractional_numerator.to_u128()).ok()?;
        let fractional_denominator = self.state.numerator;
        let divisor = gcd_u64(fractional_numerator, fractional_denominator);
        Some(WidthRationalInstant {
            whole,
            numerator: fractional_numerator / divisor,
            denominator: fractional_denominator / divisor,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WidthRationalInstant<W> {
    whole: W,
    numerator: u64,
    denominator: u64,
}

impl<W: WidthWord> Ord for WidthRationalInstant<W> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.whole.cmp(&other.whole).then_with(|| {
            (u128::from(self.numerator) * u128::from(other.denominator))
                .cmp(&(u128::from(other.numerator) * u128::from(self.denominator)))
        })
    }
}

impl<W: WidthWord> PartialOrd for WidthRationalInstant<W> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn gcd_u64(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

fn run_width_operation<W: WidthWord>(operation: TimeOperation, ratio: ClockRatio) -> BenchOutput {
    let mut digest = 0x8422_2325_cbf2_9ce4_u64;
    let start = W::from_u128(0).unwrap();
    let zero_phase = W::from_u128(0).unwrap();
    let domain = WidthDomain::<W>::new(ratio, start, zero_phase).unwrap();

    match operation {
        TimeOperation::Advance => {
            let mut domain = domain;
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let target = W::from_u128(index).unwrap();
                let cycles = domain.advance_to(target).unwrap();
                digest = digest.rotate_left(7) ^ cycles.to_u128() as u64;
            }
        }
        TimeOperation::Preview => {
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let target = W::from_u128(index).unwrap();
                let next = black_box(domain.preview_advance_to(target).unwrap());
                digest = digest.rotate_left(3)
                    ^ next.total_cycles.to_u128() as u64
                    ^ next.phase.to_u128() as u64;
            }
        }
        TimeOperation::FutureEdge => {
            for index in 1..=u128::from(OPERATIONS_PER_SAMPLE) {
                let edge = domain
                    .edge_time_after(W::from_u128(index).unwrap())
                    .unwrap();
                digest = digest.rotate_left(5) ^ edge.whole.to_u128() as u64 ^ edge.numerator;
            }
        }
        TimeOperation::SnapshotRestore => {
            let mut domain = domain;
            domain
                .advance_to(W::from_u128(u128::from(OPERATIONS_PER_SAMPLE)).unwrap())
                .unwrap();
            let snapshot = domain.snapshot();
            for _ in 0..OPERATIONS_PER_SAMPLE {
                let restored = WidthDomain::<W>::restore(snapshot);
                digest = digest.rotate_left(1) ^ restored.state.total_cycles.to_u128() as u64;
            }
        }
        TimeOperation::RationalCompare => {
            let phase = W::from_u128(if ratio.denominator() > 1 { 1 } else { 0 }).unwrap();
            let first = domain.edge_time_after(W::from_u128(1).unwrap()).unwrap();
            let second = if ratio.denominator() == 1 {
                domain.edge_time_after(W::from_u128(2).unwrap()).unwrap()
            } else {
                WidthDomain::<W>::new(ratio, start, phase)
                    .unwrap()
                    .edge_time_after(W::from_u128(1).unwrap())
                    .unwrap()
            };
            for _ in 0..OPERATIONS_PER_SAMPLE {
                let value = match black_box(&first).cmp(black_box(&second)) {
                    std::cmp::Ordering::Less => 1,
                    std::cmp::Ordering::Equal => 2,
                    std::cmp::Ordering::Greater => 3,
                };
                digest = digest.rotate_left(1) ^ value;
            }
        }
    }

    BenchOutput {
        digest,
        storage_estimate_bytes: std::mem::size_of::<WidthSnapshot<W>>(),
        ..BenchOutput::default()
    }
}

fn validate_width_candidate_boundaries() {
    let ratio = ClockRatio::new(3, 1).unwrap();
    let horizon = u128::from(u64::MAX / 3);
    let mut narrow = WidthDomain::<u64>::new(ratio, 0, 0).unwrap();
    assert_eq!(
        narrow.advance_to(u64::try_from(horizon).unwrap()),
        Some(u64::MAX)
    );
    let terminal = narrow.snapshot();
    assert_eq!(narrow.advance_to(u64::try_from(horizon + 1).unwrap()), None);
    assert_eq!(narrow.snapshot(), terminal);

    let mut wide = WidthDomain::<u128>::new(ratio, 0, 0).unwrap();
    assert_eq!(wide.advance_to(horizon + 1), Some(u128::from(u64::MAX) + 3));
}

fn benchmark_width_candidates() {
    validate_width_candidate_boundaries();
    let scenarios = [
        ("unit_1_1", ClockRatio::new(1, 1).unwrap()),
        ("half_edge_2_1", ClockRatio::new(2, 1).unwrap()),
        ("integer_3_1", ClockRatio::new(3, 1).unwrap()),
        ("fractional_3_2", ClockRatio::new(3, 2).unwrap()),
        (
            "pal_service_candidate",
            ClockRatio::new(10_640_684, 3_546_893).unwrap(),
        ),
    ];
    let operations = [
        TimeOperation::Advance,
        TimeOperation::Preview,
        TimeOperation::FutureEdge,
        TimeOperation::SnapshotRestore,
        TimeOperation::RationalCompare,
    ];

    for (scenario, ratio) in scenarios {
        for operation in operations {
            let narrow = measure(OPERATIONS_PER_SAMPLE, SAMPLES, || {
                run_width_operation::<u64>(operation, ratio)
            });
            let wide = measure(OPERATIONS_PER_SAMPLE, SAMPLES, || {
                run_width_operation::<u128>(operation, ratio)
            });
            let production = run_time_operation(operation, ratio, 0);
            assert_eq!(
                wide.output.digest, production.digest,
                "u128 candidate diverged from ClockDomain: {scenario}/{}",
                operation.label()
            );
            assert_eq!(
                narrow.output.digest, production.digest,
                "u64 candidate diverged from ClockDomain: {scenario}/{}",
                operation.label()
            );
            assert_eq!(
                narrow.output.digest,
                wide.output.digest,
                "u64/u128 semantic mismatch: {scenario}/{}",
                operation.label()
            );
            let narrow_label = format!(
                "u64_snap{}_rational{}",
                std::mem::size_of::<WidthSnapshot<u64>>(),
                std::mem::size_of::<WidthRationalInstant<u64>>()
            );
            print_row(
                "width",
                scenario,
                &narrow_label,
                OPERATIONS_PER_SAMPLE,
                &narrow,
            );
            let wide_label = format!(
                "u128_snap{}_rational{}",
                std::mem::size_of::<WidthSnapshot<u128>>(),
                std::mem::size_of::<WidthRationalInstant<u128>>()
            );
            print_row("width", scenario, &wide_label, OPERATIONS_PER_SAMPLE, &wide);
        }
    }
}

fn benchmark_time_operations() {
    let max = u64::MAX;
    let scenarios = [
        ("unit_1_1", ClockRatio::new(1, 1).unwrap(), 0),
        ("half_edge_2_1", ClockRatio::new(2, 1).unwrap(), 0),
        ("integer_3_1", ClockRatio::new(3, 1).unwrap(), 0),
        (
            "pal_service_candidate",
            ClockRatio::new(10_640_684, 3_546_893).unwrap(),
            0,
        ),
        ("fractional_3_2", ClockRatio::new(3, 2).unwrap(), 0),
        ("fractional_1_3", ClockRatio::new(1, 3).unwrap(), 0),
        ("u64_edge_ratio", ClockRatio::new(max, max - 1).unwrap(), 0),
        (
            "near_u128_limit",
            ClockRatio::new(1, 1).unwrap(),
            u128::MAX - u128::from(OPERATIONS_PER_SAMPLE) - 1,
        ),
    ];
    let operations = [
        TimeOperation::Advance,
        TimeOperation::Preview,
        TimeOperation::FutureEdge,
        TimeOperation::SnapshotRestore,
        TimeOperation::RationalCompare,
    ];

    for (scenario, ratio, start) in scenarios {
        for operation in operations {
            let stats = measure(OPERATIONS_PER_SAMPLE, SAMPLES, || {
                run_time_operation(operation, ratio, start)
            });
            print_row(
                "time",
                scenario,
                operation.label(),
                OPERATIONS_PER_SAMPLE,
                &stats,
            );
        }
    }
}

fn benchmark_agenda_candidates() {
    for workload in standard_workloads() {
        let sorted_reference = run_workload::<SortedVecAgenda>(&workload);
        let heap_reference = run_workload::<BinaryHeapAgenda>(&workload);
        let tree_reference = run_workload::<BTreeAgenda>(&workload);
        assert_eq!(
            sorted_reference.digest, heap_reference.digest,
            "heap semantic mismatch in {}",
            workload.name
        );
        assert_eq!(
            sorted_reference.digest, tree_reference.digest,
            "tree semantic mismatch in {}",
            workload.name
        );

        let sorted = measure(workload.operations.len() as u64, SAMPLES, || {
            run_workload::<SortedVecAgenda>(&workload).into()
        });
        print_row(
            "agenda",
            workload.name,
            "sorted_vec",
            workload.operations.len() as u64,
            &sorted,
        );

        let heap = measure(workload.operations.len() as u64, SAMPLES, || {
            run_workload::<BinaryHeapAgenda>(&workload).into()
        });
        print_row(
            "agenda",
            workload.name,
            "binary_heap_lazy_generation",
            workload.operations.len() as u64,
            &heap,
        );

        let tree = measure(workload.operations.len() as u64, SAMPLES, || {
            run_workload::<BTreeAgenda>(&workload).into()
        });
        print_row(
            "agenda",
            workload.name,
            "btree_map_indexed",
            workload.operations.len() as u64,
            &tree,
        );
    }
}

fn main() {
    println!(
        "# os={},arch={},warmup_runs={},samples={},time_operations_per_sample={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        WARMUP_RUNS,
        SAMPLES,
        OPERATIONS_PER_SAMPLE
    );
    println!(
        "kind,scenario,candidate,operations,samples,p50_ns_per_op,p95_ns_per_op,p99_ns_per_op,avg_allocations,avg_allocated_bytes,peak_live_bytes,storage_estimate_bytes,peak_pending,peak_stale,digest"
    );
    benchmark_time_operations();
    benchmark_width_candidates();
    benchmark_agenda_candidates();
}
