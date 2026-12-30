#![forbid(unsafe_code)]

//! CHRONOS coordination policy primitives.
//!
//! This crate selects a conservative advance limit from already-converted common
//! timestamps. It owns an agenda-independent deadline lifecycle ledger, but no
//! production agenda or global dispatcher. It does not choose physical event
//! precedence, advance devices, or assign physical phases. Those responsibilities
//! remain separate until their semantics and implementation costs are validated.

mod admission;
pub use admission::*;

mod admission_profile;
pub use admission_profile::*;

mod watermark_manifest;
pub use watermark_manifest::*;

mod watermark_closure;
pub use watermark_closure::*;

#[cfg(test)]
pub(crate) use watermark_closure::{SyntheticClosureFixture, issue_synthetic_closure};

mod watermark_candidate;
pub use watermark_candidate::*;

mod watermark_preflight;
pub use watermark_preflight::*;

mod watermark_digest;
pub use watermark_digest::*;

mod watermark_ledger;
pub use watermark_ledger::*;

mod deadline;
pub use deadline::*;

use core::fmt;
use sun_chronos_time::MachineTime;

/// Stable identity for an owner-managed deadline or boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TemporalIdentity {
    pub owner: u64,
    pub id: u64,
    pub generation: u64,
}

/// An autonomous deadline published by its semantic owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnedDeadline {
    pub identity: TemporalIdentity,
    /// Timestamp already converted to the active profile's common timeline.
    pub at: MachineTime,
}

/// An externally observable or causal boundary owned by a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnedBoundary {
    pub identity: TemporalIdentity,
    /// Timestamp already converted to the active profile's common timeline.
    pub at: MachineTime,
}

/// Constraints used to choose the next conservative advance limit.
///
/// Each timestamp MUST already be expressed on the same common timeline.
/// Clock-domain conversion belongs to the time/profile layer, not this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvanceConstraints {
    pub safe_horizon: MachineTime,
    pub next_deadline: Option<OwnedDeadline>,
    pub next_external_boundary: Option<OwnedBoundary>,
    pub causal_limit: Option<OwnedBoundary>,
}

impl AdvanceConstraints {
    pub const fn new(safe_horizon: MachineTime) -> Self {
        Self {
            safe_horizon,
            next_deadline: None,
            next_external_boundary: None,
            causal_limit: None,
        }
    }

    pub const fn with_deadline(mut self, deadline: OwnedDeadline) -> Self {
        self.next_deadline = Some(deadline);
        self
    }

    pub const fn with_external_boundary(mut self, boundary: OwnedBoundary) -> Self {
        self.next_external_boundary = Some(boundary);
        self
    }

    pub const fn with_causal_limit(mut self, boundary: OwnedBoundary) -> Self {
        self.causal_limit = Some(boundary);
        self
    }
}

/// A constraint that tied for the earliest permitted advance limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitSource {
    RequestedTarget,
    SafeHorizon,
    AutonomousDeadline,
    ExternalBoundary,
    CausalLimit,
}

/// Compact set of constraints that share the selected timestamp.
///
/// A tie is represented as a set. This type does not impose precedence between
/// simultaneous constraints or imply a physical ordering of their owners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LimitSources(u8);

impl LimitSources {
    const TARGET: u8 = 1 << 0;
    const HORIZON: u8 = 1 << 1;
    const DEADLINE: u8 = 1 << 2;
    const EXTERNAL: u8 = 1 << 3;
    const CAUSAL: u8 = 1 << 4;

    const fn insert(&mut self, source: LimitSource) {
        self.0 |= match source {
            LimitSource::RequestedTarget => Self::TARGET,
            LimitSource::SafeHorizon => Self::HORIZON,
            LimitSource::AutonomousDeadline => Self::DEADLINE,
            LimitSource::ExternalBoundary => Self::EXTERNAL,
            LimitSource::CausalLimit => Self::CAUSAL,
        };
    }

    pub const fn contains(self, source: LimitSource) -> bool {
        let bit = match source {
            LimitSource::RequestedTarget => Self::TARGET,
            LimitSource::SafeHorizon => Self::HORIZON,
            LimitSource::AutonomousDeadline => Self::DEADLINE,
            LimitSource::ExternalBoundary => Self::EXTERNAL,
            LimitSource::CausalLimit => Self::CAUSAL,
        };
        self.0 & bit != 0
    }
}

/// A validated conservative advance limit for one coordination step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvancePlan {
    requested_target: MachineTime,
    limit: MachineTime,
    limiting_sources: LimitSources,
    limiting_deadline: Option<TemporalIdentity>,
    limiting_external_boundary: Option<TemporalIdentity>,
    limiting_causal_boundary: Option<TemporalIdentity>,
}

