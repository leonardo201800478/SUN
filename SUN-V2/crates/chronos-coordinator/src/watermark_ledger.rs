//! Serial, atomic BUS-A08 A08-6 watermark ledger.
//!
//! The ledger stores no initial watermark: absence remains UNKNOWN. Publication
//! always rebuilds the A08-4 deadline preflight and A08-5 digest from the exact
//! candidate supplied to this call. It never accepts a caller-supplied digest or
//! a previously computed preflight report.
//!
//! This component does not create participant closures, authenticate evidence,
//! resolve causal-scope contents, or provide a production participant registry.
//! The only closure issuer currently exists under cfg(test), so no production
//! SMS caller can construct a candidate or publish a production W through this
//! increment. A caller that eventually owns production integration must invoke
//! this synchronous method under the single serial coordinator authority and
//! serialize it with all causal admissions.

use core::fmt;

use crate::{
    AdmissionProfileKey, DeadlineBook, TimelineId, WatermarkClosureCandidate,
    WatermarkClosureDigest, WatermarkClosureEncodingError, WatermarkClosurePreflightError,
    WatermarkClosurePreflightReport,
};
use sun_chronos_time::MachineTime;

/// A watermark value emitted only after the A08-6 ledger validates and commits
/// a complete candidate.
///
/// This is a typed record of the ledger's current value, not a capability,
/// authentication proof, or authorization to advance any device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedWatermark {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    target: MachineTime,
    digest: WatermarkClosureDigest,
}

impl VerifiedWatermark {
    pub const fn profile(self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(self) -> TimelineId {
        self.timeline
    }

    pub const fn target(self) -> MachineTime {
        self.target
    }

    /// Returns the A08-5 content fingerprint; it is not evidence authentication.
    pub const fn digest(self) -> WatermarkClosureDigest {
        self.digest
    }
}

/// Describes how a successful A08-6 call affected the ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkPublicationDisposition {
    /// The ledger was absent or the target strictly advanced.
    Advanced,
    /// The target was equal, but the newly validated candidate/report digest differed.
    EqualTargetRefreshed,
    /// The target and digest were already identical; no state was mutated.
    Idempotent,
}

/// Result of a successful serial watermark publication attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkPublication {
    watermark: VerifiedWatermark,
    disposition: WatermarkPublicationDisposition,
}

impl WatermarkPublication {
    pub const fn watermark(self) -> VerifiedWatermark {
        self.watermark
    }

    pub const fn disposition(self) -> WatermarkPublicationDisposition {
        self.disposition
    }
}

/// Failure while validating or committing a BUS-A08 watermark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatermarkLedgerError {
    /// Candidate profile or timeline does not match this ledger's fixed scope.
    InvalidInput,
    /// The current A08-4 preflight reports one or more blocking deadlines.
    Blocked(WatermarkClosurePreflightReport),
    /// The requested target regresses the already published watermark.
    InvariantViolation,
    /// The current deadline lifecycle could not be inspected.
    Preflight(WatermarkClosurePreflightError),
    /// The exact A08-5 candidate/report pair could not be encoded and hashed.
    Encoding(WatermarkClosureEncodingError),
}

impl fmt::Display for WatermarkLedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput => f.write_str("watermark candidate does not match ledger scope"),
            Self::Blocked(_) => f.write_str("watermark closure preflight is blocked"),
            Self::InvariantViolation => f.write_str("watermark target regresses the ledger"),
            Self::Preflight(error) => write!(f, "watermark preflight failed: {error}"),
            Self::Encoding(error) => write!(f, "watermark digest failed: {error}"),
        }
    }
}

impl std::error::Error for WatermarkLedgerError {}

/// One serial watermark ledger, permanently scoped to an exact profile and timeline.
///
/// None means W is absent/UNKNOWN; construction does not invent a zero watermark.
/// The type is intentionally not Clone so callers cannot duplicate the authority.
#[derive(Debug)]
pub struct WatermarkLedger {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    current: Option<VerifiedWatermark>,
}

