//! Versioned canonical encoding and content digest for BUS-A08 A08-5.
//!
//! The digest binds only the A08-3 candidate and the exact A08-4 diagnostic
//! report. It is not authentication, closure proof, a capability, or authority
//! to publish W. A08-6 must rerun the preflight under the serial coordinator.

use sha2::{Digest, Sha256};

use crate::{DeadlineStatus, WatermarkClosureCandidate, WatermarkClosurePreflightReport};

const DOMAIN_SEPARATION: &[u8] = b"SUN\0BUS-A08\0WATERMARK-CLOSURE\0";
const ENCODING_VERSION: u16 = 1;
const HASH_ALGORITHM_SHA256: u8 = 1;

/// Failure to produce the exact canonical A08-5 byte representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkClosureEncodingError {
    /// Candidate and preflight report do not describe the same input.
    MetadataMismatch,
    /// Candidate closures are not in strict numeric participant order.
    NonCanonicalClosureOrder,
    /// Two closure entries have the same participant identity.
    DuplicateClosureIdentity,
    /// Deadline blockers are not in strict (owner, id, generation) order.
    NonCanonicalDeadlineOrder,
    /// Two deadline blockers have the same stable identity.
    DuplicateDeadlineIdentity,
    /// A terminal or future status is not part of the A08-4 blocker encoding.
    UnsupportedDeadlineStatus,
    /// A string or collection length cannot be represented by the v1 u32 field.
    LengthOverflow,
    /// The encoder could not reserve memory for its output.
    AllocationFailed,
}

impl core::fmt::Display for WatermarkClosureEncodingError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for WatermarkClosureEncodingError {}

/// Opaque 32-byte SHA-256 content fingerprint.
///
/// This value is deliberately not a capability and has no public constructor
/// from caller-supplied bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WatermarkClosureDigest([u8; 32]);

impl WatermarkClosureDigest {
    /// Encode and hash the exact candidate/report pair.
    ///
    /// Both clear and blocked A08-4 reports may be fingerprinted for diagnostics.
    /// Neither result authorizes construction or publication of a watermark.
    pub fn compute(
        candidate: &WatermarkClosureCandidate,
        report: &WatermarkClosurePreflightReport,
    ) -> Result<Self, WatermarkClosureEncodingError> {
        let bytes = canonical_watermark_closure_bytes(candidate, report)?;
        let digest = Sha256::digest(bytes);
        let mut output = [0_u8; 32];
        output.copy_from_slice(&digest);
        Ok(Self(output))
    }

