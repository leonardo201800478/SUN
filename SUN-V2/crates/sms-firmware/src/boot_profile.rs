//! Fail-closed SMS physical-profile and firmware-selection contract.
//!
//! This module plans the firmware path only. It does not construct a memory map,
//! alter reset state, map BIOS bytes, execute the CPU, or authorize gated bus effects.

use crate::{FirmwareImage, FirmwareMarket, SmsFirmwareModel};
use core::fmt;

/// A profile field whose value is not established remains explicitly unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileEvidence<T> {
    Known(T),
    Unknown,
}

/// Physical SMS-family model. This is not a software/header region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsPhysicalModel {
    MasterSystem,
    MarkIII,
}

/// Video standard established for the physical console profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsVideoStandard {
    Ntsc,
    Pal,
    PalM,
}

/// Whether the physical profile itself has been accepted as an evidence-backed identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileAcceptance {
    Accepted,
    Unresolved,
}

/// Whether this exact physical profile contains native system firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwarePresence {
    Required,
    Absent,
    Unknown,
}

/// Boot policy. Compatibility bypass is deliberately explicit and non-fidelity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsBootPolicy {
    Fidelity,
    ExplicitCompatibilityBypass,
}

/// Invalid static profile metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootProfileError {
    EmptyProfileId,
    EmptyEvidenceReference,
    EmptyBoardRevision,
    EmptyFirmwareId,
    ZeroFirmwareSize,
    FirmwarelessProfileHasFirmwareAllowlist,
    MarkIIIProfileCannotRequireFirmware,
}

impl fmt::Display for BootProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for BootProfileError {}

/// Exact firmware content identity accepted by one physical profile.
///
/// The descriptor ID is not sufficient on its own: size and SHA-256 must also
/// match the validated FirmwareImage descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcceptedFirmwareIdentity {
    id: &'static str,
    expected_size: usize,
    expected_sha256: [u8; 32],
}

impl AcceptedFirmwareIdentity {
    pub fn new(
        id: &'static str,
        expected_size: usize,
        expected_sha256: [u8; 32],
    ) -> Result<Self, BootProfileError> {
        if id.trim().is_empty() {
            return Err(BootProfileError::EmptyFirmwareId);
        }
        if expected_size == 0 {
            return Err(BootProfileError::ZeroFirmwareSize);
        }
        Ok(Self {
            id,
            expected_size,
            expected_sha256,
        })
    }

    pub const fn id(self) -> &'static str {
        self.id
    }

    pub const fn expected_size(self) -> usize {
        self.expected_size
    }

    pub const fn expected_sha256(self) -> [u8; 32] {
        self.expected_sha256
    }
}

/// Immutable description of a physical SMS-family machine profile.
///
/// The allowlist is an explicit evidence-backed compatibility relation. It is
/// never derived from a cartridge header, filename, market label, or image size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootProfile {
    profile_id: &'static str,
    acceptance: ProfileAcceptance,
    model: ProfileEvidence<SmsPhysicalModel>,
    board_revision: ProfileEvidence<&'static str>,
    market: ProfileEvidence<FirmwareMarket>,
    video_standard: ProfileEvidence<SmsVideoStandard>,
    firmware_presence: FirmwarePresence,
    accepted_firmware: Vec<AcceptedFirmwareIdentity>,
    evidence_reference: &'static str,
}