impl WatermarkLedger {
    /// Creates an empty ledger for one exact profile/revision/contract and timeline.
    pub const fn new(profile: AdmissionProfileKey, timeline: TimelineId) -> Self {
        Self {
            profile,
            timeline,
            current: None,
        }
    }

    pub const fn profile(&self) -> AdmissionProfileKey {
        self.profile
    }

    pub const fn timeline(&self) -> TimelineId {
        self.timeline
    }

    /// Returns the current committed watermark, or None while W is UNKNOWN.
    pub const fn current(&self) -> Option<VerifiedWatermark> {
        self.current
    }

    /// Revalidates and atomically publishes the exact candidate target.
    ///
    /// The method does not accept a cached preflight report or caller-supplied
    /// digest. It inspects the current DeadlineBook, rejects blockers, recomputes
    /// the A08-5 digest, checks monotonicity, and only then mutates this ledger.
    ///
    /// The caller must serialize this operation with causal admission and all
    /// participant-owner closure issuance. This method itself does not provide a
    /// global dispatcher, authenticate owner evidence, or discover non-deadline
    /// obligations; those must be represented by truthful owner closures.
    pub fn publish(
        &mut self,
        candidate: &WatermarkClosureCandidate,
        deadlines: &DeadlineBook,
    ) -> Result<WatermarkPublication, WatermarkLedgerError> {
        if candidate.profile() != self.profile || candidate.timeline() != self.timeline {
            return Err(WatermarkLedgerError::InvalidInput);
        }

        // Re-run A08-4 on every call, including equal-target retries. A prior
        // clear report is never reused as publication authority.
        let report = WatermarkClosurePreflightReport::inspect(candidate, deadlines)
            .map_err(WatermarkLedgerError::Preflight)?;
        if report.has_deadline_blockers() {
            return Err(WatermarkLedgerError::Blocked(report));
        }

        // Recompute A08-5 from the exact candidate and the report just obtained.
        let digest = WatermarkClosureDigest::compute(candidate, &report)
            .map_err(WatermarkLedgerError::Encoding)?;
        let next = VerifiedWatermark {
            profile: self.profile,
            timeline: self.timeline,
            target: candidate.target(),
            digest,
        };

        // D6: equality is idempotent only for the same validated causal content.
        // A different digest at the same target is a distinct, revalidated
        // publication; it is not silently treated as an idempotent retry.
        let disposition = match self.current {
            None => WatermarkPublicationDisposition::Advanced,
            Some(current) if next.target < current.target => {
                return Err(WatermarkLedgerError::InvariantViolation);
            }
            Some(current) if next.target == current.target && next.digest == current.digest => {
                WatermarkPublicationDisposition::Idempotent
            }
            Some(current) if next.target == current.target => {
                WatermarkPublicationDisposition::EqualTargetRefreshed
            }
            Some(_) => WatermarkPublicationDisposition::Advanced,
        };

        if disposition != WatermarkPublicationDisposition::Idempotent {
            self.current = Some(next);
        }

        Ok(WatermarkPublication {
            watermark: self.current.unwrap_or(next),
            disposition,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CausalScopeDisposition, CausalScopeId, CausalScopeReference, CausalScopeRevision,
        ClosureEvidenceId, ContractVersion, DeadlineRegistration, OwnedDeadline, ParticipantId,
        ProfileId, ProfileRevision, SyntheticClosureFixture, TemporalIdentity,
        WatermarkManifestDefinition, WatermarkManifestDisposition, WatermarkManifestVersion,
        issue_synthetic_closure,
    };

    fn profile(revision: u32) -> AdmissionProfileKey {
        profile_with_contract(revision, 22)
    }

    fn profile_with_contract(revision: u32, contract: u32) -> AdmissionProfileKey {
        AdmissionProfileKey::new(
            ProfileId::new("synthetic.sms.fixture").unwrap(),
            ProfileRevision::new(revision),
            ContractVersion::new(contract),
        )
    }

    fn timeline(name: &'static str) -> TimelineId {
        TimelineId::new(name).unwrap()
    }

    fn candidate(
        target: u128,
        evidence_11: &'static str,
        evidence_29: &'static str,
    ) -> WatermarkClosureCandidate {
        let profile = profile(7);
        let timeline = timeline("synthetic.common.timeline");
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let scope = CausalScopeReference::new(
            CausalScopeId::new("synthetic.causal.scope").unwrap(),
            CausalScopeRevision::new(3).unwrap(),
            CausalScopeDisposition::Declared,
        );
        let manifest = WatermarkManifestDefinition::new(
            profile,
            timeline,
            WatermarkManifestVersion::new(1).unwrap(),
            WatermarkManifestDisposition::Complete,
            &participants,
            scope,
        )
        .validate()
        .unwrap();
        let closures = [
            issue_synthetic_closure(
                profile,
                participants[0],
                timeline,
                MachineTime::from_ticks(target),
                ClosureEvidenceId::new(evidence_11).unwrap(),
                SyntheticClosureFixture,
            ),
            issue_synthetic_closure(
                profile,
                participants[1],
                timeline,
                MachineTime::from_ticks(target),
                ClosureEvidenceId::new(evidence_29).unwrap(),
                SyntheticClosureFixture,
            ),
        ];
        WatermarkClosureCandidate::build(manifest, MachineTime::from_ticks(target), &closures)
            .unwrap()
    }

    fn empty_book() -> DeadlineBook {
        DeadlineBook::new(8, 8, 8)
    }

    fn publish_deadline(book: &mut DeadlineBook, owner: u64, target: u128) {
        book.publish_for_test(DeadlineRegistration::new(OwnedDeadline {
            identity: TemporalIdentity {
                owner,
                id: 1,
                generation: 1,
            },
            at: MachineTime::from_ticks(target),
        }))
        .unwrap();
    }

    fn ledger() -> WatermarkLedger {
        WatermarkLedger::new(profile(7), timeline("synthetic.common.timeline"))
    }

    #[test]
    fn new_ledger_has_no_invented_initial_watermark() {
        assert_eq!(ledger().current(), None);
    }

    #[test]
    fn clear_candidate_publishes_only_after_preflight_and_digest() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let book = empty_book();
        let report = WatermarkClosurePreflightReport::inspect(&candidate, &book).unwrap();
        let expected_digest = WatermarkClosureDigest::compute(&candidate, &report).unwrap();
        let mut ledger = ledger();

        let result = ledger.publish(&candidate, &book).unwrap();

        assert_eq!(
            result.disposition(),
            WatermarkPublicationDisposition::Advanced
        );
        assert_eq!(result.watermark().target(), MachineTime::from_ticks(10));
        assert_eq!(result.watermark().digest(), expected_digest);
        assert_eq!(ledger.current(), Some(result.watermark()));
    }

    #[test]
    fn blocking_deadline_prevents_initial_publication_without_mutation() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let mut book = empty_book();
        publish_deadline(&mut book, 7, 10);
        let mut ledger = ledger();

        assert!(matches!(
            ledger.publish(&candidate, &book),
            Err(WatermarkLedgerError::Blocked(report)) if report.has_deadline_blockers()
        ));
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn identical_equal_target_retry_is_idempotent_and_does_not_mutate() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let book = empty_book();
        let mut ledger = ledger();
        let first = ledger.publish(&candidate, &book).unwrap();
        let before = ledger.current();

        let retry = ledger.publish(&candidate, &book).unwrap();

        assert_eq!(
            retry.disposition(),
            WatermarkPublicationDisposition::Idempotent
        );
        assert_eq!(retry.watermark(), first.watermark());
        assert_eq!(ledger.current(), before);
    }

