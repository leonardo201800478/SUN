//! Explicit software-compatibility target for the first SUN V2 SMS runtime.
//!
//! These values identify the intended software model and video standard. They
//! are not a claim about a particular physical board, ASIC, CPU or BIOS.
//! The authorized SMS1 Japan/NTSC compatibility scope is defined by
//! ADR-0012 (`docs/decisions/ADR-0012-sms1-software-compatibility-profile.md`).

use sun_device_contracts::ProfileIdentity;
use sun_sms_vdp::{DisplayHeight, VdpRegion};
use sun_z80_core::Z80ResetPolicy;

/// SMS console generation selected for the initial software-compatibility target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmsConsoleModel {
    MasterSystem1,
}

/// Commercial market selected for the initial software-compatibility target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmsMarket {
    Japan,
}

/// Software compatibility profile. Physical hardware identity is deliberately
/// kept outside this type and remains subject to the nine-field admission
/// contract in `device-contracts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsSoftwareProfile {
    id: &'static str,
    revision: u32,
    contract_revision: u32,
    console: SmsConsoleModel,
    market: SmsMarket,
    video_region: VdpRegion,
    display_height: DisplayHeight,
}

impl SmsSoftwareProfile {
    pub const fn id(self) -> &'static str {
        self.id
    }

    pub const fn revision(self) -> u32 {
        self.revision
    }

    pub const fn contract_revision(self) -> u32 {
        self.contract_revision
    }

    pub const fn console(self) -> SmsConsoleModel {
        self.console
    }

    pub const fn market(self) -> SmsMarket {
        self.market
    }

    pub const fn video_region(self) -> VdpRegion {
        self.video_region
    }

    pub const fn display_height(self) -> DisplayHeight {
        self.display_height
    }

    /// Convert this software profile into the exact identity used by
    /// `SmsMachineContext`. This does not create or authorize physical
    /// hardware identity. Production software-modeled I/O is authorized only
    /// through the separate compatibility registry; this does not satisfy or
    /// weaken the physical nine-field identity contract.
    /// Select the Z80 reset compatibility policy for this software profile.
    ///
    /// The SMS1 target preserves unspecified programmer-visible registers and F
    /// (V1 compatibility OBSERVATION) while leaving WZ/Q extension reset values
    /// UNKNOWN. This is not a physical silicon reset guarantee.
    pub const fn z80_reset_policy(self) -> Z80ResetPolicy {
        let _ = self;
        Z80ResetPolicy::unknown_extension_state()
    }

    pub const fn profile_identity(self) -> Option<ProfileIdentity> {
        ProfileIdentity::new(self.id, self.revision, self.contract_revision)
    }
}

/// First software target for the SUN V2 SMS runtime.
///
/// SMS1 / Japan / NTSC is a software-compatibility selection. It must not be
/// used to infer board revision, silicon, I/O ASIC, VDP, CPU or BIOS identity.
pub const SMS1_NTSC_JAPAN: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms1-ntsc-japan",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem1,
    market: SmsMarket::Japan,
    video_region: VdpRegion::Ntsc,
    display_height: DisplayHeight::Lines192,
};

#[cfg(test)]
mod tests {
    use super::{SMS1_NTSC_JAPAN, SmsConsoleModel, SmsMarket};
    use sun_sms_vdp::{DisplayHeight, VdpRegion};

    #[test]
    fn sms1_reset_policy_keeps_undocumented_extension_state_unknown() {
        let policy = SMS1_NTSC_JAPAN.z80_reset_policy();
        assert_eq!(policy.wz, None);
        assert_eq!(policy.q, None);
        assert_eq!(policy.q_previous, None);
    }

    #[test]
    fn first_target_is_sms1_japan_ntsc_192_line_software_profile() {
        assert_eq!(SMS1_NTSC_JAPAN.id(), "sms1-ntsc-japan");
        assert_eq!(SMS1_NTSC_JAPAN.revision(), 1);
        assert_eq!(SMS1_NTSC_JAPAN.contract_revision(), 1);
        assert_eq!(SMS1_NTSC_JAPAN.console(), SmsConsoleModel::MasterSystem1);
        assert_eq!(SMS1_NTSC_JAPAN.market(), SmsMarket::Japan);
        assert_eq!(SMS1_NTSC_JAPAN.video_region(), VdpRegion::Ntsc);
        assert_eq!(SMS1_NTSC_JAPAN.display_height(), DisplayHeight::Lines192);
        assert_eq!(
            SMS1_NTSC_JAPAN
                .profile_identity()
                .map(|identity| identity.id()),
            Some("sms1-ntsc-japan")
        );
    }
}
