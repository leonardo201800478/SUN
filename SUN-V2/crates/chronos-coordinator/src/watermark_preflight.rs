//! Read-only BUS-A08 deadline/effect closure preflight.
//!
//! This report checks only the existing deadline lifecycle. It does not
//! authenticate participant evidence, prove machine-wide causal closure,
//! produce a watermark, or authorize publication.

use core::fmt;

use crate::{
    AdmissionProfileKey, DeadlineBook, DeadlineError, DeadlineView, TimelineId,
    WatermarkClosureCandidate,
};
use sun_chronos_time::MachineTime;

/// Diagnostic result of checking a complete A08-3 candidate against deadlines.
///
/// An empty deadline blocker list means only that the deadline guard is clear.
/// It is not proof of machine-wide closure and grants no authority to publish W.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkClosurePreflightReport {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    target: MachineTime,
    participant_count: usize,
    deadline_blockers: Vec<DeadlineView>,
}

impl WatermarkClosurePreflightReport {
    /// Inspect the deadline lifecycle for an already-composed A08-3 candidate.
    ///
    /// This operation is read-only. It reuses the canonical blocker classification
    /// owned by DeadlineBook and does not mutate either input.
    pub fn inspect(
        candidate: &WatermarkClosureCandidate,
        deadlines: &DeadlineBook,
    ) -> Result<Self, WatermarkClosurePreflightError> {
        let deadline_blockers = deadlines
            .closure_blockers_through(candidate.target())
            .map_err(WatermarkClosurePreflightError::Deadline)?;

        Ok(Self {
            profile: candidate.profile(),
            timeline: candidate.timeline(),
            target: candidate.target(),
            participant_count: candidate.participant_count(),
            deadline_blockers,
        })
    }

    pub const fn profile(&self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(&self) -> TimelineId {
        self.timeline
    }

    pub const fn target(&self) -> MachineTime {
        self.target
    }

    pub const fn participant_count(&self) -> usize {
        self.participant_count
    }

    /// Returns the canonical deadline blockers through the candidate target.
    ///
    /// Identity order is deterministic diagnostic order, not causal precedence.
    pub fn deadline_blockers(&self) -> &[DeadlineView] {
        &self.deadline_blockers
    }

    pub fn has_deadline_blockers(&self) -> bool {
        !self.deadline_blockers.is_empty()
    }
}

/// Failure while reading the deadline lifecycle for a preflight report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkClosurePreflightError {
    Deadline(DeadlineError),
}

impl fmt::Display for WatermarkClosurePreflightError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Deadline(error) => write!(f, "deadline preflight failed: {error}"),
        }
    }
}

