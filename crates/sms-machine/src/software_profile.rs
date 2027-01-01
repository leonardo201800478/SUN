//! Explicit software-compatibility target for the first SUN V2 SMS runtime.
//!
//! These values identify the intended software model and video standard. They
//! are not a claim about a particular physical board, ASIC, CPU or BIOS.
//! The authorized SMS1 Japan/NTSC compatibility scope is defined by
//! ADR-0012 (`docs/decisions/ADR-0012-sms1-software-compatibility-profile.md`).

use sun_device_contracts::ProfileIdentity;
use sun_sms_vdp::{DisplayHeight, VdpPartNumber, VdpRegion};
use sun_z80_core::Z80ResetPolicy;

/// SMS console generation selected for the software-compatibility target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmsConsoleModel {
    MasterSystem1,
    MasterSystem2,
}

/// Commercial market selected for the software-compatibility target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SmsMarket {
    Japan,
    Export,
    Brazil,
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

    pub const fn vdp_part_number(self) -> VdpPartNumber {
        match self.console {
            SmsConsoleModel::MasterSystem1 => VdpPartNumber::Sms3155124,
            SmsConsoleModel::MasterSystem2 => VdpPartNumber::Sms3155246,
        }
    }

    pub const fn is_japanese_th(self) -> bool {
        matches!(self.market, SmsMarket::Japan)
    }

    /// Select the Z80 reset compatibility policy for this software profile.
    pub const fn z80_reset_policy(self) -> Z80ResetPolicy {
        let _ = self;
        Z80ResetPolicy::unknown_extension_state()
    }

    /// Convert this software profile into the compatibility registry identity.
    pub const fn profile_identity(self) -> Option<ProfileIdentity> {
        ProfileIdentity::new(self.id, self.revision, self.contract_revision)
    }
}

/// SMS1 / Japan / NTSC (60 Hz, 262 lines, Japanese TH readback).
pub const SMS1_NTSC_JAPAN: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms1-ntsc-japan",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem1,
    market: SmsMarket::Japan,
    video_region: VdpRegion::Ntsc,
    display_height: DisplayHeight::Lines192,
};

/// SMS1 / USA-Export / NTSC (60 Hz, 262 lines, Export TH readback).
pub const SMS1_NTSC_EXPORT: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms1-ntsc-export",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem1,
    market: SmsMarket::Export,
    video_region: VdpRegion::Ntsc,
    display_height: DisplayHeight::Lines192,
};

/// SMS1 / Brazil / PAL-M (60 Hz, 262 lines, Export TH readback).
pub const SMS1_PAL_M_BRAZIL: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms1-pal-m-brazil",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem1,
    market: SmsMarket::Brazil,
    video_region: VdpRegion::Ntsc,
    display_height: DisplayHeight::Lines192,
};

/// SMS1 / Europe / PAL (50 Hz, 313 lines, Export TH readback).
pub const SMS1_PAL_EUROPE: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms1-pal-europe",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem1,
    market: SmsMarket::Export,
    video_region: VdpRegion::Pal,
    display_height: DisplayHeight::Lines192,
};

/// SMS2 (315-5246) / USA-Export / NTSC (60 Hz, 262 lines, 192/224-line capable).
pub const SMS2_NTSC_EXPORT: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms2-ntsc-export",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem2,
    market: SmsMarket::Export,
    video_region: VdpRegion::Ntsc,
    display_height: DisplayHeight::Lines192,
};

/// SMS2 (315-5246) / Brazil / PAL-M (60 Hz, 262 lines, 192/224-line capable).
pub const SMS2_PAL_M_BRAZIL: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms2-pal-m-brazil",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem2,
    market: SmsMarket::Brazil,
    video_region: VdpRegion::Ntsc,
    display_height: DisplayHeight::Lines192,
};

/// SMS2 (315-5246) / Europe / PAL (50 Hz, 313 lines, 192/224/240-line capable).
pub const SMS2_PAL_EUROPE: SmsSoftwareProfile = SmsSoftwareProfile {
    id: "sms2-pal-europe",
    revision: 1,
    contract_revision: 1,
    console: SmsConsoleModel::MasterSystem2,
    market: SmsMarket::Export,
    video_region: VdpRegion::Pal,
    display_height: DisplayHeight::Lines192,
};

#[cfg(test)]
mod tests {
    use super::{SMS1_NTSC_JAPAN, SmsConsoleModel, SmsMarket};
    use sun_sms_vdp::{DisplayHeight, VdpRegion};

    #[test]
    fn every_sms_software_profile_preserves_its_own_identity() {
        use super::{
            SMS1_NTSC_EXPORT, SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_NTSC_EXPORT,
            SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL,
        };

        let profiles = [
            (SMS1_NTSC_JAPAN, "sms1-ntsc-japan"),
            (SMS1_NTSC_EXPORT, "sms1-ntsc-export"),
            (SMS1_PAL_M_BRAZIL, "sms1-pal-m-brazil"),
            (SMS1_PAL_EUROPE, "sms1-pal-europe"),
            (SMS2_NTSC_EXPORT, "sms2-ntsc-export"),
            (SMS2_PAL_M_BRAZIL, "sms2-pal-m-brazil"),
            (SMS2_PAL_EUROPE, "sms2-pal-europe"),
        ];

        for (profile, expected_id) in profiles {
            assert_eq!(
                profile.profile_identity().map(|identity| identity.id()),
                Some(expected_id)
            );
        }
    }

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