impl AdvancePlan {
    pub const fn requested_target(self) -> MachineTime {
        self.requested_target
    }

    pub const fn limit(self) -> MachineTime {
        self.limit
    }

    pub const fn limiting_sources(self) -> LimitSources {
        self.limiting_sources
    }

    pub const fn limiting_deadline(self) -> Option<TemporalIdentity> {
        self.limiting_deadline
    }

    pub const fn limiting_external_boundary(self) -> Option<TemporalIdentity> {
        self.limiting_external_boundary
    }

    pub const fn limiting_causal_boundary(self) -> Option<TemporalIdentity> {
        self.limiting_causal_boundary
    }

    pub const fn is_limited_before_target(self) -> bool {
        self.limit.ticks() < self.requested_target.ticks()
    }
}

/// Why a participant stopped at or before the selected limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    SafeHorizon,
    AutonomousDeadline(TemporalIdentity),
    ExternalBoundary(TemporalIdentity),
    CausalBoundary(TemporalIdentity),
    DeviceBoundary { owner: u64, code: u16 },
}

/// Result reported by a temporal participant after receiving a bounded grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvanceOutcome {
    /// The requested target was reached and all obligations through it were resolved.
    Reached { at: MachineTime },
    /// Progress stopped at a boundary; reaching its coordinate does not imply completion.
    StoppedAt { at: MachineTime, reason: StopReason },
    /// A dependency prevents further progress.
    Blocked {
        at: MachineTime,
        dependency: TemporalIdentity,
    },
    /// The participant encountered an explicit temporal or protocol failure.
    Failed { at: MachineTime, code: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    TargetBeforeCurrent,
    ConstraintBeforeCurrent { source: LimitSource },
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetBeforeCurrent => f.write_str("requested target precedes current time"),
            Self::ConstraintBeforeCurrent { source } => {
                write!(f, "{source:?} precedes current time")
            }
        }
    }
}

impl std::error::Error for PlanError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeError {
    ProgressWentBackwards,
    ProgressBeyondLimit,
    ReachedBeforeRequestedTarget,
    ReachedWhileConstrained,
    StopReasonDoesNotMatchLimit,
}

impl fmt::Display for OutcomeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProgressWentBackwards => f.write_str("participant progress went backwards"),
            Self::ProgressBeyondLimit => f.write_str("participant progressed beyond its grant"),
            Self::ReachedBeforeRequestedTarget => {
                f.write_str("participant reported Reached before the requested target")
            }
            Self::ReachedWhileConstrained => {
                f.write_str("participant reported Reached with an unresolved endpoint obligation")
            }
            Self::StopReasonDoesNotMatchLimit => {
                f.write_str("stop reason does not identify a constraint at the selected limit")
            }
        }
    }
}

impl std::error::Error for OutcomeError {}

/// Select the earliest of the requested target and all active common-time limits.
///
/// The caller is responsible for converting every domain-local timestamp to the
/// active profile's common timeline before calling this function.
#[inline]
pub fn plan_advance(
    current: MachineTime,
    requested_target: MachineTime,
    constraints: AdvanceConstraints,
) -> Result<AdvancePlan, PlanError> {
    if requested_target < current {
        return Err(PlanError::TargetBeforeCurrent);
    }

    let mut limit = requested_target;
    let mut sources = LimitSources::default();
    sources.insert(LimitSource::RequestedTarget);

    if constraints.safe_horizon < current {
        return Err(PlanError::ConstraintBeforeCurrent {
            source: LimitSource::SafeHorizon,
        });
    }
    if constraints.safe_horizon < limit {
        limit = constraints.safe_horizon;
        sources = LimitSources::default();
        sources.insert(LimitSource::SafeHorizon);
    } else if constraints.safe_horizon == limit {
        sources.insert(LimitSource::SafeHorizon);
    }

    let mut limiting_deadline = None;
    if let Some(deadline) = constraints.next_deadline {
        if deadline.at < current {
            return Err(PlanError::ConstraintBeforeCurrent {
                source: LimitSource::AutonomousDeadline,
            });
        }
        if deadline.at < limit {
            limit = deadline.at;
            sources = LimitSources::default();
            sources.insert(LimitSource::AutonomousDeadline);
        } else if deadline.at == limit {
            sources.insert(LimitSource::AutonomousDeadline);
        }
        if deadline.at == limit {
            limiting_deadline = Some(deadline.identity);
        }
    }

    let mut limiting_external_boundary = None;
    if let Some(boundary) = constraints.next_external_boundary {
        if boundary.at < current {
            return Err(PlanError::ConstraintBeforeCurrent {
                source: LimitSource::ExternalBoundary,
            });
        }
        if boundary.at < limit {
            limit = boundary.at;
            sources = LimitSources::default();
            sources.insert(LimitSource::ExternalBoundary);
            limiting_deadline = None;
        } else if boundary.at == limit {
            sources.insert(LimitSource::ExternalBoundary);
        }
        if boundary.at == limit {
            limiting_external_boundary = Some(boundary.identity);
        }
    }

    let mut limiting_causal_boundary = None;
    if let Some(boundary) = constraints.causal_limit {
        if boundary.at < current {
            return Err(PlanError::ConstraintBeforeCurrent {
                source: LimitSource::CausalLimit,
            });
        }
        if boundary.at < limit {
            limit = boundary.at;
            sources = LimitSources::default();
            sources.insert(LimitSource::CausalLimit);
            limiting_deadline = None;
            limiting_external_boundary = None;
        } else if boundary.at == limit {
            sources.insert(LimitSource::CausalLimit);
        }
        if boundary.at == limit {
            limiting_causal_boundary = Some(boundary.identity);
        }
    }

    Ok(AdvancePlan {
        requested_target,
        limit,
        limiting_sources: sources,
        limiting_deadline,
        limiting_external_boundary,
        limiting_causal_boundary,
    })
}

