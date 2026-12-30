#![forbid(unsafe_code)]

//! Exact profile-time primitives for SUN V2 CHRONOS.
//! This crate does not schedule events or assign physical phase precedence.
//! The integer/rational encoding is a candidate pending profile proofs and benchmarks.

use core::{cmp::Ordering, fmt};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MachineTime(u128);

impl MachineTime {
    pub const ZERO: Self = Self(0);
    pub const fn from_ticks(ticks: u128) -> Self {
        Self(ticks)
    }
    pub const fn ticks(self) -> u128 {
        self.0
    }
    pub const fn checked_add(self, ticks: u128) -> Option<Self> {
        match self.0.checked_add(ticks) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
    pub const fn checked_duration_since(self, earlier: Self) -> Option<u128> {
        self.0.checked_sub(earlier.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RationalInstant {
    whole: MachineTime,
    numerator: u64,
    denominator: u64,
}

impl RationalInstant {
    fn new(whole: MachineTime, numerator: u64, denominator: u64) -> Self {
        if numerator == 0 {
            return Self {
                whole,
                numerator: 0,
                denominator: 1,
            };
        }
        let gcd = gcd_u64(numerator, denominator);
        Self {
            whole,
            numerator: numerator / gcd,
            denominator: denominator / gcd,
        }
    }
    pub const fn whole_ticks(self) -> MachineTime {
        self.whole
    }
    pub const fn fractional_numerator(self) -> u64 {
        self.numerator
    }
    pub const fn fractional_denominator(self) -> u64 {
        self.denominator
    }
}

impl Ord for RationalInstant {
    fn cmp(&self, other: &Self) -> Ordering {
        self.whole.cmp(&other.whole).then_with(|| {
            (u128::from(self.numerator) * u128::from(other.denominator))
                .cmp(&(u128::from(other.numerator) * u128::from(self.denominator)))
        })
    }
}
impl PartialOrd for RationalInstant {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClockRatio {
    numerator: u64,
    denominator: u64,
}

impl ClockRatio {
    /// Construct a positive reduced ratio: local cycles per common master tick.
    pub const fn new(numerator: u64, denominator: u64) -> Result<Self, ClockError> {
        if numerator == 0 {
            return Err(ClockError::ZeroClockNumerator);
        }
        if denominator == 0 {
            return Err(ClockError::ZeroClockDenominator);
        }
        let gcd = gcd_u64(numerator, denominator);
        Ok(Self {
            numerator: numerator / gcd,
            denominator: denominator / gcd,
        })
    }
    pub const fn numerator(self) -> u64 {
        self.numerator
    }
    pub const fn denominator(self) -> u64 {
        self.denominator
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    ZeroClockNumerator,
    ZeroClockDenominator,
    TimeWentBackwards,
    ArithmeticOverflow,
    PhaseOutOfRange,
    ZeroEdgeIndex,
    InvalidClockHistory,
    StalePreview,
}

impl fmt::Display for ClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroClockNumerator => write!(f, "clock numerator must be positive"),
            Self::ZeroClockDenominator => write!(f, "clock denominator must be positive"),
            Self::TimeWentBackwards => write!(f, "clock domain cannot advance backwards"),
            Self::ArithmeticOverflow => write!(f, "profile-time arithmetic overflow"),
            Self::PhaseOutOfRange => write!(f, "clock phase is outside the ratio denominator"),
            Self::ZeroEdgeIndex => write!(f, "local edge index must be positive"),
            Self::InvalidClockHistory => write!(f, "clock-domain history is inconsistent"),
            Self::StalePreview => write!(f, "clock-domain preview is stale"),
        }
    }
}
impl std::error::Error for ClockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockDomainSnapshot {
    pub ratio: ClockRatio,
    pub time: MachineTime,
    pub total_cycles: u128,
    pub phase: u128,
    pub registration_start: MachineTime,
    pub initial_phase: u128,
}

#[must_use = "a preview has no effect until committed"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockDomainAdvance {
    source_ratio: ClockRatio,
    source: ClockDomainSnapshot,
    elapsed_cycles: u128,
    next: ClockDomainSnapshot,
}
impl ClockDomainAdvance {
    pub const fn elapsed_cycles(self) -> u128 {
        self.elapsed_cycles
    }
    pub const fn snapshot(self) -> ClockDomainSnapshot {
        self.next
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockDomain {
    ratio: ClockRatio,
    state: ClockDomainSnapshot,
}

impl ClockDomain {
    /// Start a domain at a profile timestamp with zero cycles and phase.
    pub const fn new(ratio: ClockRatio, start: MachineTime) -> Self {
        Self {
            ratio,
            state: ClockDomainSnapshot {
                ratio,
                time: start,
                total_cycles: 0,
                phase: 0,
                registration_start: start,
                initial_phase: 0,
            },
        }
    }

    /// Start a domain with an explicit rational remainder.
    pub const fn with_phase(
        ratio: ClockRatio,
        start: MachineTime,
        phase: u128,
    ) -> Result<Self, ClockError> {
        if phase >= ratio.denominator as u128 {
            return Err(ClockError::PhaseOutOfRange);
        }
        Ok(Self {
            ratio,
            state: ClockDomainSnapshot {
                ratio,
                time: start,
                total_cycles: 0,
                phase,
                registration_start: start,
                initial_phase: phase,
            },
        })
    }

    /// Restore only if counters and remainder match the complete exact history.
    pub fn restore(state: ClockDomainSnapshot) -> Result<Self, ClockError> {
        let ratio = state.ratio;
        let den = u128::from(ratio.denominator);
        if state.phase >= den || state.initial_phase >= den {
            return Err(ClockError::PhaseOutOfRange);
        }
        let elapsed = state
            .time
            .checked_duration_since(state.registration_start)
            .ok_or(ClockError::InvalidClockHistory)?;
        let (cycles, phase) = convert_elapsed(elapsed, ratio, state.initial_phase)?;
        if cycles != state.total_cycles || phase != state.phase {
            return Err(ClockError::InvalidClockHistory);
        }
        Ok(Self { ratio, state })
    }

    pub const fn ratio(&self) -> ClockRatio {
        self.ratio
    }
    pub const fn current_time(&self) -> MachineTime {
        self.state.time
    }
    pub const fn total_cycles(&self) -> u128 {
        self.state.total_cycles
    }
    pub const fn phase(&self) -> u128 {
        self.state.phase
    }
    pub const fn snapshot(&self) -> ClockDomainSnapshot {
        self.state
    }

    /// Prepare an exact advance without mutating this domain.
    #[inline]
    pub fn preview_advance_to(
        &self,
        target: MachineTime,
    ) -> Result<ClockDomainAdvance, ClockError> {
        let elapsed = target
            .checked_duration_since(self.state.time)
            .ok_or(ClockError::TimeWentBackwards)?;
        let (delta_cycles, phase) = convert_elapsed(elapsed, self.ratio, self.state.phase)?;
        let total_cycles = self
            .state
            .total_cycles
            .checked_add(delta_cycles)
            .ok_or(ClockError::ArithmeticOverflow)?;
        Ok(ClockDomainAdvance {
            source_ratio: self.ratio,
            source: self.state,
            elapsed_cycles: delta_cycles,
            next: ClockDomainSnapshot {
                time: target,
                total_cycles,
                phase,
                ..self.state
            },
        })
    }

    /// Commit a preview only if the source ratio and state are unchanged.
    #[inline]
    pub fn commit_advance(&mut self, advance: ClockDomainAdvance) -> Result<u128, ClockError> {
        if self.ratio != advance.source_ratio || self.state != advance.source {
            return Err(ClockError::StalePreview);
        }
        self.state = advance.next;
        Ok(advance.elapsed_cycles)
    }

    /// Advance monotonically; retained phase makes permitted chunking invariant.
    #[inline]
    pub fn advance_to(&mut self, target: MachineTime) -> Result<u128, ClockError> {
        let elapsed = target
            .checked_duration_since(self.state.time)
            .ok_or(ClockError::TimeWentBackwards)?;
        let (delta_cycles, phase) = convert_elapsed(elapsed, self.ratio, self.state.phase)?;
        let total_cycles = self
            .state
            .total_cycles
            .checked_add(delta_cycles)
            .ok_or(ClockError::ArithmeticOverflow)?;
        self.state.time = target;
        self.state.total_cycles = total_cycles;
        self.state.phase = phase;
        Ok(delta_cycles)
    }

    /// Exact common-time coordinate of a future local edge; never rounds to a tick.
    #[inline]
    pub fn edge_time_after(&self, index: u128) -> Result<RationalInstant, ClockError> {
        if index == 0 {
            return Err(ClockError::ZeroEdgeIndex);
        }
        let n = u128::from(self.ratio.numerator);
        let d = u128::from(self.ratio.denominator);
        if n == 1 {
            let whole_offset = if index == 1 {
                // Invariant: self.state.phase < d.
                d - self.state.phase
            } else {
                index
                    .checked_mul(d)
                    .and_then(|v| v.checked_sub(self.state.phase))
                    .ok_or(ClockError::ArithmeticOverflow)?
            };
            let whole = self
                .state
                .time
                .checked_add(whole_offset)
                .ok_or(ClockError::ArithmeticOverflow)?;
            return Ok(RationalInstant {
                whole,
                numerator: 0,
                denominator: 1,
            });
        }
        let q = index / n;
        let r = index % n;
        let scaled = r.checked_mul(d).ok_or(ClockError::ArithmeticOverflow)?;
        let base = q
            .checked_mul(d)
            .and_then(|v| v.checked_add(scaled / n))
            .ok_or(ClockError::ArithmeticOverflow)?;
        let rem = scaled % n;
        let phase_quotient = self.state.phase / n;
        let phase_remainder = self.state.phase % n;
        let whole_after_phase = base
            .checked_sub(phase_quotient)
            .ok_or(ClockError::ArithmeticOverflow)?;
        let (whole_offset, fractional) = if rem >= phase_remainder {
            (whole_after_phase, rem - phase_remainder)
        } else {
            (
                whole_after_phase
                    .checked_sub(1)
                    .ok_or(ClockError::ArithmeticOverflow)?,
                n + rem - phase_remainder,
            )
        };
        let whole = self
            .state
            .time
            .checked_add(whole_offset)
            .ok_or(ClockError::ArithmeticOverflow)?;
        let fractional = u64::try_from(fractional).map_err(|_| ClockError::ArithmeticOverflow)?;
        Ok(RationalInstant::new(
            whole,
            fractional,
            self.ratio.numerator,
        ))
    }
}

/// Convert elapsed common ticks into local cycles, preserving the exact remainder.
#[inline]
fn convert_elapsed(
    elapsed: u128,
    ratio: ClockRatio,
    phase: u128,
) -> Result<(u128, u128), ClockError> {
    let den = u128::from(ratio.denominator);
    if phase >= den {
        return Err(ClockError::PhaseOutOfRange);
    }
    if elapsed == 0 {
        return Ok((0, phase));
    }
    let num = u128::from(ratio.numerator);
    if den == 1 {
        let cycles = if num == 1 {
            elapsed
        } else {
            elapsed
                .checked_mul(num)
                .ok_or(ClockError::ArithmeticOverflow)?
        };
        return Ok((cycles, 0));
    }
    if elapsed == den {
        return Ok((num, phase));
    }
    if elapsed < den {
        if num == 1 {
            // phase < den <= u64::MAX and elapsed < den <= u64::MAX, so elapsed + phase cannot overflow u128.
            let tail = elapsed + phase;
            return if tail >= den {
                Ok((1, tail - den))
            } else {
                Ok((0, tail))
            };
        }
        let tail = elapsed
            .checked_mul(num)
            .and_then(|v| v.checked_add(phase))
            .ok_or(ClockError::ArithmeticOverflow)?;
        if tail <= u128::from(u64::MAX) {
            let t64 = tail as u64;
            let d64 = ratio.denominator;
            return Ok((u128::from(t64 / d64), u128::from(t64 % d64)));
        }
        return Ok((tail / den, tail % den));
    }
    let (q, r) = if elapsed <= u128::from(u64::MAX) {
        let e64 = elapsed as u64;
        let d64 = ratio.denominator;
        (u128::from(e64 / d64), u128::from(e64 % d64))
    } else {
        (elapsed / den, elapsed % den)
    };
    let tail = r
        .checked_mul(num)
        .and_then(|v| v.checked_add(phase))
        .ok_or(ClockError::ArithmeticOverflow)?;
    let whole = q.checked_mul(num).ok_or(ClockError::ArithmeticOverflow)?;
    let (tail_q, tail_r) = if tail <= u128::from(u64::MAX) {
        let t64 = tail as u64;
        let d64 = ratio.denominator;
        (u128::from(t64 / d64), u128::from(t64 % d64))
    } else {
        (tail / den, tail % den)
    };
    let cycles = whole
        .checked_add(tail_q)
        .ok_or(ClockError::ArithmeticOverflow)?;
    Ok((cycles, tail_r))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ratio(n: u64, d: u64) -> ClockRatio {
        ClockRatio::new(n, d).unwrap()
    }

    #[test]
    fn ratio_is_reduced_and_zero_components_are_rejected() {
        assert_eq!(ratio(12, 18), ratio(2, 3));
        assert_eq!(ClockRatio::new(0, 1), Err(ClockError::ZeroClockNumerator));
        assert_eq!(ClockRatio::new(1, 0), Err(ClockError::ZeroClockDenominator));
    }

    #[test]
    fn integer_and_fractional_advances_are_exact() {
        let mut integer = ClockDomain::new(ratio(4, 1), MachineTime::ZERO);
        assert_eq!(integer.advance_to(MachineTime::from_ticks(7)), Ok(28));

        let mut fractional = ClockDomain::new(ratio(2, 3), MachineTime::ZERO);
        assert_eq!(fractional.advance_to(MachineTime::from_ticks(1)), Ok(0));
        assert_eq!(fractional.phase(), 2);
        assert_eq!(fractional.advance_to(MachineTime::from_ticks(2)), Ok(1));
        assert_eq!(fractional.phase(), 1);
        assert_eq!(fractional.advance_to(MachineTime::from_ticks(3)), Ok(1));
        assert_eq!((fractional.total_cycles(), fractional.phase()), (2, 0));
    }

    #[test]
    fn arbitrary_chunking_matches_one_large_advance() {
        let clock = ratio(7, 12);
        let mut whole = ClockDomain::new(clock, MachineTime::ZERO);
        let mut chunks = ClockDomain::new(clock, MachineTime::ZERO);
        let end = 100_003_u128;
        whole.advance_to(MachineTime::from_ticks(end)).unwrap();
        let mut t = 0_u128;
        while t < end {
            t = (t + (t % 19) + 1).min(end);
            chunks.advance_to(MachineTime::from_ticks(t)).unwrap();
        }
        assert_eq!(chunks.snapshot(), whole.snapshot());
    }

    #[test]
    fn future_edges_are_exact_rational_instants() {
        let fast = ClockDomain::new(ratio(3, 2), MachineTime::ZERO);
        let a = fast.edge_time_after(1).unwrap();
        let b = fast.edge_time_after(2).unwrap();
        let c = fast.edge_time_after(3).unwrap();
        assert_eq!(
            (
                a.whole_ticks().ticks(),
                a.fractional_numerator(),
                a.fractional_denominator()
            ),
            (0, 2, 3)
        );
        assert_eq!(
            (
                b.whole_ticks().ticks(),
                b.fractional_numerator(),
                b.fractional_denominator()
            ),
            (1, 1, 3)
        );
        assert_eq!(
            (
                c.whole_ticks().ticks(),
                c.fractional_numerator(),
                c.fractional_denominator()
            ),
            (2, 0, 1)
        );
        let slow = ClockDomain::new(ratio(2, 3), MachineTime::ZERO);
        let edge = slow.edge_time_after(1).unwrap();
        assert_eq!(
            (
                edge.whole_ticks().ticks(),
                edge.fractional_numerator(),
                edge.fractional_denominator()
            ),
            (1, 1, 2)
        );
        assert!(a < edge);
        assert!(fast.edge_time_after(3).unwrap() < slow.edge_time_after(2).unwrap());
    }

    #[test]
    fn initial_phase_is_validated_and_used() {
        let mut domain = ClockDomain::with_phase(ratio(2, 3), MachineTime::ZERO, 1).unwrap();
        assert_eq!(domain.edge_time_after(1).unwrap().whole_ticks().ticks(), 1);
        assert_eq!(domain.advance_to(MachineTime::from_ticks(1)), Ok(1));
        assert_eq!(
            ClockDomain::with_phase(ratio(2, 3), MachineTime::ZERO, 3),
            Err(ClockError::PhaseOutOfRange)
        );

        let high_phase = ClockDomain::with_phase(ratio(1, 10), MachineTime::ZERO, 9).unwrap();
        let next_edge = high_phase.edge_time_after(1).unwrap();
        assert_eq!(
            (
                next_edge.whole_ticks().ticks(),
                next_edge.fractional_numerator(),
                next_edge.fractional_denominator()
            ),
            (1, 0, 1)
        );
    }

    #[test]
    fn preview_is_non_mutating_and_stale_commit_is_rejected() {
        let mut domain = ClockDomain::new(ratio(1, 1), MachineTime::ZERO);
        let preview = domain
            .preview_advance_to(MachineTime::from_ticks(10))
            .unwrap();
        assert_eq!(domain.total_cycles(), 0);
        domain.advance_to(MachineTime::from_ticks(5)).unwrap();
        assert_eq!(
            domain.commit_advance(preview),
            Err(ClockError::StalePreview)
        );
    }

    #[test]
    fn backward_advance_is_rejected_atomically() {
        let mut domain = ClockDomain::new(ratio(1, 1), MachineTime::from_ticks(8));
        let before = domain.snapshot();
        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(7)),
            Err(ClockError::TimeWentBackwards)
        );
        assert_eq!(domain.snapshot(), before);
    }

    #[test]
    fn restore_validates_conversion_history() {
        let mut domain =
            ClockDomain::with_phase(ratio(5, 7), MachineTime::from_ticks(11), 2).unwrap();
        domain.advance_to(MachineTime::from_ticks(101)).unwrap();
        let state = domain.snapshot();
        assert_eq!(ClockDomain::restore(state).unwrap().snapshot(), state);
        let mut invalid = state;
        invalid.total_cycles += 1;
        assert_eq!(
            ClockDomain::restore(invalid),
            Err(ClockError::InvalidClockHistory)
        );

        let mut wrong_ratio = state;
        wrong_ratio.ratio = ratio(7, 11);
        assert_eq!(
            ClockDomain::restore(wrong_ratio),
            Err(ClockError::InvalidClockHistory)
        );
    }

    #[test]
    fn overflow_and_zero_edge_are_explicit_and_atomic() {
        let mut domain = ClockDomain::new(ratio(2, 1), MachineTime::ZERO);
        let before = domain.snapshot();
        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(u128::MAX)),
            Err(ClockError::ArithmeticOverflow)
        );
        assert_eq!(domain.snapshot(), before);
        assert_eq!(domain.edge_time_after(0), Err(ClockError::ZeroEdgeIndex));
        let huge = ClockDomain::new(ratio(1, u64::MAX), MachineTime::ZERO);
        assert_eq!(
            huge.edge_time_after(u128::MAX),
            Err(ClockError::ArithmeticOverflow)
        );
    }