impl BootProfile {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        profile_id: &'static str,
        acceptance: ProfileAcceptance,
        model: ProfileEvidence<SmsPhysicalModel>,
        board_revision: ProfileEvidence<&'static str>,
        market: ProfileEvidence<FirmwareMarket>,
        video_standard: ProfileEvidence<SmsVideoStandard>,
        firmware_presence: FirmwarePresence,
        accepted_firmware: Vec<AcceptedFirmwareIdentity>,
        evidence_reference: &'static str,
    ) -> Result<Self, BootProfileError> {
        if profile_id.trim().is_empty() {
            return Err(BootProfileError::EmptyProfileId);
        }
        if evidence_reference.trim().is_empty() {
            return Err(BootProfileError::EmptyEvidenceReference);
        }
        if matches!(board_revision, ProfileEvidence::Known(revision) if revision.trim().is_empty())
        {
            return Err(BootProfileError::EmptyBoardRevision);
        }
        if model == ProfileEvidence::Known(SmsPhysicalModel::MarkIII)
            && firmware_presence == FirmwarePresence::Required
        {
            return Err(BootProfileError::MarkIIIProfileCannotRequireFirmware);
        }
        if firmware_presence == FirmwarePresence::Absent && !accepted_firmware.is_empty() {
            return Err(BootProfileError::FirmwarelessProfileHasFirmwareAllowlist);
        }
        Ok(Self {
            profile_id,
            acceptance,
            model,
            board_revision,
            market,
            video_standard,
            firmware_presence,
            accepted_firmware,
            evidence_reference,
        })
    }

    pub const fn profile_id(&self) -> &'static str {
        self.profile_id
    }

    pub const fn acceptance(&self) -> ProfileAcceptance {
        self.acceptance
    }

    pub const fn model(&self) -> ProfileEvidence<SmsPhysicalModel> {
        self.model
    }

    pub const fn board_revision(&self) -> ProfileEvidence<&'static str> {
        self.board_revision
    }

    pub const fn market(&self) -> ProfileEvidence<FirmwareMarket> {
        self.market
    }

    pub const fn video_standard(&self) -> ProfileEvidence<SmsVideoStandard> {
        self.video_standard
    }

    pub const fn firmware_presence(&self) -> FirmwarePresence {
        self.firmware_presence
    }

    pub fn accepted_firmware(&self) -> &[AcceptedFirmwareIdentity] {
        &self.accepted_firmware
    }

    pub const fn evidence_reference(&self) -> &'static str {
        self.evidence_reference
    }
}

/// Why a profile cannot produce a fidelity boot plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootBlockReason {
    ProfileUnresolved,
    PhysicalModelUnknown,
    BoardRevisionUnknown,
    MarketUnknown,
    VideoStandardUnknown,
    FirmwarePresenceUnknown,
    RequiredFirmwareMissing,
    RequiredFirmwareAllowlistEmpty,
    FirmwareIdentityNotAccepted,
    FirmwareUnexpectedForFirmwarelessProfile,
}

/// A deterministic boot plan, not an observed machine outcome.
///
/// FirmwareFirst means only that the validated image and accepted profile
/// identity satisfy this host-side policy. It does not claim that BIOS mapping,
/// reset, I/O, interrupts, or execution have been implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootPlan {
    FirmwareFirst {
        profile_id: &'static str,
        firmware_id: &'static str,
    },
    NativeFirmwareless {
        profile_id: &'static str,
    },
    ExplicitCompatibilityFirmwareBypass {
        profile_id: &'static str,
    },
    Blocked {
        profile_id: &'static str,
        reason: BootBlockReason,
    },
}