    #[test]
    fn equal_target_with_new_validated_content_refreshes_digest_not_watermark() {
        let first_candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let refreshed_candidate = candidate(10, "fixture:closure:11:v2", "fixture:closure:29:v2");
        let book = empty_book();
        let mut ledger = ledger();
        let first = ledger.publish(&first_candidate, &book).unwrap();

        let refreshed = ledger.publish(&refreshed_candidate, &book).unwrap();

        assert_eq!(
            refreshed.disposition(),
            WatermarkPublicationDisposition::EqualTargetRefreshed
        );
        assert_eq!(refreshed.watermark().target(), first.watermark().target());
        assert_ne!(refreshed.watermark().digest(), first.watermark().digest());
        assert_eq!(ledger.current(), Some(refreshed.watermark()));
    }

    #[test]
    fn equal_target_revalidates_new_deadline_obligations_and_preserves_prior_watermark() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let mut book = empty_book();
        let mut ledger = ledger();
        let first = ledger.publish(&candidate, &book).unwrap();
        publish_deadline(&mut book, 8, 10);

        assert!(matches!(
            ledger.publish(&candidate, &book),
            Err(WatermarkLedgerError::Blocked(report)) if report.has_deadline_blockers()
        ));
        assert_eq!(ledger.current(), Some(first.watermark()));
    }

    #[test]
    fn lower_target_is_invariant_violation_and_preserves_prior_watermark() {
        let first_candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let lower_candidate = candidate(9, "fixture:closure:11:v2", "fixture:closure:29:v2");
        let book = empty_book();
        let mut ledger = ledger();
        let first = ledger.publish(&first_candidate, &book).unwrap();

        assert_eq!(
            ledger.publish(&lower_candidate, &book),
            Err(WatermarkLedgerError::InvariantViolation)
        );
        assert_eq!(ledger.current(), Some(first.watermark()));
    }

    #[test]
    fn blocker_precedence_is_preserved_before_watermark_regression() {
        let first_candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let lower_candidate = candidate(9, "fixture:closure:11:v2", "fixture:closure:29:v2");
        let mut book = empty_book();
        let mut ledger = ledger();
        let first = ledger.publish(&first_candidate, &book).unwrap();
        publish_deadline(&mut book, 9, 9);

        assert!(matches!(
            ledger.publish(&lower_candidate, &book),
            Err(WatermarkLedgerError::Blocked(report)) if report.has_deadline_blockers()
        ));
        assert_eq!(ledger.current(), Some(first.watermark()));
    }

    #[test]
    fn greater_target_advances_the_ledger() {
        let first_candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let next_candidate = candidate(11, "fixture:closure:11:v2", "fixture:closure:29:v2");
        let book = empty_book();
        let mut ledger = ledger();
        ledger.publish(&first_candidate, &book).unwrap();

        let next = ledger.publish(&next_candidate, &book).unwrap();

        assert_eq!(
            next.disposition(),
            WatermarkPublicationDisposition::Advanced
        );
        assert_eq!(next.watermark().target(), MachineTime::from_ticks(11));
        assert_eq!(ledger.current(), Some(next.watermark()));
    }

    #[test]
    fn profile_revision_mismatch_is_invalid_input_without_mutation() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let book = empty_book();
        let mut ledger = WatermarkLedger::new(profile(8), timeline("synthetic.common.timeline"));

        assert_eq!(
            ledger.publish(&candidate, &book),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn contract_mismatch_is_invalid_input_without_mutation() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let book = empty_book();
        let mut ledger = WatermarkLedger::new(
            profile_with_contract(7, 23),
            timeline("synthetic.common.timeline"),
        );

        assert_eq!(
            ledger.publish(&candidate, &book),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn timeline_mismatch_is_invalid_input_without_mutation() {
        let candidate = candidate(10, "fixture:closure:11:v1", "fixture:closure:29:v1");
        let book = empty_book();
        let mut ledger = WatermarkLedger::new(profile(7), timeline("other.timeline"));

        assert_eq!(
            ledger.publish(&candidate, &book),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }
}