    /// Returns the fixed-width digest bytes; this does not confer authority.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Returns the diagnostic lowercase hexadecimal representation.
    pub fn to_hex(self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(64);
        for byte in self.0 {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }
}

/// Produce the exact encode-only canonical binary representation defined by
/// BUS-A08 A08-5 v1. This function does not hash or authorize the input.
pub fn canonical_watermark_closure_bytes(
    candidate: &WatermarkClosureCandidate,
    report: &WatermarkClosurePreflightReport,
) -> Result<Vec<u8>, WatermarkClosureEncodingError> {
    if report.profile() != candidate.profile()
        || report.timeline() != candidate.timeline()
        || report.target() != candidate.target()
        || report.participant_count() != candidate.participant_count()
    {
        return Err(WatermarkClosureEncodingError::MetadataMismatch);
    }

    let mut output = Vec::new();
    append(&mut output, DOMAIN_SEPARATION)?;
    put_u16(&mut output, ENCODING_VERSION)?;
    put_u8(&mut output, HASH_ALGORITHM_SHA256)?;

    let profile = candidate.profile();
    put_string(&mut output, profile.profile().as_str())?;
    put_u32(&mut output, profile.revision().get())?;
    put_u32(&mut output, profile.contract().get())?;
    put_string(&mut output, candidate.timeline().as_str())?;

    put_u32(&mut output, candidate.manifest_version().get())?;
    // A structurally validated candidate can only carry Complete.
    put_u8(&mut output, 0x01)?;

    let causal_scope = candidate.causal_scope();
    put_string(&mut output, causal_scope.id().as_str())?;
    put_u32(&mut output, causal_scope.revision().get())?;
    // A structurally validated candidate can only carry Declared.
    put_u8(&mut output, 0x01)?;

    put_u128(&mut output, candidate.target().ticks())?;

    let closures = candidate.closures();
    put_count(&mut output, closures.len())?;
    let mut previous_participant = None;
    for closure in closures {
        let participant = closure.participant().get();
        validate_strict_order(
            previous_participant,
            participant,
            WatermarkClosureEncodingError::DuplicateClosureIdentity,
            WatermarkClosureEncodingError::NonCanonicalClosureOrder,
        )?;
        previous_participant = Some(participant);

        put_u64(&mut output, participant)?;
        put_string(&mut output, closure.evidence().as_str())?;
    }

    let blockers = report.deadline_blockers();
    put_count(&mut output, blockers.len())?;
    let mut previous_identity = None;
    for blocker in blockers {
        let identity = blocker.registration.deadline.identity;
        let key = (identity.owner, identity.id, identity.generation);
        validate_strict_order(
            previous_identity,
            key,
            WatermarkClosureEncodingError::DuplicateDeadlineIdentity,
            WatermarkClosureEncodingError::NonCanonicalDeadlineOrder,
        )?;
        previous_identity = Some(key);

        put_u64(&mut output, identity.owner)?;
        put_u64(&mut output, identity.id)?;
        put_u64(&mut output, identity.generation)?;
        put_u128(&mut output, blocker.registration.deadline.at.ticks())?;
        put_u32(&mut output, blocker.registration.microstep)?;
        put_bool(&mut output, blocker.registration.commutative)?;
        let status = encode_deadline_status(blocker.status)?;
        put_u8(&mut output, status)?;
        put_option_u16(&mut output, blocker.failure_code)?;
    }

    Ok(output)
}

fn validate_strict_order<T: Ord>(
    previous: Option<T>,
    current: T,
    duplicate_error: WatermarkClosureEncodingError,
    order_error: WatermarkClosureEncodingError,
) -> Result<(), WatermarkClosureEncodingError> {
    if let Some(previous) = previous {
        match current.cmp(&previous) {
            core::cmp::Ordering::Less => return Err(order_error),
            core::cmp::Ordering::Equal => return Err(duplicate_error),
            core::cmp::Ordering::Greater => {}
        }
    }
    Ok(())
}

fn encode_deadline_status(status: DeadlineStatus) -> Result<u8, WatermarkClosureEncodingError> {
    match status {
        DeadlineStatus::Scheduled => Ok(0x01),
        DeadlineStatus::CancelPending => Ok(0x02),
        DeadlineStatus::Claimed => Ok(0x03),
        DeadlineStatus::Dispatched => Ok(0x04),
        DeadlineStatus::Failed => Ok(0x05),
        DeadlineStatus::Completed | DeadlineStatus::Cancelled | DeadlineStatus::Superseded => {
            Err(WatermarkClosureEncodingError::UnsupportedDeadlineStatus)
        }
    }
}

fn reserve_output(
    output: &mut Vec<u8>,
    additional: usize,
) -> Result<(), WatermarkClosureEncodingError> {
    output
        .try_reserve(additional)
        .map_err(|_| WatermarkClosureEncodingError::AllocationFailed)
}

fn append(output: &mut Vec<u8>, bytes: &[u8]) -> Result<(), WatermarkClosureEncodingError> {
    reserve_output(output, bytes.len())?;
    output.extend_from_slice(bytes);
    Ok(())
}

fn put_u8(output: &mut Vec<u8>, value: u8) -> Result<(), WatermarkClosureEncodingError> {
    append(output, &[value])
}

fn put_u16(output: &mut Vec<u8>, value: u16) -> Result<(), WatermarkClosureEncodingError> {
    append(output, &value.to_be_bytes())
}

fn put_u32(output: &mut Vec<u8>, value: u32) -> Result<(), WatermarkClosureEncodingError> {
    append(output, &value.to_be_bytes())
}

fn put_u64(output: &mut Vec<u8>, value: u64) -> Result<(), WatermarkClosureEncodingError> {
    append(output, &value.to_be_bytes())
}

fn put_u128(output: &mut Vec<u8>, value: u128) -> Result<(), WatermarkClosureEncodingError> {
    append(output, &value.to_be_bytes())
}

fn put_count(output: &mut Vec<u8>, value: usize) -> Result<(), WatermarkClosureEncodingError> {
    let value = u32::try_from(value).map_err(|_| WatermarkClosureEncodingError::LengthOverflow)?;
    put_u32(output, value)
}

fn put_string(output: &mut Vec<u8>, value: &str) -> Result<(), WatermarkClosureEncodingError> {
    put_count(output, value.len())?;
    append(output, value.as_bytes())
}

fn put_bool(output: &mut Vec<u8>, value: bool) -> Result<(), WatermarkClosureEncodingError> {
    put_u8(output, u8::from(value))
}

fn put_option_u16(
    output: &mut Vec<u8>,
    value: Option<u16>,
) -> Result<(), WatermarkClosureEncodingError> {
    match value {
        None => put_u8(output, 0x00),
        Some(value) => {
            put_u8(output, 0x01)?;
            put_u16(output, value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AdmissionProfileKey, AdmittedCancellation, CausalScopeDisposition, CausalScopeId,
        CausalScopeReference, CausalScopeRevision, ClaimPermit, ClosureEvidenceId, ContractVersion,
        DeadlineBook, DeadlineRegistration, OwnedDeadline, ParticipantId, ProfileId,
        ProfileRevision, SyntheticClosureFixture, TemporalIdentity, TimelineId,
        WatermarkClosureCandidate, WatermarkManifestDefinition, WatermarkManifestDisposition,
        WatermarkManifestVersion, issue_synthetic_closure,
    };
    use sun_chronos_time::MachineTime;

    // Keeps every canonical candidate field independently mutable in the sensitivity tests.
    #[allow(clippy::too_many_arguments)]
    fn candidate(
        profile_id: &'static str,
        profile_revision: u32,
        contract_version: u32,
        timeline_id: &'static str,
        manifest_version: u32,
        scope_id: &'static str,
        scope_revision: u32,
        target: u128,
        evidence_11: &'static str,
        evidence_29: &'static str,
    ) -> WatermarkClosureCandidate {
        let profile = AdmissionProfileKey::new(
            ProfileId::new(profile_id).unwrap(),
            ProfileRevision::new(profile_revision),
            ContractVersion::new(contract_version),
        );
        let timeline = TimelineId::new(timeline_id).unwrap();
        let participants = [ParticipantId::new(11), ParticipantId::new(29)];
        let scope = CausalScopeReference::new(
            CausalScopeId::new(scope_id).unwrap(),
            CausalScopeRevision::new(scope_revision).unwrap(),
            CausalScopeDisposition::Declared,
        );
        let manifest = WatermarkManifestDefinition::new(
            profile,
            timeline,
            WatermarkManifestVersion::new(manifest_version).unwrap(),
            WatermarkManifestDisposition::Complete,
            &participants,
            scope,
        )
        .validate()
        .unwrap();
        let closures = [
            issue_synthetic_closure(
                profile,
                participants[1],
                timeline,
                MachineTime::from_ticks(target),
                ClosureEvidenceId::new(evidence_29).unwrap(),
                SyntheticClosureFixture,
            ),
            issue_synthetic_closure(
                profile,
                participants[0],
                timeline,
                MachineTime::from_ticks(target),
                ClosureEvidenceId::new(evidence_11).unwrap(),
                SyntheticClosureFixture,
            ),
        ];
        WatermarkClosureCandidate::build(manifest, MachineTime::from_ticks(target), &closures)
            .unwrap()
    }

    fn candidate_with_participants(first: u64, second: u64) -> WatermarkClosureCandidate {
        let profile = AdmissionProfileKey::new(
            ProfileId::new("fixture.sms").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(22),
        );
        let timeline = TimelineId::new("fixture.timeline").unwrap();
        let participants = [ParticipantId::new(first), ParticipantId::new(second)];
        let scope = CausalScopeReference::new(
            CausalScopeId::new("fixture.scope").unwrap(),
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
        let evidence_first = if first == 12 {
            "fixture:closure:12"
        } else {
            "fixture:closure:11"
        };
        let closures = [
            issue_synthetic_closure(
                profile,
                participants[1],
                timeline,
                MachineTime::from_ticks(123),
                ClosureEvidenceId::new("fixture:closure:29").unwrap(),
                SyntheticClosureFixture,
            ),
            issue_synthetic_closure(
                profile,
                participants[0],
                timeline,
                MachineTime::from_ticks(123),
                ClosureEvidenceId::new(evidence_first).unwrap(),
                SyntheticClosureFixture,
            ),
        ];
        WatermarkClosureCandidate::build(manifest, MachineTime::from_ticks(123), &closures).unwrap()
    }

    fn one_participant_candidate() -> WatermarkClosureCandidate {
        let profile = AdmissionProfileKey::new(
            ProfileId::new("fixture.sms").unwrap(),
            ProfileRevision::new(7),
            ContractVersion::new(22),
        );
        let timeline = TimelineId::new("fixture.timeline").unwrap();
        let participant = ParticipantId::new(11);
        let participants = [participant];
        let scope = CausalScopeReference::new(
            CausalScopeId::new("fixture.scope").unwrap(),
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
        let closure = issue_synthetic_closure(
            profile,
            participant,
            timeline,
            MachineTime::from_ticks(123),
            ClosureEvidenceId::new("fixture:closure:11").unwrap(),
            SyntheticClosureFixture,
        );
        WatermarkClosureCandidate::build(manifest, MachineTime::from_ticks(123), &[closure])
            .unwrap()
    }

    fn fixture_candidate() -> WatermarkClosureCandidate {
        candidate(
            "fixture.sms",
            7,
            22,
            "fixture.timeline",
            1,
            "fixture.scope",
            3,
            123,
            "fixture:closure:11",
            "fixture:closure:29",
        )
    }

    fn clear_report(candidate: &WatermarkClosureCandidate) -> WatermarkClosurePreflightReport {
        WatermarkClosurePreflightReport::inspect(candidate, &DeadlineBook::new(8, 8, 8)).unwrap()
    }

    fn identity(owner: u64, id: u64, generation: u64) -> TemporalIdentity {
        TemporalIdentity {
            owner,
            id,
            generation,
        }
    }

    fn blocked_report() -> WatermarkClosurePreflightReport {
        let candidate = fixture_candidate();
        let mut deadlines = DeadlineBook::new(8, 8, 8);
        let registration = DeadlineRegistration::new(OwnedDeadline {
            identity: identity(7, 3, 2),
            at: MachineTime::from_ticks(120),
        })
        .with_microstep(4)
        .commutative(false);
        deadlines.publish_for_test(registration).unwrap();
        WatermarkClosurePreflightReport::inspect(&candidate, &deadlines).unwrap()
    }

    fn hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut output = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        output
    }

    #[test]
    fn clear_reference_vector_matches_exact_bytes_and_sha256() {
        let candidate = fixture_candidate();
        let report = clear_report(&candidate);
        let bytes = canonical_watermark_closure_bytes(&candidate, &report).unwrap();
        assert_eq!(bytes.len(), 187);
        assert_eq!(
            hex(&bytes),
            "53554e004255532d4130380057415445524d41524b2d434c4f53555245000001010000000b666978747572652e736d73000000070000001600000010666978747572652e74696d656c696e6500000001010000000d666978747572652e73636f706500000003010000000000000000000000000000007b00000002000000000000000b00000012666978747572653a636c6f737572653a3131000000000000001d00000012666978747572653a636c6f737572653a323900000000"
        );
        let digest = WatermarkClosureDigest::compute(&candidate, &report).unwrap();
        assert_eq!(
            digest.to_hex(),
            "c2bbf8802777ceb69464109e7f981fb4fb270df0701c9e1b45ae31a6faea630c"
        );
        assert_eq!(digest.as_bytes().len(), 32);
    }

    #[test]
    fn blocked_reference_vector_matches_exact_bytes_and_sha256() {
        let candidate = fixture_candidate();
        let report = blocked_report();
        let bytes = canonical_watermark_closure_bytes(&candidate, &report).unwrap();
        assert_eq!(bytes.len(), 234);
        assert_eq!(
            hex(&bytes),
            "53554e004255532d4130380057415445524d41524b2d434c4f53555245000001010000000b666978747572652e736d73000000070000001600000010666978747572652e74696d656c696e6500000001010000000d666978747572652e73636f706500000003010000000000000000000000000000007b00000002000000000000000b00000012666978747572653a636c6f737572653a3131000000000000001d00000012666978747572653a636c6f737572653a3239000000010000000000000007000000000000000300000000000000020000000000000000000000000000007800000004000100"
        );
        let digest = WatermarkClosureDigest::compute(&candidate, &report).unwrap();
        assert_eq!(
            digest.to_hex(),
            "04083ce430f7c9575bb054c2865b37f05986e80a29b518b171403a6b7e450b4d"
        );
    }

    #[test]
    fn strict_order_validation_rejects_duplicate_and_descending_ids() {
        assert_eq!(
            validate_strict_order(
                Some(11_u64),
                11_u64,
                WatermarkClosureEncodingError::DuplicateClosureIdentity,
                WatermarkClosureEncodingError::NonCanonicalClosureOrder,
            ),
            Err(WatermarkClosureEncodingError::DuplicateClosureIdentity)
        );
        assert_eq!(
            validate_strict_order(
                Some(29_u64),
                11_u64,
                WatermarkClosureEncodingError::DuplicateDeadlineIdentity,
                WatermarkClosureEncodingError::NonCanonicalDeadlineOrder,
            ),
            Err(WatermarkClosureEncodingError::NonCanonicalDeadlineOrder)
        );
        assert_eq!(
            validate_strict_order(
                Some(11_u64),
                29_u64,
                WatermarkClosureEncodingError::DuplicateClosureIdentity,
                WatermarkClosureEncodingError::NonCanonicalClosureOrder,
            ),
            Ok(())
        );
    }

    #[test]
    fn deadline_status_tags_are_explicit_and_terminal_states_are_rejected() {
        assert_eq!(encode_deadline_status(DeadlineStatus::Scheduled), Ok(0x01));
        assert_eq!(
            encode_deadline_status(DeadlineStatus::CancelPending),
            Ok(0x02)
        );
        assert_eq!(encode_deadline_status(DeadlineStatus::Claimed), Ok(0x03));
        assert_eq!(encode_deadline_status(DeadlineStatus::Dispatched), Ok(0x04));
        assert_eq!(encode_deadline_status(DeadlineStatus::Failed), Ok(0x05));
        for terminal in [
            DeadlineStatus::Completed,
            DeadlineStatus::Cancelled,
            DeadlineStatus::Superseded,
        ] {
            assert_eq!(
                encode_deadline_status(terminal),
                Err(WatermarkClosureEncodingError::UnsupportedDeadlineStatus)
            );
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn output_reservation_failure_fails_closed() {
        let mut output = Vec::new();
        assert_eq!(
            reserve_output(&mut output, usize::MAX),
            Err(WatermarkClosureEncodingError::AllocationFailed)
        );
        assert!(output.is_empty());
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn collection_count_overflow_fails_closed() {
        let mut output = Vec::new();
        assert_eq!(
            put_count(
                &mut output,
                usize::try_from(u64::from(u32::MAX) + 1).unwrap_or(0)
            ),
            Err(WatermarkClosureEncodingError::LengthOverflow)
        );
        assert!(output.is_empty());
    }

    #[test]
    fn sha256_known_answer_vector_is_correct() {
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn closure_input_permutation_has_identical_canonical_bytes_and_digest() {
        let candidate = fixture_candidate();
        let reversed = {
            let profile = candidate.profile();
            let timeline = candidate.timeline();
            let scope = candidate.causal_scope();
            let participants = [ParticipantId::new(11), ParticipantId::new(29)];
            let manifest = WatermarkManifestDefinition::new(
                profile,
                timeline,
                candidate.manifest_version(),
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
                    candidate.target(),
                    ClosureEvidenceId::new("fixture:closure:11").unwrap(),
                    SyntheticClosureFixture,
                ),
                issue_synthetic_closure(
                    profile,
                    participants[1],
                    timeline,
                    candidate.target(),
                    ClosureEvidenceId::new("fixture:closure:29").unwrap(),
                    SyntheticClosureFixture,
                ),
            ];
            WatermarkClosureCandidate::build(manifest, candidate.target(), &closures).unwrap()
        };
        let report = clear_report(&candidate);
        assert_eq!(
            canonical_watermark_closure_bytes(&candidate, &report).unwrap(),
            canonical_watermark_closure_bytes(&reversed, &clear_report(&reversed)).unwrap()
        );
        assert_eq!(
            WatermarkClosureDigest::compute(&candidate, &report),
            WatermarkClosureDigest::compute(&reversed, &clear_report(&reversed))
        );
    }

    #[test]
    fn candidate_report_metadata_mismatch_fails_before_encoding() {
        let first = fixture_candidate();
        let report = clear_report(&first);
        let different_profile = candidate(
            "fixture.other",
            7,
            22,
            "fixture.timeline",
            1,
            "fixture.scope",
            3,
            123,
            "fixture:closure:11",
            "fixture:closure:29",
        );
        assert_eq!(
            canonical_watermark_closure_bytes(&different_profile, &report),
            Err(WatermarkClosureEncodingError::MetadataMismatch)
        );
        assert_eq!(
            WatermarkClosureDigest::compute(&different_profile, &report),
            Err(WatermarkClosureEncodingError::MetadataMismatch)
        );

        let different_timeline = candidate(
            "fixture.sms",
            7,
            22,
            "fixture.other.timeline",
            1,
            "fixture.scope",
            3,
            123,
            "fixture:closure:11",
            "fixture:closure:29",
        );
        let different_target = candidate(
            "fixture.sms",
            7,
            22,
            "fixture.timeline",
            1,
            "fixture.scope",
            3,
            124,
            "fixture:closure:11",
            "fixture:closure:29",
        );
        let different_count = one_participant_candidate();
        for mismatch in [different_timeline, different_target, different_count] {
            assert_eq!(
                canonical_watermark_closure_bytes(&mismatch, &report),
                Err(WatermarkClosureEncodingError::MetadataMismatch)
            );
        }
    }

    #[test]
    fn each_candidate_identity_field_changes_the_preimage() {
        let baseline = fixture_candidate();
        let baseline_bytes =
            canonical_watermark_closure_bytes(&baseline, &clear_report(&baseline)).unwrap();
        let variants = [
            candidate(
                "fixture.other",
                7,
                22,
                "fixture.timeline",
                1,
                "fixture.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                8,
                22,
                "fixture.timeline",
                1,
                "fixture.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                23,
                "fixture.timeline",
                1,
                "fixture.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.other.timeline",
                1,
                "fixture.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.timeline",
                2,
                "fixture.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.timeline",
                1,
                "fixture.other.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.timeline",
                1,
                "fixture.scope",
                4,
                123,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.timeline",
                1,
                "fixture.scope",
                3,
                124,
                "fixture:closure:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.timeline",
                1,
                "fixture.scope",
                3,
                123,
                "fixture:changed:11",
                "fixture:closure:29",
            ),
            candidate(
                "fixture.sms",
                7,
                22,
                "fixture.timeline",
                1,
                "fixture.scope",
                3,
                123,
                "fixture:closure:11",
                "fixture:changed:29",
            ),
        ];
        for variant in variants {
            let bytes =
                canonical_watermark_closure_bytes(&variant, &clear_report(&variant)).unwrap();
            assert_ne!(bytes, baseline_bytes);
        }
        let changed_participant = candidate_with_participants(12, 29);
        assert_ne!(
            canonical_watermark_closure_bytes(
                &changed_participant,
                &clear_report(&changed_participant)
            )
            .unwrap(),
            baseline_bytes
        );
    }

    #[test]
    fn blocker_identity_descriptor_and_order_mutations_change_the_preimage() {
        let candidate = fixture_candidate();
        let baseline = blocked_report();
        let baseline_bytes = canonical_watermark_closure_bytes(&candidate, &baseline).unwrap();

        for (owner, id, generation, at, microstep, commutative) in [
            (8, 3, 2, 120, 4, false),
            (7, 4, 2, 120, 4, false),
            (7, 3, 3, 120, 4, false),
            (7, 3, 2, 121, 4, false),
            (7, 3, 2, 120, 5, false),
            (7, 3, 2, 120, 4, true),
        ] {
            let mut book = DeadlineBook::new(8, 8, 8);
            book.publish_for_test(
                DeadlineRegistration::new(OwnedDeadline {
                    identity: identity(owner, id, generation),
                    at: MachineTime::from_ticks(at),
                })
                .with_microstep(microstep)
                .commutative(commutative),
            )
            .unwrap();
            let report = WatermarkClosurePreflightReport::inspect(&candidate, &book).unwrap();
            assert_ne!(
                canonical_watermark_closure_bytes(&candidate, &report).unwrap(),
                baseline_bytes
            );
        }
    }

    #[test]
    fn blocker_status_and_failure_code_are_encoded_distinctly() {
        let candidate = fixture_candidate();
        let mut scheduled = DeadlineBook::new(8, 8, 8);
        let id = identity(7, 3, 2);
        scheduled
            .publish_for_test(DeadlineRegistration::new(OwnedDeadline {
                identity: id,
                at: MachineTime::from_ticks(120),
            }))
            .unwrap();
        let scheduled_report =
            WatermarkClosurePreflightReport::inspect(&candidate, &scheduled).unwrap();
        let scheduled_bytes =
            canonical_watermark_closure_bytes(&candidate, &scheduled_report).unwrap();

        let mut cancel_pending = DeadlineBook::new(8, 8, 8);
        cancel_pending
            .publish_for_test(DeadlineRegistration::new(OwnedDeadline {
                identity: id,
                at: MachineTime::from_ticks(120),
            }))
            .unwrap();
        cancel_pending
            .request_cancel(AdmittedCancellation::new(
                id,
                MachineTime::from_ticks(119),
                None,
            ))
            .unwrap();
        let cancel_report =
            WatermarkClosurePreflightReport::inspect(&candidate, &cancel_pending).unwrap();
        assert_ne!(
            scheduled_bytes,
            canonical_watermark_closure_bytes(&candidate, &cancel_report).unwrap()
        );

        let mut claimed = DeadlineBook::new(8, 8, 8);
        claimed
            .publish_for_test(DeadlineRegistration::new(OwnedDeadline {
                identity: id,
                at: MachineTime::from_ticks(120),
            }))
            .unwrap();
        claimed
            .claim_at(
                MachineTime::from_ticks(120),
                ClaimPermit::new(MachineTime::from_ticks(120)),
            )
            .unwrap();
        let claimed_report =
            WatermarkClosurePreflightReport::inspect(&candidate, &claimed).unwrap();
        assert_ne!(
            scheduled_bytes,
            canonical_watermark_closure_bytes(&candidate, &claimed_report).unwrap()
        );

        let mut dispatched = DeadlineBook::new(8, 8, 8);
        dispatched
            .publish_for_test(DeadlineRegistration::new(OwnedDeadline {
                identity: id,
                at: MachineTime::from_ticks(120),
            }))
            .unwrap();
        dispatched
            .claim_at(
                MachineTime::from_ticks(120),
                ClaimPermit::new(MachineTime::from_ticks(120)),
            )
            .unwrap();
        dispatched.dispatch(id).unwrap();
        let dispatched_report =
            WatermarkClosurePreflightReport::inspect(&candidate, &dispatched).unwrap();
        assert_ne!(
            scheduled_bytes,
            canonical_watermark_closure_bytes(&candidate, &dispatched_report).unwrap()
        );

        let mut failed = DeadlineBook::new(8, 8, 8);
        failed
            .publish_for_test(DeadlineRegistration::new(OwnedDeadline {
                identity: id,
                at: MachineTime::from_ticks(120),
            }))
            .unwrap();
        failed
            .claim_at(
                MachineTime::from_ticks(120),
                ClaimPermit::new(MachineTime::from_ticks(120)),
            )
            .unwrap();
        failed.fail(id, 0x21).unwrap();
        let failed_report = WatermarkClosurePreflightReport::inspect(&candidate, &failed).unwrap();
        let failed_bytes = canonical_watermark_closure_bytes(&candidate, &failed_report).unwrap();
        assert_ne!(scheduled_bytes, failed_bytes);
        assert_ne!(
            canonical_watermark_closure_bytes(&candidate, &claimed_report).unwrap(),
            failed_bytes
        );

        let mut different_failure = DeadlineBook::new(8, 8, 8);
        different_failure
            .publish_for_test(DeadlineRegistration::new(OwnedDeadline {
                identity: id,
                at: MachineTime::from_ticks(120),
            }))
            .unwrap();
        different_failure
            .claim_at(
                MachineTime::from_ticks(120),
                ClaimPermit::new(MachineTime::from_ticks(120)),
            )
            .unwrap();
        different_failure.fail(id, 0x22).unwrap();
        let different_failure_report =
            WatermarkClosurePreflightReport::inspect(&candidate, &different_failure).unwrap();
        assert_ne!(
            failed_bytes,
            canonical_watermark_closure_bytes(&candidate, &different_failure_report).unwrap()
        );
    }

    #[test]
    fn deadline_insertion_permutation_preserves_blocker_bytes() {
        let candidate = fixture_candidate();
        let a = DeadlineRegistration::new(OwnedDeadline {
            identity: identity(1, 9, 1),
            at: MachineTime::from_ticks(120),
        });
        let b = DeadlineRegistration::new(OwnedDeadline {
            identity: identity(7, 3, 2),
            at: MachineTime::from_ticks(121),
        });
        let mut left = DeadlineBook::new(8, 8, 8);
        left.publish_for_test(a).unwrap();
        left.publish_for_test(b).unwrap();
        let mut right = DeadlineBook::new(8, 8, 8);
        right.publish_for_test(b).unwrap();
        right.publish_for_test(a).unwrap();
        let left_report = WatermarkClosurePreflightReport::inspect(&candidate, &left).unwrap();
        let right_report = WatermarkClosurePreflightReport::inspect(&candidate, &right).unwrap();
        assert_eq!(
            canonical_watermark_closure_bytes(&candidate, &left_report).unwrap(),
            canonical_watermark_closure_bytes(&candidate, &right_report).unwrap()
        );
    }

    #[test]
    fn terminal_deadline_status_is_rejected_if_present_in_report() {
        // A08-4 intentionally filters terminal records out of its blocker report.
        // This assertion records the reachable invariant without manufacturing
        // an impossible report through a test-only production API.
        let candidate = fixture_candidate();
        let mut book = DeadlineBook::new(8, 8, 8);
        let id = identity(7, 3, 2);
        book.publish_for_test(DeadlineRegistration::new(OwnedDeadline {
            identity: id,
            at: MachineTime::from_ticks(120),
        }))
        .unwrap();
        book.claim_at(
            MachineTime::from_ticks(120),
            ClaimPermit::new(MachineTime::from_ticks(120)),
        )
        .unwrap();
        book.dispatch(id).unwrap();
        book.complete(id).unwrap();
        let report = WatermarkClosurePreflightReport::inspect(&candidate, &book).unwrap();
        assert!(report.deadline_blockers().is_empty());
        assert!(canonical_watermark_closure_bytes(&candidate, &report).is_ok());
    }
}
