//! Serial, atomic BUS-A08 A08-6 watermark ledger.
//!
//! The ledger stores no initial watermark: absence remains UNKNOWN. Publication
//! always rebuilds the A08-4 deadline preflight and A08-5 digest from the exact
//! candidate supplied to this call. It never accepts a caller-supplied digest or
//! a previously computed preflight report.
//!
//! Publication requires a coordinator-verified profile and
//! exactly the same participant set as the closure candidate. The production
//! admission registry and participant-closure issuer remain empty; synthetic
//! profile and closure issuers exist only under cfg(test). This component does
//! not authenticate evidence locators, resolve causal-scope contents, or provide
//! a global dispatcher. Its caller must serialize publication with all causal
//! admissions and participant-owner closure issuance.

use core::fmt;

use crate::{
    AdmissionError, AdmissionProfileKey, DeadlineBook, TimelineId, VerifiedAdmissionProfile,
    VerifiedWatermark, WatermarkClosureCandidate, WatermarkClosureDigest,
    WatermarkClosureEncodingError, WatermarkClosurePreflightError,
    WatermarkClosurePreflightReport,
};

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
    digest: WatermarkClosureDigest,
    disposition: WatermarkPublicationDisposition,
}

impl WatermarkPublication {
    pub const fn watermark(self) -> VerifiedWatermark {
        self.watermark
    }

    /// Returns the A08-5 content fingerprint; it is not evidence authentication.
    pub const fn digest(self) -> WatermarkClosureDigest {
        self.digest
    }

    pub const fn disposition(self) -> WatermarkPublicationDisposition {
        self.disposition
    }
}

/// Failure while validating or committing a BUS-A08 watermark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatermarkLedgerError {
    /// Candidate, verified profile, or fixed ledger scope does not match.
    InvalidInput,
    /// The current A08-4 preflight reports one or more blocking deadlines.
    Blocked(WatermarkClosurePreflightReport),
    /// The requested target regresses the already published watermark.
    InvariantViolation,
    /// Verified profile or watermark construction failed.
    Admission(AdmissionError),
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
            Self::Admission(error) => write!(f, "watermark admission validation failed: {error:?}"),
            Self::Preflight(error) => write!(f, "watermark preflight failed: {error}"),
            Self::Encoding(error) => write!(f, "watermark digest failed: {error}"),
        }
    }
}

impl std::error::Error for WatermarkLedgerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WatermarkLedgerEntry {
    watermark: VerifiedWatermark,
    digest: WatermarkClosureDigest,
}

/// One serial watermark ledger, permanently scoped to an exact profile and timeline.
///
/// None means W is absent/UNKNOWN; construction does not invent a zero watermark.
/// The type is intentionally not Clone so callers cannot duplicate the authority.
#[derive(Debug)]
pub struct WatermarkLedger {
    profile: AdmissionProfileKey,
    timeline: TimelineId,
    current: Option<WatermarkLedgerEntry>,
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

    /// Returns the current coordinator-verified watermark, or None while W is UNKNOWN.
    pub const fn current(&self) -> Option<VerifiedWatermark> {
        match self.current {
            Some(entry) => Some(entry.watermark),
            None => None,
        }
    }

    /// Returns the current A08-5 digest, or None while W is UNKNOWN.
    pub const fn current_digest(&self) -> Option<WatermarkClosureDigest> {
        match self.current {
            Some(entry) => Some(entry.digest),
            None => None,
        }
    }