impl std::error::Error for WatermarkClosurePreflightError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AdmittedCancellation, AdmittedReplacement, CausalScopeDisposition, CausalScopeId,
        CausalScopeReference, CausalScopeRevision, ClosureEvidenceId, ContractVersion,
        DeadlineRegistration, DeadlineStatus, OwnedDeadline, ParticipantId, ProfileId,
        ProfileRevision, SyntheticClosureFixture, TemporalIdentity, WatermarkManifestDefinition,
        WatermarkManifestDisposition, WatermarkManifestVersion, issue_synthetic_closure,
    };

    fn profile() -> AdmissionProfileKey {
        AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(22),
        )
    }

    fn timeline() -> TimelineId {
        TimelineId::new("synthetic.common.timeline").unwrap()
    }

    fn candidate() -> WatermarkClosureCandidate {
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let scope = CausalScopeReference::new(
            CausalScopeId::new("synthetic.causal.scope").unwrap(),
            CausalScopeRevision::new(3).unwrap(),
            CausalScopeDisposition::Declared,
        );
        let manifest = WatermarkManifestDefinition::new(
            profile(),
            timeline(),
            WatermarkManifestVersion::new(1).unwrap(),
            WatermarkManifestDisposition::Complete,
            &participants,
            scope,
        )
        .validate()
        .unwrap();
        let closures = [
            issue_synthetic_closure(
                profile(),
                participants[0],
                timeline(),
                MachineTime::from_ticks(10),
                ClosureEvidenceId::new("fixture:11").unwrap(),
                SyntheticClosureFixture,
            ),
            issue_synthetic_closure(
                profile(),
                participants[1],
                timeline(),
                MachineTime::from_ticks(10),
                ClosureEvidenceId::new("fixture:29").unwrap(),
                SyntheticClosureFixture,
            ),
        ];
        WatermarkClosureCandidate::build(manifest, MachineTime::from_ticks(10), &closures).unwrap()
    }

    fn identity(owner: u64) -> TemporalIdentity {
        TemporalIdentity {
            owner,
            id: 1,
            generation: 1,
        }
    }

    fn publish(book: &mut DeadlineBook, owner: u64, at: u128) -> TemporalIdentity {
        let identity = identity(owner);
        book.publish_for_test(DeadlineRegistration::new(OwnedDeadline {
            identity,
            at: MachineTime::from_ticks(at),
        }))
        .unwrap();
        identity
    }

    fn book_in_state(status: DeadlineStatus, owner: u64, deadline_at: u128) -> DeadlineBook {
        let mut book = DeadlineBook::new(8, 8, 8);
        let deadline = publish(&mut book, owner, deadline_at);
        let at = MachineTime::from_ticks(deadline_at);
        let before_deadline = MachineTime::from_ticks(deadline_at.saturating_sub(1));
        match status {
            DeadlineStatus::Scheduled => {}
            DeadlineStatus::CancelPending => {
                book.request_cancel(AdmittedCancellation::new(deadline, before_deadline, None))
                    .unwrap();
            }
            DeadlineStatus::Claimed => {
                book.claim_at(at, crate::ClaimPermit::new(at)).unwrap();
            }
            DeadlineStatus::Dispatched => {
                book.claim_at(at, crate::ClaimPermit::new(at)).unwrap();
                book.dispatch(deadline).unwrap();
            }
            DeadlineStatus::Failed => {
                book.claim_at(at, crate::ClaimPermit::new(at)).unwrap();
                book.fail(deadline, 0x21).unwrap();
            }
            DeadlineStatus::Completed => {
                book.claim_at(at, crate::ClaimPermit::new(at)).unwrap();
                book.dispatch(deadline).unwrap();
                book.complete(deadline).unwrap();
            }
            DeadlineStatus::Cancelled => {
                book.request_cancel(AdmittedCancellation::new(deadline, before_deadline, None))
                    .unwrap();
                book.arbitrate_cancellations().unwrap();
            }
            DeadlineStatus::Superseded => {
                book.replace(
                    AdmittedReplacement::new(deadline, before_deadline, None),
                    DeadlineRegistration::new(OwnedDeadline {
                        identity: TemporalIdentity {
                            generation: 2,
                            ..deadline
                        },
                        at: MachineTime::from_ticks(100),
                    }),
                )
                .unwrap();
            }
        }
        book
    }

    #[test]
    fn every_blocking_lifecycle_state_obeys_the_inclusive_target_boundary() {
        let target = candidate();
        for (index, status) in [
            DeadlineStatus::Scheduled,
            DeadlineStatus::CancelPending,
            DeadlineStatus::Claimed,
            DeadlineStatus::Dispatched,
            DeadlineStatus::Failed,
        ]
        .into_iter()
        .enumerate()
        {
            for (deadline_at, expected) in [(9, true), (10, true), (11, false)] {
                let book = book_in_state(status, index as u64 + 1, deadline_at);
                let report = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
                assert_eq!(
                    report.has_deadline_blockers(),
                    expected,
                    "{status:?} at D={deadline_at}"
                );
                if expected {
                    assert_eq!(report.deadline_blockers().len(), 1);
                    assert_eq!(report.deadline_blockers()[0].status, status);
                } else {
                    assert!(report.deadline_blockers().is_empty());
                }
            }
        }

        for (index, status) in [
            DeadlineStatus::Completed,
            DeadlineStatus::Cancelled,
            DeadlineStatus::Superseded,
        ]
        .into_iter()
        .enumerate()
        {
            for deadline_at in [9, 10] {
                let book = book_in_state(status, index as u64 + 10, deadline_at);
                let report = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
                assert!(
                    !report.has_deadline_blockers(),
                    "{status:?} at D={deadline_at}"
                );
            }
        }
    }

    #[test]
    fn deadline_at_or_before_target_blocks_but_future_deadline_does_not() {
        let target = candidate();
        for (owner, at, expected) in [(1, 9, true), (2, 10, true), (3, 11, false)] {
            let mut book = DeadlineBook::new(4, 4, 4);
            publish(&mut book, owner, at);
            let report = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
            assert_eq!(report.has_deadline_blockers(), expected);
        }
    }

    #[test]
    fn blocker_order_is_stable_by_identity_not_insertion_order() {
        let target = candidate();
        let mut left = DeadlineBook::new(4, 4, 4);
        let mut right = DeadlineBook::new(4, 4, 4);
        for owner in [29, 11, 23] {
            publish(&mut left, owner, 10);
        }
        for owner in [23, 11, 29] {
            publish(&mut right, owner, 10);
        }

        let left_report = WatermarkClosurePreflightReport::inspect(&target, &left).unwrap();
        let right_report = WatermarkClosurePreflightReport::inspect(&target, &right).unwrap();
        let owners = |report: &WatermarkClosurePreflightReport| {
            report
                .deadline_blockers()
                .iter()
                .map(|view| view.registration.deadline.identity.owner)
                .collect::<Vec<_>>()
        };
        assert_eq!(owners(&left_report), vec![11, 23, 29]);
        assert_eq!(owners(&left_report), owners(&right_report));
    }

    #[test]
    fn admitted_earlier_cancellation_blocks_until_arbitration() {
        let target = candidate();
        let mut book = DeadlineBook::new(4, 4, 4);
        let deadline = publish(&mut book, 1, 10);
        book.request_cancel(AdmittedCancellation::new(
            deadline,
            MachineTime::from_ticks(9),
            None,
        ))
        .unwrap();

        let pending = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
        assert!(pending.has_deadline_blockers());
        assert_eq!(
            pending.deadline_blockers()[0].status,
            DeadlineStatus::CancelPending
        );

        book.arbitrate_cancellations().unwrap();
        let arbitrated = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
        assert!(!arbitrated.has_deadline_blockers());
    }

    #[test]
    fn same_instant_cancellation_remains_indeterminate_and_does_not_clear_guard() {
        let target = candidate();
        let mut book = DeadlineBook::new(4, 4, 4);
        let deadline = publish(&mut book, 1, 10);
        assert_eq!(
            book.request_cancel(AdmittedCancellation::new(
                deadline,
                MachineTime::from_ticks(10),
                None,
            )),
            Err(DeadlineError::IndeterminateCausalOrder)
        );

        let report = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
        assert!(report.has_deadline_blockers());
        assert_eq!(
            report.deadline_blockers()[0].status,
            DeadlineStatus::Scheduled
        );
    }

    #[test]
    fn report_preserves_candidate_binding_and_inputs_are_unchanged() {
        let target = candidate();
        let candidate_before = target.clone();
        let mut book = DeadlineBook::new(4, 4, 4);
        publish(&mut book, 2, 10);
        let book_before = book.try_snapshot().unwrap();

        let report = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
        assert_eq!(report.profile(), target.profile());
        assert_eq!(report.timeline(), target.timeline());
        assert_eq!(report.target(), target.target());
        assert_eq!(report.participant_count(), 2);
        assert_eq!(target, candidate_before);
        assert_eq!(book.try_snapshot().unwrap(), book_before);
    }

    #[test]
    fn clear_deadline_guard_is_only_a_diagnostic_report() {
        let target = candidate();
        let candidate_before = target.clone();
        let book = DeadlineBook::new(4, 4, 4);
        let book_before = book.try_snapshot().unwrap();

        let report = WatermarkClosurePreflightReport::inspect(&target, &book).unwrap();
        assert!(!report.has_deadline_blockers());
        assert!(report.deadline_blockers().is_empty());
        assert_eq!(target, candidate_before);
        assert_eq!(book.try_snapshot().unwrap(), book_before);
        // The report exposes no verification, publication, token, digest or ledger API.
    }
}