    // Deliberately simple, per-common-tick oracle. This is independent of the
    // quotient/remainder decomposition used by convert_elapsed.
    fn tick_oracle(
        numerator: u64,
        denominator: u64,
        initial_phase: u64,
        elapsed: u64,
    ) -> (u128, u128) {
        let mut cycles = 0_u128;
        let mut phase = u128::from(initial_phase);
        for _ in 0..elapsed {
            phase += u128::from(numerator);
            cycles += phase / u128::from(denominator);
            phase %= u128::from(denominator);
        }
        (cycles, phase)
    }

    #[test]
    fn exhaustive_small_ratios_match_independent_per_tick_oracle() {
        for raw_numerator in 1_u64..=9 {
            for raw_denominator in 1_u64..=9 {
                let clock = ratio(raw_numerator, raw_denominator);
                let numerator = clock.numerator();
                let denominator = clock.denominator();
                for initial_phase in 0_u64..denominator {
                    for elapsed in 0_u64..=48 {
                        let expected = tick_oracle(numerator, denominator, initial_phase, elapsed);
                        assert_eq!(
                            convert_elapsed(u128::from(elapsed), clock, u128::from(initial_phase),),
                            Ok(expected),
                            "ratio={numerator}/{denominator}, phase={initial_phase}, elapsed={elapsed}"
                        );

                        let mut one_shot = ClockDomain::with_phase(
                            clock,
                            MachineTime::ZERO,
                            u128::from(initial_phase),
                        )
                        .unwrap();
                        one_shot
                            .advance_to(MachineTime::from_ticks(u128::from(elapsed)))
                            .unwrap();
                        assert_eq!(
                            (one_shot.total_cycles(), one_shot.phase()),
                            expected,
                            "one-shot ratio={numerator}/{denominator}, phase={initial_phase}, elapsed={elapsed}"
                        );

                        let mut chunked = ClockDomain::with_phase(
                            clock,
                            MachineTime::ZERO,
                            u128::from(initial_phase),
                        )
                        .unwrap();
                        let mut at = 0_u64;
                        let mut stride = 1_u64;
                        while at < elapsed {
                            at = (at + stride).min(elapsed);
                            chunked
                                .advance_to(MachineTime::from_ticks(u128::from(at)))
                                .unwrap();
                            stride = (stride % 7) + 1;
                        }
                        assert_eq!(
                            chunked.snapshot(),
                            one_shot.snapshot(),
                            "chunked ratio={numerator}/{denominator}, phase={initial_phase}, elapsed={elapsed}"
                        );
                        assert_eq!(
                            ClockDomain::restore(chunked.snapshot()).unwrap().snapshot(),
                            chunked.snapshot()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn exhaustive_small_future_edges_match_independent_rational_equation() {
        for raw_numerator in 1_u64..=9 {
            for raw_denominator in 1_u64..=9 {
                let clock = ratio(raw_numerator, raw_denominator);
                let numerator = clock.numerator();
                let denominator = clock.denominator();
                for initial_phase in 0_u64..denominator {
                    let domain = ClockDomain::with_phase(
                        clock,
                        MachineTime::from_ticks(100),
                        u128::from(initial_phase),
                    )
                    .unwrap();
                    for edge_index in 1_u128..=32 {
                        // An edge k local cycles ahead is exactly
                        // (k * denominator - phase) / numerator common ticks.
                        let scaled =
                            edge_index * u128::from(denominator) - u128::from(initial_phase);
                        let whole = scaled / u128::from(numerator);
                        let remainder = scaled % u128::from(numerator);
                        let expected = RationalInstant::new(
                            MachineTime::from_ticks(100 + whole),
                            u64::try_from(remainder).unwrap(),
                            numerator,
                        );
                        assert_eq!(
                            domain.edge_time_after(edge_index),
                            Ok(expected),
                            "ratio={numerator}/{denominator}, phase={initial_phase}, edge={edge_index}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn accumulated_cycle_overflow_is_atomic() {
        let mut domain = ClockDomain::new(ratio(2, 1), MachineTime::ZERO);
        let split = u128::MAX / 2;
        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(split)),
            Ok(u128::MAX - 1)
        );
        let before = domain.snapshot();
        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(split + 1)),
            Err(ClockError::ArithmeticOverflow)
        );
        assert_eq!(domain.snapshot(), before);
    }

    #[test]
    fn rational_instant_ordering_is_exact_near_u64_product_limit() {
        let whole = MachineTime::from_ticks(u128::MAX);
        let first = RationalInstant::new(whole, u64::MAX - 1, u64::MAX);
        let second = RationalInstant::new(whole, u64::MAX - 2, u64::MAX - 1);
        assert_eq!(first.cmp(&second), Ordering::Greater);
    }
    #[test]
    fn three_to_one_ratio_has_exact_u128_conversion_horizon() {
        let horizon = u128::MAX / 3;
        let mut domain = ClockDomain::new(ratio(3, 1), MachineTime::ZERO);

        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(horizon)),
            Ok(u128::MAX)
        );
        let snapshot = domain.snapshot();
        let restored = ClockDomain::restore(snapshot).unwrap();
        assert_eq!(restored.total_cycles(), u128::MAX);
        assert_eq!(restored.phase(), 0);

        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(horizon + 1)),
            Err(ClockError::ArithmeticOverflow)
        );
        assert_eq!(domain.snapshot(), snapshot);

        let edge_domain = ClockDomain::new(ratio(3, 1), MachineTime::ZERO);
        let final_edge = edge_domain.edge_time_after(u128::MAX).unwrap();
        assert_eq!(final_edge.whole_ticks().ticks(), horizon);
        assert_eq!(final_edge.fractional_numerator(), 0);
        assert_eq!(final_edge.fractional_denominator(), 1);
    }

    #[test]
    fn pal_service_clock_candidates_have_exact_u128_horizon() {
        // R0 preserves the service-reference PAL candidates separately from
        // the MAME-derived 3/1 model. Their ratio is slightly greater than 3.
        let clock = ratio(10_640_684, 3_546_893);
        let horizon = 113_427_402_341_363_411_364_250_564_294_314_787_173_u128;
        let mut domain = ClockDomain::new(clock, MachineTime::ZERO);

        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(horizon)),
            Ok(u128::MAX)
        );
        let snapshot = domain.snapshot();
        assert_eq!(ClockDomain::restore(snapshot).unwrap().snapshot(), snapshot);

        assert_eq!(
            domain.advance_to(MachineTime::from_ticks(horizon + 1)),
            Err(ClockError::ArithmeticOverflow)
        );
        assert_eq!(domain.snapshot(), snapshot);

        // Reset phase is UNKNOWN for PAL. The maximum legal initial remainder
        // is the conservative phase bound and must also fail atomically next.
        let worst_phase = u128::from(clock.denominator() - 1);
        let conservative_horizon = 113_427_402_341_363_411_364_250_564_294_314_787_172_u128;
        let mut worst_phase_domain =
            ClockDomain::with_phase(clock, MachineTime::ZERO, worst_phase).unwrap();
        assert_eq!(
            worst_phase_domain.advance_to(MachineTime::from_ticks(conservative_horizon)),
            Ok(u128::MAX - 2)
        );
        let worst_snapshot = worst_phase_domain.snapshot();
        assert_eq!(
            worst_phase_domain.advance_to(MachineTime::from_ticks(conservative_horizon + 1)),
            Err(ClockError::ArithmeticOverflow)
        );
        assert_eq!(worst_phase_domain.snapshot(), worst_snapshot);
    }
}