    /// Revalidates and atomically publishes the exact candidate target.
    ///
    /// The method requires a coordinator-verified profile whose participant set
    /// exactly matches the candidate. It does not accept a cached
    /// preflight report or caller-supplied digest. It inspects the current
    /// DeadlineBook, rejects blockers, recomputes the A08-5 digest, checks
    /// monotonicity, and only then mutates this ledger.
    ///
    /// The caller must serialize this operation with causal admission and all
    /// participant-owner closure issuance. This method itself does not provide a
    /// global dispatcher, authenticate owner evidence, or discover non-deadline
    /// obligations; those must be represented by truthful owner closures.
    pub fn publish(
        &mut self,
        profile: VerifiedAdmissionProfile,
        candidate: &WatermarkClosureCandidate,
        deadlines: &DeadlineBook,
    ) -> Result<WatermarkPublication, WatermarkLedgerError> {
        if profile.key() != self.profile
            || candidate.profile() != self.profile
            || candidate.timeline() != self.timeline
            || !profile.matches_participant_ids(
                candidate
                    .closures()
                    .iter()
                    .map(|closure| closure.participant()),
            )
        {
            return Err(WatermarkLedgerError::InvalidInput);
        }

        profile
            .validate_timeline(self.timeline)
            .map_err(WatermarkLedgerError::Admission)?;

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
        let next_watermark = VerifiedWatermark::new(
            profile,
            self.timeline,
            candidate.target(),
            *digest.as_bytes(),
        )
        .map_err(WatermarkLedgerError::Admission)?;
        let next = WatermarkLedgerEntry {
            watermark: next_watermark,
            digest,
        };

        // D6: equality is idempotent only for the same validated causal content.
        // A different digest at the same target is a distinct, revalidated
        // publication; it is not silently treated as an idempotent retry.
        let disposition = match self.current {
            None => WatermarkPublicationDisposition::Advanced,
            Some(current) if next.watermark.value() < current.watermark.value() => {
                return Err(WatermarkLedgerError::InvariantViolation);
            }
            Some(current)
                if next.watermark.value() == current.watermark.value()
                    && next.digest == current.digest =>
            {
                WatermarkPublicationDisposition::Idempotent
            }
            Some(current) if next.watermark.value() == current.watermark.value() => {
                WatermarkPublicationDisposition::EqualTargetRefreshed
            }
            Some(_) => WatermarkPublicationDisposition::Advanced,
        };

        if disposition != WatermarkPublicationDisposition::Idempotent {
            self.current = Some(next);
        }

        let committed = self.current.unwrap_or(next);
        Ok(WatermarkPublication {
            watermark: committed.watermark,
            digest: committed.digest,
            disposition,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CausalScopeDisposition, CausalScopeId, CausalScopeReference, CausalScopeRevision,
        ClosureEvidenceId, DeadlineRegistration, OwnedDeadline, ParticipantId,
        SyntheticClosureFixture, TemporalIdentity, WatermarkManifestDefinition,
        WatermarkManifestDisposition, WatermarkManifestVersion, issue_synthetic_closure,
    };
    use sun_chronos_time::MachineTime;

    fn profile() -> VerifiedAdmissionProfile {
        crate::admission_profile::tests::watermark_profile()
    }

    fn profile_key() -> AdmissionProfileKey {
        profile().key()
    }

    fn timeline() -> TimelineId {
        crate::admission_profile::tests::watermark_timeline()
    }

    fn participants() -> [ParticipantId; 2] {
        crate::admission_profile::tests::watermark_participants()
    }

    fn candidate(
        target: u128,
        evidence_1: &'static str,
        evidence_2: &'static str,
    ) -> WatermarkClosureCandidate {
        let profile = profile_key();
        let timeline = timeline();
        let participants = participants();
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
                ClosureEvidenceId::new(evidence_1).unwrap(),
                SyntheticClosureFixture,
            ),
            issue_synthetic_closure(
                profile,
                participants[1],
                timeline,
                MachineTime::from_ticks(target),
                ClosureEvidenceId::new(evidence_2).unwrap(),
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
        WatermarkLedger::new(profile_key(), timeline())
    }

    fn publish(
        ledger: &mut WatermarkLedger,
        candidate: &WatermarkClosureCandidate,
        book: &DeadlineBook,
    ) -> Result<WatermarkPublication, WatermarkLedgerError> {
        ledger.publish(profile(), candidate, book)
    }

    #[test]
    fn new_ledger_has_no_invented_initial_watermark() {
        assert_eq!(ledger().current(), None);
        assert_eq!(ledger().current_digest(), None);
    }

    #[test]
    fn clear_candidate_publishes_only_after_preflight_and_digest() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let report = WatermarkClosurePreflightReport::inspect(&candidate, &book).unwrap();
        let expected_digest = WatermarkClosureDigest::compute(&candidate, &report).unwrap();
        let mut ledger = ledger();

        let result = publish(&mut ledger, &candidate, &book).unwrap();

        assert_eq!(
            result.disposition(),
            WatermarkPublicationDisposition::Advanced
        );
        assert_eq!(result.watermark().value(), MachineTime::from_ticks(10));
        assert_eq!(result.digest(), expected_digest);
        assert_eq!(
            result.watermark().provenance_digest(),
            *expected_digest.as_bytes()
        );
        assert_eq!(ledger.current(), Some(result.watermark()));
        assert_eq!(ledger.current_digest(), Some(expected_digest));
    }

    #[test]
    fn blocking_deadline_prevents_initial_publication_without_mutation() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let mut book = empty_book();
        publish_deadline(&mut book, 7, 10);
        let mut ledger = ledger();

        assert!(matches!(
            publish(&mut ledger, &candidate, &book),
            Err(WatermarkLedgerError::Blocked(report)) if report.has_deadline_blockers()
        ));
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn identical_equal_target_retry_is_idempotent_and_does_not_mutate() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let mut ledger = ledger();
        let first = publish(&mut ledger, &candidate, &book).unwrap();
        let before = ledger.current();

        let retry = publish(&mut ledger, &candidate, &book).unwrap();

        assert_eq!(
            retry.disposition(),
            WatermarkPublicationDisposition::Idempotent
        );
        assert_eq!(retry.watermark(), first.watermark());
        assert_eq!(retry.digest(), first.digest());
        assert_eq!(ledger.current(), before);
    }