/// Validate that a participant's report obeys the grant and R1 progress semantics.
///
/// In particular, Reached is accepted only when the selected limit equals the
/// requested target. StoppedAt at the target remains distinct from Reached.
#[inline]
pub fn validate_outcome(
    current: MachineTime,
    plan: AdvancePlan,
    outcome: AdvanceOutcome,
) -> Result<(), OutcomeError> {
    let at = match outcome {
        AdvanceOutcome::Reached { at }
        | AdvanceOutcome::StoppedAt { at, .. }
        | AdvanceOutcome::Blocked { at, .. }
        | AdvanceOutcome::Failed { at, .. } => at,
    };

    if at < current {
        return Err(OutcomeError::ProgressWentBackwards);
    }
    if let AdvanceOutcome::Reached { at } = outcome {
        let unresolved_endpoint_obligation = plan.limiting_deadline.is_some()
            || plan.limiting_external_boundary.is_some()
            || plan.limiting_causal_boundary.is_some();
        if plan.limit != plan.requested_target || unresolved_endpoint_obligation {
            return Err(OutcomeError::ReachedWhileConstrained);
        }
        if at != plan.requested_target {
            return Err(OutcomeError::ReachedBeforeRequestedTarget);
        }
    }
    if at > plan.limit {
        return Err(OutcomeError::ProgressBeyondLimit);
    }

    match outcome {
        AdvanceOutcome::Reached { .. } => {}
        AdvanceOutcome::StoppedAt { at, reason } if at == plan.limit => {
            let matches_limit = match reason {
                StopReason::SafeHorizon => plan.limiting_sources.contains(LimitSource::SafeHorizon),
                StopReason::AutonomousDeadline(identity) => {
                    plan.limiting_sources
                        .contains(LimitSource::AutonomousDeadline)
                        && plan.limiting_deadline == Some(identity)
                }
                StopReason::ExternalBoundary(identity) => {
                    plan.limiting_sources
                        .contains(LimitSource::ExternalBoundary)
                        && plan.limiting_external_boundary == Some(identity)
                }
                StopReason::CausalBoundary(identity) => {
                    plan.limiting_sources.contains(LimitSource::CausalLimit)
                        && plan.limiting_causal_boundary == Some(identity)
                }
                StopReason::DeviceBoundary { .. } => true,
            };
            if !matches_limit {
                return Err(OutcomeError::StopReasonDoesNotMatchLimit);
            }
        }
        AdvanceOutcome::StoppedAt { .. }
        | AdvanceOutcome::Blocked { .. }
        | AdvanceOutcome::Failed { .. } => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(ticks: u128) -> MachineTime {
        MachineTime::from_ticks(ticks)
    }

    fn identity(owner: u64, id: u64, generation: u64) -> TemporalIdentity {
        TemporalIdentity {
            owner,
            id,
            generation,
        }
    }

    #[test]
    fn requested_target_wins_when_all_constraints_are_later() {
        let plan = plan_advance(time(10), time(20), AdvanceConstraints::new(time(30))).unwrap();
        assert_eq!(plan.limit(), time(20));
        assert!(
            plan.limiting_sources()
                .contains(LimitSource::RequestedTarget)
        );
        assert!(!plan.is_limited_before_target());
    }

    #[test]
    fn safe_horizon_is_inclusive_and_does_not_claim_target_completion() {
        let plan = plan_advance(time(10), time(30), AdvanceConstraints::new(time(20))).unwrap();
        assert_eq!(plan.limit(), time(20));
        assert!(plan.is_limited_before_target());
        assert!(plan.limiting_sources().contains(LimitSource::SafeHorizon));
        assert_eq!(
            validate_outcome(time(10), plan, AdvanceOutcome::Reached { at: time(20) }),
            Err(OutcomeError::ReachedWhileConstrained)
        );
        assert_eq!(
            validate_outcome(
                time(10),
                plan,
                AdvanceOutcome::StoppedAt {
                    at: time(20),
                    reason: StopReason::SafeHorizon,
                }
            ),
            Ok(())
        );
    }

    #[test]
    fn simultaneous_limits_are_reported_as_a_set_without_precedence() {
        let deadline_id = identity(2, 7, 3);
        let external_id = identity(4, 8, 1);
        let causal_id = identity(5, 9, 2);
        let constraints = AdvanceConstraints::new(time(20))
            .with_deadline(OwnedDeadline {
                identity: deadline_id,
                at: time(15),
            })
            .with_external_boundary(OwnedBoundary {
                identity: external_id,
                at: time(15),
            })
            .with_causal_limit(OwnedBoundary {
                identity: causal_id,
                at: time(15),
            });
        let plan = plan_advance(time(10), time(30), constraints).unwrap();

        assert_eq!(plan.limit(), time(15));
        let sources = plan.limiting_sources();
        assert!(sources.contains(LimitSource::AutonomousDeadline));
        assert!(sources.contains(LimitSource::ExternalBoundary));
        assert!(sources.contains(LimitSource::CausalLimit));
        assert!(!sources.contains(LimitSource::SafeHorizon));
        assert_eq!(plan.limiting_deadline(), Some(deadline_id));
        assert_eq!(plan.limiting_external_boundary(), Some(external_id));
        assert_eq!(plan.limiting_causal_boundary(), Some(causal_id));
    }

    #[test]
    fn deadline_can_be_the_only_limiting_constraint() {
        let deadline_id = identity(11, 12, 13);
        let constraints = AdvanceConstraints::new(time(40)).with_deadline(OwnedDeadline {
            identity: deadline_id,
            at: time(25),
        });
        let plan = plan_advance(time(10), time(30), constraints).unwrap();
        assert_eq!(plan.limit(), time(25));
        assert_eq!(
            plan.limiting_sources(),
            LimitSources(LimitSources::DEADLINE)
        );
        assert_eq!(
            validate_outcome(
                time(10),
                plan,
                AdvanceOutcome::StoppedAt {
                    at: time(25),
                    reason: StopReason::AutonomousDeadline(deadline_id),
                }
            ),
            Ok(())
        );
    }

    #[test]
    fn past_target_and_past_constraints_are_rejected() {
        assert_eq!(
            plan_advance(time(10), time(9), AdvanceConstraints::new(time(20))),
            Err(PlanError::TargetBeforeCurrent)
        );
        assert_eq!(
            plan_advance(time(10), time(20), AdvanceConstraints::new(time(9))),
            Err(PlanError::ConstraintBeforeCurrent {
                source: LimitSource::SafeHorizon,
            })
        );
    }

    #[test]
    fn reached_requires_target_and_no_stricter_limit() {
        let unconstrained =
            plan_advance(time(10), time(20), AdvanceConstraints::new(time(20))).unwrap();
        assert_eq!(
            validate_outcome(
                time(10),
                unconstrained,
                AdvanceOutcome::Reached { at: time(20) }
            ),
            Ok(())
        );

        let constrained =
            plan_advance(time(10), time(20), AdvanceConstraints::new(time(19))).unwrap();
        assert_eq!(
            validate_outcome(
                time(10),
                constrained,
                AdvanceOutcome::Reached { at: time(20) }
            ),
            Err(OutcomeError::ReachedWhileConstrained)
        );
    }

    #[test]
    fn endpoint_obligations_prevent_reached_even_when_the_limit_equals_target() {
        let deadline_id = identity(11, 12, 13);
        let external_id = identity(21, 22, 23);
        let causal_id = identity(31, 32, 33);
        let cases = [
            (
                AdvanceConstraints::new(time(20)).with_deadline(OwnedDeadline {
                    identity: deadline_id,
                    at: time(20),
                }),
                StopReason::AutonomousDeadline(deadline_id),
            ),
            (
                AdvanceConstraints::new(time(20)).with_external_boundary(OwnedBoundary {
                    identity: external_id,
                    at: time(20),
                }),
                StopReason::ExternalBoundary(external_id),
            ),
            (
                AdvanceConstraints::new(time(20)).with_causal_limit(OwnedBoundary {
                    identity: causal_id,
                    at: time(20),
                }),
                StopReason::CausalBoundary(causal_id),
            ),
            (
                AdvanceConstraints::new(time(20))
                    .with_deadline(OwnedDeadline {
                        identity: deadline_id,
                        at: time(20),
                    })
                    .with_external_boundary(OwnedBoundary {
                        identity: external_id,
                        at: time(20),
                    })
                    .with_causal_limit(OwnedBoundary {
                        identity: causal_id,
                        at: time(20),
                    }),
                StopReason::CausalBoundary(causal_id),
            ),
        ];

        for (constraints, reason) in cases {
            let plan = plan_advance(time(10), time(20), constraints).unwrap();
            assert_eq!(plan.limit(), time(20));
            assert_eq!(
                validate_outcome(time(10), plan, AdvanceOutcome::Reached { at: time(20) }),
                Err(OutcomeError::ReachedWhileConstrained)
            );
            assert_eq!(
                validate_outcome(
                    time(10),
                    plan,
                    AdvanceOutcome::StoppedAt {
                        at: time(20),
                        reason,
                    }
                ),
                Ok(())
            );
        }
    }

    #[test]
    fn causal_obligation_tied_with_safe_horizon_still_prevents_reached() {
        let causal_id = identity(41, 42, 43);
        let plan = plan_advance(
            time(10),
            time(20),
            AdvanceConstraints::new(time(20)).with_causal_limit(OwnedBoundary {
                identity: causal_id,
                at: time(20),
            }),
        )
        .unwrap();

        assert!(plan.limiting_sources().contains(LimitSource::SafeHorizon));
        assert!(plan.limiting_sources().contains(LimitSource::CausalLimit));
        assert_eq!(
            validate_outcome(time(10), plan, AdvanceOutcome::Reached { at: time(20) }),
            Err(OutcomeError::ReachedWhileConstrained)
        );
        assert_eq!(
            validate_outcome(
                time(10),
                plan,
                AdvanceOutcome::StoppedAt {
                    at: time(20),
                    reason: StopReason::CausalBoundary(causal_id),
                }
            ),
            Ok(())
        );
    }

    #[test]
    fn progress_cannot_move_backwards_or_exceed_the_selected_limit() {
        let plan = plan_advance(time(10), time(20), AdvanceConstraints::new(time(18))).unwrap();
        assert_eq!(
            validate_outcome(
                time(10),
                plan,
                AdvanceOutcome::Blocked {
                    at: time(9),
                    dependency: identity(1, 1, 0),
                }
            ),
            Err(OutcomeError::ProgressWentBackwards)
        );
        assert_eq!(
            validate_outcome(
                time(10),
                plan,
                AdvanceOutcome::Blocked {
                    at: time(19),
                    dependency: identity(1, 1, 0),
                }
            ),
            Err(OutcomeError::ProgressBeyondLimit)
        );
    }

    #[test]
    fn stop_at_requested_endpoint_is_not_relabelled_as_reached() {
        let plan = plan_advance(time(10), time(20), AdvanceConstraints::new(time(30))).unwrap();
        assert_eq!(
            validate_outcome(
                time(10),
                plan,
                AdvanceOutcome::StoppedAt {
                    at: time(20),
                    reason: StopReason::DeviceBoundary { owner: 3, code: 4 },
                }
            ),
            Ok(())
        );
    }

    #[test]
    fn a_stale_or_unrelated_deadline_cannot_explain_the_selected_stop() {
        let active = identity(1, 5, 2);
        let stale = identity(1, 5, 1);
        let plan = plan_advance(
            time(0),
            time(10),
            AdvanceConstraints::new(time(20)).with_deadline(OwnedDeadline {
                identity: active,
                at: time(8),
            }),
        )
        .unwrap();
        assert_eq!(
            validate_outcome(
                time(0),
                plan,
                AdvanceOutcome::StoppedAt {
                    at: time(8),
                    reason: StopReason::AutonomousDeadline(stale),
                }
            ),
            Err(OutcomeError::StopReasonDoesNotMatchLimit)
        );
    }
}
