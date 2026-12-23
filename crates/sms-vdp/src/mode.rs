//! Pure, non-temporal decoding of SMS VDP Mode 4 selection bits.
//!
//! The decoder is intentionally separate from rendering and scheduling. It
//! identifies the documented mode selected by raw register positions; it does
//! not enable construction of a VDP part number or implement extended-height
//! rendering.

use super::{DisplayHeight, VdpPartNumber};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VdpMode4Selection {
    NotMode4,
    Mode4(DisplayHeight),
    InvalidTextMode,
    Unresolved,
}

/// Decode the Mode 4 selection for an explicit VDP part number.
///
/// Decode the raw Mode 4 register bits using the documented M4/M3/M2/M1
/// positions:
/// - R0 bit 2 is M4.
/// - R0 bit 1 is M3.
/// - R1 bit 4 is M1.
/// - R1 bit 3 is M2.
///
/// For 315-5124, M1=1 combinations are invalid text mode. For 315-5246,
/// M2=1, M1=1, M3=0 selects 224 lines; M2=1, M1=0, M3=1 selects 240 lines;
/// M2=M1=M3=1 returns to 192 lines. The register reference also recommends
/// M3=1 for Mode 4, while the mode matrix lists M3=0 combinations. Therefore
/// the SMS1 renderer blocks M3=0 with BlockUnresolved pending physical evidence.
/// This is only mode decoding: 315-5246 construction/rendering remain gated.
pub(crate) fn mode4_selection(part_number: VdpPartNumber, r0: u8, r1: u8) -> VdpMode4Selection {
    if r0 & 0x04 == 0 {
        return VdpMode4Selection::NotMode4;
    }

    let m3 = r0 & 0x02 != 0;
    let m1 = r1 & 0x10 != 0;
    let m2 = r1 & 0x08 != 0;

    if !m1 {
        if part_number == VdpPartNumber::Sms3155124 && !m3 {
            return VdpMode4Selection::Unresolved;
        }
        return match part_number {
            VdpPartNumber::Sms3155246 if m2 && m3 => {
                VdpMode4Selection::Mode4(DisplayHeight::Lines240)
            }
            _ => VdpMode4Selection::Mode4(DisplayHeight::Lines192),
        };
    }

    if !m2 {
        return VdpMode4Selection::InvalidTextMode;
    }

    match part_number {
        VdpPartNumber::Sms3155124 => VdpMode4Selection::InvalidTextMode,
        VdpPartNumber::Sms3155246 => {
            if m3 {
                VdpMode4Selection::Mode4(DisplayHeight::Lines192)
            } else {
                VdpMode4Selection::Mode4(DisplayHeight::Lines224)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VdpMode4Selection, mode4_selection};
    use crate::{DisplayHeight, VdpPartNumber};

    #[test]
    fn mode4_selection_matches_documented_raw_register_matrix_by_part_number() {
        let cases = [
            (
                0x04,
                0x00,
                VdpMode4Selection::Unresolved,
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
            ),
            (
                0x04,
                0x10,
                VdpMode4Selection::InvalidTextMode,
                VdpMode4Selection::InvalidTextMode,
            ),
            (
                0x04,
                0x08,
                VdpMode4Selection::Unresolved,
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
            ),
            (
                0x04,
                0x18,
                VdpMode4Selection::InvalidTextMode,
                VdpMode4Selection::Mode4(DisplayHeight::Lines224),
            ),
            (
                0x06,
                0x00,
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
            ),
            (
                0x06,
                0x10,
                VdpMode4Selection::InvalidTextMode,
                VdpMode4Selection::InvalidTextMode,
            ),
            (
                0x06,
                0x08,
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
                VdpMode4Selection::Mode4(DisplayHeight::Lines240),
            ),
            (
                0x06,
                0x18,
                VdpMode4Selection::InvalidTextMode,
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
            ),
        ];

        for (r0, r1, sms1_expected, sms2_expected) in cases {
            assert_eq!(
                mode4_selection(VdpPartNumber::Sms3155124, r0, r1),
                sms1_expected,
                "315-5124 R0={r0:#04x} R1={r1:#04x}"
            );
            assert_eq!(
                mode4_selection(VdpPartNumber::Sms3155246, r0, r1),
                sms2_expected,
                "315-5246 R0={r0:#04x} R1={r1:#04x}"
            );
        }
    }

    #[test]
    fn non_mode4_register_combinations_remain_outside_this_decoder() {
        for r0 in [0x00, 0x01, 0x02, 0x03] {
            for r1 in [0x00, 0x08, 0x10, 0x18] {
                assert_eq!(
                    mode4_selection(VdpPartNumber::Sms3155124, r0, r1),
                    VdpMode4Selection::NotMode4
                );
                assert_eq!(
                    mode4_selection(VdpPartNumber::Sms3155246, r0, r1),
                    VdpMode4Selection::NotMode4
                );
            }
        }
    }
}