/// Resolve only the host-side firmware policy for one validated candidate.
///
/// The function is fail-closed: unresolved physical identity, unknown firmware
/// presence, missing required media, and unaccepted image identities are blocked.
pub fn resolve_boot_plan(
    profile: &BootProfile,
    firmware: Option<&FirmwareImage>,
    policy: SmsBootPolicy,
) -> BootPlan {
    let blocked = |reason| BootPlan::Blocked {
        profile_id: profile.profile_id,
        reason,
    };

    if profile.acceptance != ProfileAcceptance::Accepted {
        return blocked(BootBlockReason::ProfileUnresolved);
    }

    if matches!(profile.model, ProfileEvidence::Unknown) {
        return blocked(BootBlockReason::PhysicalModelUnknown);
    }
    if matches!(profile.board_revision, ProfileEvidence::Unknown) {
        return blocked(BootBlockReason::BoardRevisionUnknown);
    }
    if matches!(
        profile.market,
        ProfileEvidence::Unknown | ProfileEvidence::Known(FirmwareMarket::Unknown)
    ) {
        return blocked(BootBlockReason::MarketUnknown);
    }
    if matches!(profile.video_standard, ProfileEvidence::Unknown) {
        return blocked(BootBlockReason::VideoStandardUnknown);
    }

    match profile.firmware_presence {
        FirmwarePresence::Unknown => blocked(BootBlockReason::FirmwarePresenceUnknown),
        FirmwarePresence::Absent => {
            if firmware.is_some() {
                blocked(BootBlockReason::FirmwareUnexpectedForFirmwarelessProfile)
            } else {
                BootPlan::NativeFirmwareless {
                    profile_id: profile.profile_id,
                }
            }
        }
        FirmwarePresence::Required => {
            if policy == SmsBootPolicy::ExplicitCompatibilityBypass {
                return BootPlan::ExplicitCompatibilityFirmwareBypass {
                    profile_id: profile.profile_id,
                };
            }

            let Some(image) = firmware else {
                return blocked(BootBlockReason::RequiredFirmwareMissing);
            };

            if profile.accepted_firmware.is_empty() {
                return blocked(BootBlockReason::RequiredFirmwareAllowlistEmpty);
            }

            let descriptor = image.descriptor();
            let exact_identity_accepted = profile.accepted_firmware.iter().any(|accepted| {
                accepted.id == descriptor.id()
                    && accepted.expected_size == descriptor.expected_size()
                    && accepted.expected_sha256 == *descriptor.expected_sha256()
            });
            if descriptor.model() != SmsFirmwareModel::MasterSystem || !exact_identity_accepted {
                return blocked(BootBlockReason::FirmwareIdentityNotAccepted);
            }

            BootPlan::FirmwareFirst {
                profile_id: profile.profile_id,
                firmware_id: image.descriptor().id(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BuiltInContent, FirmwareDescriptor, FirmwareImage};
    use sha2::{Digest, Sha256};

    fn synthetic_image() -> FirmwareImage {
        let bytes = b"synthetic SMS firmware".to_vec();
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let descriptor = FirmwareDescriptor::new(
            "synthetic.sms.firmware",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Export,
            "test-only",
            BuiltInContent::Unknown,
            bytes.len(),
            digest,
            "synthetic unit-test bytes",
        )
        .unwrap();
        FirmwareImage::from_bytes(bytes, descriptor).unwrap()
    }

    fn profile_with_metadata(
        acceptance: ProfileAcceptance,
        model: ProfileEvidence<SmsPhysicalModel>,
        board_revision: ProfileEvidence<&'static str>,
        market: ProfileEvidence<FirmwareMarket>,
        video_standard: ProfileEvidence<SmsVideoStandard>,
        presence: FirmwarePresence,
        accepted_firmware: Vec<AcceptedFirmwareIdentity>,
    ) -> BootProfile {
        BootProfile::new(
            "synthetic.sms.profile",
            acceptance,
            model,
            board_revision,
            market,
            video_standard,
            presence,
            accepted_firmware,
            "synthetic unit-test evidence",
        )
        .unwrap()
    }

    fn profile(
        acceptance: ProfileAcceptance,
        model: ProfileEvidence<SmsPhysicalModel>,
        presence: FirmwarePresence,
        accepted_firmware: Vec<AcceptedFirmwareIdentity>,
    ) -> BootProfile {
        profile_with_metadata(
            acceptance,
            model,
            ProfileEvidence::Known("synthetic-revision-a"),
            ProfileEvidence::Known(FirmwareMarket::Export),
            ProfileEvidence::Known(SmsVideoStandard::Ntsc),
            presence,
            accepted_firmware,
        )
    }

    fn accepted_synthetic_firmware() -> AcceptedFirmwareIdentity {
        let image = synthetic_image();
        AcceptedFirmwareIdentity::new(
            image.descriptor().id(),
            image.descriptor().expected_size(),
            *image.descriptor().expected_sha256(),
        )
        .unwrap()
    }

    const MASTER_SYSTEM: ProfileEvidence<SmsPhysicalModel> =
        ProfileEvidence::Known(SmsPhysicalModel::MasterSystem);

    #[test]
    fn accepted_exact_firmware_identity_produces_firmware_first_plan() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::FirmwareFirst {
                profile_id: "synthetic.sms.profile",
                firmware_id: "synthetic.sms.firmware",
            }
        );
    }

    #[test]
    fn unresolved_profile_is_blocked_even_with_matching_firmware() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Unresolved,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::ProfileUnresolved,
            }
        );
    }

    #[test]
    fn unknown_physical_model_is_not_inferred_from_firmware() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            ProfileEvidence::Unknown,
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::PhysicalModelUnknown,
            }
        );
    }

    #[test]
    fn accepted_profile_with_unknown_board_revision_is_blocked() {
        let profile = profile_with_metadata(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            ProfileEvidence::Unknown,
            ProfileEvidence::Known(FirmwareMarket::Export),
            ProfileEvidence::Known(SmsVideoStandard::Ntsc),
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, None, SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::BoardRevisionUnknown,
            }
        );
    }

    #[test]
    fn accepted_profile_with_unknown_market_is_blocked() {
        let profile = profile_with_metadata(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            ProfileEvidence::Known("synthetic-revision-a"),
            ProfileEvidence::Known(FirmwareMarket::Unknown),
            ProfileEvidence::Known(SmsVideoStandard::Ntsc),
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, None, SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::MarketUnknown,
            }
        );
    }

    #[test]
    fn accepted_profile_with_unknown_video_standard_is_blocked() {
        let profile = profile_with_metadata(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            ProfileEvidence::Known("synthetic-revision-a"),
            ProfileEvidence::Known(FirmwareMarket::Export),
            ProfileEvidence::Unknown,
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, None, SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::VideoStandardUnknown,
            }
        );
    }

    #[test]
    fn unknown_firmware_presence_fails_closed() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Unknown,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::FirmwarePresenceUnknown,
            }
        );
    }

    #[test]
    fn required_firmware_cannot_silently_fall_back_when_missing() {
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, None, SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::RequiredFirmwareMissing,
            }
        );
    }

    #[test]
    fn required_firmware_must_match_explicit_profile_allowlist() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![AcceptedFirmwareIdentity::new("different.firmware", 23, [1; 32]).unwrap()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::FirmwareIdentityNotAccepted,
            }
        );
    }

    #[test]
    fn dedicated_store_display_firmware_is_not_accepted_by_sms_console_profile() {
        let bytes = b"synthetic dedicated Store Display Unit firmware".to_vec();
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let descriptor = FirmwareDescriptor::new(
            "sms-store-display-unit-usa",
            SmsFirmwareModel::StoreDisplayUnit,
            FirmwareMarket::StoreDisplay,
            "Store Display Unit",
            BuiltInContent::Unknown,
            bytes.len(),
            digest,
            "synthetic Store Display Unit policy fixture",
        )
        .unwrap();
        let image = FirmwareImage::from_bytes(bytes.clone(), descriptor).unwrap();
        let accepted = AcceptedFirmwareIdentity::new(
            "sms-store-display-unit-usa",
            bytes.len(),
            digest,
        )
        .unwrap();
        let profile = profile_with_metadata(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            ProfileEvidence::Known("synthetic-sms-console-profile"),
            ProfileEvidence::Known(FirmwareMarket::StoreDisplay),
            ProfileEvidence::Known(SmsVideoStandard::Ntsc),
            FirmwarePresence::Required,
            vec![accepted],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::FirmwareIdentityNotAccepted,
            }
        );
    }

    #[test]
    fn same_firmware_id_with_different_sha256_is_rejected() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![
                AcceptedFirmwareIdentity::new(
                    "synthetic.sms.firmware",
                    image.descriptor().expected_size(),
                    [0xA5; 32],
                )
                .unwrap(),
            ],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::FirmwareIdentityNotAccepted,
            }
        );
    }

    #[test]
    fn same_firmware_id_and_digest_with_different_size_is_rejected() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![
                AcceptedFirmwareIdentity::new(
                    "synthetic.sms.firmware",
                    image.descriptor().expected_size() + 1,
                    *image.descriptor().expected_sha256(),
                )
                .unwrap(),
            ],
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::FirmwareIdentityNotAccepted,
            }
        );
    }

    #[test]
    fn empty_allowlist_does_not_authorize_any_firmware() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            Vec::new(),
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::RequiredFirmwareAllowlistEmpty,
            }
        );
    }

    #[test]
    fn mark_iii_uses_native_firmwareless_path() {
        let profile = profile(
            ProfileAcceptance::Accepted,
            ProfileEvidence::Known(SmsPhysicalModel::MarkIII),
            FirmwarePresence::Absent,
            Vec::new(),
        );

        assert_eq!(
            resolve_boot_plan(&profile, None, SmsBootPolicy::Fidelity),
            BootPlan::NativeFirmwareless {
                profile_id: "synthetic.sms.profile",
            }
        );
    }

    #[test]
    fn firmware_is_rejected_for_mark_iii() {
        let image = synthetic_image();
        let profile = profile(
            ProfileAcceptance::Accepted,
            ProfileEvidence::Known(SmsPhysicalModel::MarkIII),
            FirmwarePresence::Absent,
            Vec::new(),
        );

        assert_eq!(
            resolve_boot_plan(&profile, Some(&image), SmsBootPolicy::Fidelity),
            BootPlan::Blocked {
                profile_id: "synthetic.sms.profile",
                reason: BootBlockReason::FirmwareUnexpectedForFirmwarelessProfile,
            }
        );
    }

    #[test]
    fn compatibility_bypass_requires_an_explicit_policy() {
        let profile = profile(
            ProfileAcceptance::Accepted,
            MASTER_SYSTEM,
            FirmwarePresence::Required,
            vec![accepted_synthetic_firmware()],
        );

        assert_eq!(
            resolve_boot_plan(&profile, None, SmsBootPolicy::ExplicitCompatibilityBypass),
            BootPlan::ExplicitCompatibilityFirmwareBypass {
                profile_id: "synthetic.sms.profile",
            }
        );
    }

    #[test]
    fn mark_iii_profile_cannot_require_native_firmware() {
        assert_eq!(
            BootProfile::new(
                "synthetic.mark-iii.profile",
                ProfileAcceptance::Accepted,
                ProfileEvidence::Known(SmsPhysicalModel::MarkIII),
                ProfileEvidence::Known("synthetic-revision-a"),
                ProfileEvidence::Known(FirmwareMarket::Export),
                ProfileEvidence::Known(SmsVideoStandard::Ntsc),
                FirmwarePresence::Required,
                vec![accepted_synthetic_firmware()],
                "synthetic unit-test evidence",
            )
            .unwrap_err(),
            BootProfileError::MarkIIIProfileCannotRequireFirmware
        );
    }

    #[test]
    fn empty_board_revision_is_rejected() {
        assert_eq!(
            BootProfile::new(
                "synthetic.sms.profile",
                ProfileAcceptance::Accepted,
                MASTER_SYSTEM,
                ProfileEvidence::Known(" "),
                ProfileEvidence::Known(FirmwareMarket::Export),
                ProfileEvidence::Known(SmsVideoStandard::Ntsc),
                FirmwarePresence::Required,
                Vec::new(),
                "synthetic unit-test evidence",
            )
            .unwrap_err(),
            BootProfileError::EmptyBoardRevision
        );
    }

    #[test]
    fn empty_firmware_id_is_rejected() {
        assert_eq!(
            AcceptedFirmwareIdentity::new(" ", 1, [0; 32]).unwrap_err(),
            BootProfileError::EmptyFirmwareId
        );
    }

    #[test]
    fn zero_firmware_size_is_rejected() {
        assert_eq!(
            AcceptedFirmwareIdentity::new("synthetic.sms.firmware", 0, [0; 32]).unwrap_err(),
            BootProfileError::ZeroFirmwareSize
        );
    }

    #[test]
    fn firmwareless_profile_cannot_claim_a_firmware_allowlist() {
        assert_eq!(
            BootProfile::new(
                "synthetic.sms.profile",
                ProfileAcceptance::Accepted,
                MASTER_SYSTEM,
                ProfileEvidence::Known("synthetic-revision-a"),
                ProfileEvidence::Known(FirmwareMarket::Export),
                ProfileEvidence::Known(SmsVideoStandard::Ntsc),
                FirmwarePresence::Absent,
                vec![accepted_synthetic_firmware()],
                "synthetic unit-test evidence",
            )
            .unwrap_err(),
            BootProfileError::FirmwarelessProfileHasFirmwareAllowlist
        );
    }
}
