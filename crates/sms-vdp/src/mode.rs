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
}

/// Decode the Mode 4 selection for an explicit VDP part number.
///
/// Raw register positions are used because published references do not use
/// M1/M2/M3 labels consistently:
/// - R0 bit 2 selects Mode 4.
/// - R0 bit 1 enables the extended-height selector.
/// - R1 bit 4 selects 224 lines when extended height is enabled.
/// - R1 bit 3 selects 240 lines when extended height is enabled.
///
/// For 315-5124, the extended-height combination is not available; R1 bit 4
/// selects the documented invalid text mode. For 315-5246, selecting both
/// height bits together returns to 192 lines. This is only mode decoding:
/// 315-5246 construction and rendering remain independently gated.
pub(crate) fn mode4_selection(
    part_number: VdpPartNumber,
    r0: u8,
    r1: u8,
) -> VdpMode4Selection {
    if r0 & 0x04 == 0 {
        return VdpMode4Selection::NotMode4;
    }

    let extended_height_enabled = r0 & 0x02 != 0;
    let select_224 = r1 & 0x10 != 0;
    let select_240 = r1 & 0x08 != 0;

    if !select_224 {
        return match part_number {
            VdpPartNumber::Sms3155246 if extended_height_enabled && select_240 => {
                VdpMode4Selection::Mode4(DisplayHeight::Lines240)
            }
            _ => VdpMode4Selection::Mode4(DisplayHeight::Lines192),
        };
    }

    if !extended_height_enabled {
        return VdpMode4Selection::InvalidTextMode;
    }

    match part_number {
        VdpPartNumber::Sms3155124 => VdpMode4Selection::InvalidTextMode,
        VdpPartNumber::Sms3155246 => {
            if select_240 {
                VdpMode4Selection::Mode4(DisplayHeight::Lines192)
            } else {
                VdpMode4Selection::Mode4(DisplayHeight::Lines224)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{mode4_selection, VdpMode4Selection};
    use crate::{DisplayHeight, VdpPartNumber};

    #[test]
    fn mode4_selection_matches_documented_raw_register_matrix_by_part_number() {
        let cases = [
            (
                0x04,
                0x00,
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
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
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
                VdpMode4Selection::Mode4(DisplayHeight::Lines192),
            ),
            (
                0x04,
                0x18,
                VdpMode4Selection::InvalidTextMode,
                VdpMode4Selection::InvalidTextMode,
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
                VdpMode4Selection::Mode4(DisplayHeight::Lines224),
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