    #[test]
    fn equal_target_with_new_validated_content_refreshes_digest_not_watermark() {
        let first_candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let refreshed_candidate = candidate(10, "fixture:closure:1:v2", "fixture:closure:2:v2");
        let book = empty_book();
        let mut ledger = ledger();
        let first = publish(&mut ledger, &first_candidate, &book).unwrap();

        let refreshed = publish(&mut ledger, &refreshed_candidate, &book).unwrap();

        assert_eq!(
            refreshed.disposition(),
            WatermarkPublicationDisposition::EqualTargetRefreshed
        );
        assert_eq!(refreshed.watermark().value(), first.watermark().value());
        assert_ne!(refreshed.digest(), first.digest());
        assert_eq!(ledger.current(), Some(refreshed.watermark()));
    }

    #[test]
    fn equal_target_revalidates_new_deadline_obligations_and_preserves_prior_watermark() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let mut book = empty_book();
        let mut ledger = ledger();
        let first = publish(&mut ledger, &candidate, &book).unwrap();
        publish_deadline(&mut book, 8, 10);

        assert!(matches!(
            publish(&mut ledger, &candidate, &book),
            Err(WatermarkLedgerError::Blocked(report)) if report.has_deadline_blockers()
        ));
        assert_eq!(ledger.current(), Some(first.watermark()));
    }

    #[test]
    fn lower_target_is_invariant_violation_and_preserves_prior_watermark() {
        let first_candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let lower_candidate = candidate(9, "fixture:closure:1:v2", "fixture:closure:2:v2");
        let book = empty_book();
        let mut ledger = ledger();
        let first = publish(&mut ledger, &first_candidate, &book).unwrap();

        assert_eq!(
            publish(&mut ledger, &lower_candidate, &book),
            Err(WatermarkLedgerError::InvariantViolation)
        );
        assert_eq!(ledger.current(), Some(first.watermark()));
    }

    #[test]
    fn blocker_precedence_is_preserved_before_watermark_regression() {
        let first_candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let lower_candidate = candidate(9, "fixture:closure:1:v2", "fixture:closure:2:v2");
        let mut book = empty_book();
        let mut ledger = ledger();
        let first = publish(&mut ledger, &first_candidate, &book).unwrap();
        publish_deadline(&mut book, 9, 9);

        assert!(matches!(
            publish(&mut ledger, &lower_candidate, &book),
            Err(WatermarkLedgerError::Blocked(report)) if report.has_deadline_blockers()
        ));
        assert_eq!(ledger.current(), Some(first.watermark()));
    }

    #[test]
    fn greater_target_advances_the_ledger() {
        let first_candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let next_candidate = candidate(11, "fixture:closure:1:v2", "fixture:closure:2:v2");
        let book = empty_book();
        let mut ledger = ledger();
        publish(&mut ledger, &first_candidate, &book).unwrap();

        let next = publish(&mut ledger, &next_candidate, &book).unwrap();

        assert_eq!(
            next.disposition(),
            WatermarkPublicationDisposition::Advanced
        );
        assert_eq!(next.watermark().value(), MachineTime::from_ticks(11));
        assert_eq!(ledger.current(), Some(next.watermark()));
    }

    #[test]
    fn profile_revision_mismatch_is_invalid_input_without_mutation() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let wrong_profile = AdmissionProfileKey::new(
            crate::ProfileId::new("fixture-profile").unwrap(),
            crate::ProfileRevision::new(2),
            crate::ContractVersion::new(1),
        );
        let mut ledger = WatermarkLedger::new(wrong_profile, timeline());

        assert_eq!(
            publish(&mut ledger, &candidate, &book),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn contract_mismatch_is_invalid_input_without_mutation() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let wrong_profile = AdmissionProfileKey::new(
            crate::ProfileId::new("fixture-profile").unwrap(),
            crate::ProfileRevision::new(1),
            crate::ContractVersion::new(2),
        );
        let mut ledger = WatermarkLedger::new(wrong_profile, timeline());

        assert_eq!(
            publish(&mut ledger, &candidate, &book),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn timeline_mismatch_is_invalid_input_without_mutation() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let mut ledger =
            WatermarkLedger::new(profile_key(), TimelineId::new("other.timeline").unwrap());

        assert_eq!(
            publish(&mut ledger, &candidate, &book),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn admission_profile_timeline_mismatch_is_indeterminate_and_non_mutating() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let mut ledger = ledger();

        assert!(matches!(
            ledger.publish(
                crate::admission_profile::tests::watermark_profile_wrong_timeline(),
                &candidate,
                &book,
            ),
            Err(WatermarkLedgerError::Admission(
                AdmissionError::IndeterminateCausalOrder { .. }
            ))
        ));
        assert_eq!(ledger.current(), None);
    }

    #[test]
    fn admission_profile_participant_set_must_match_candidate() {
        let candidate = candidate(10, "fixture:closure:1:v1", "fixture:closure:2:v1");
        let book = empty_book();
        let mut ledger = ledger();

        assert_eq!(
            ledger.publish(
                crate::admission_profile::tests::watermark_profile_single(),
                &candidate,
                &book,
            ),
            Err(WatermarkLedgerError::InvalidInput)
        );
        assert_eq!(ledger.current(), None);
    }
}
