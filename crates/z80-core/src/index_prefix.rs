//! DD/FD opcode classification shared by the resumable Z80 prefix decoder.
//!
//! This module classifies whether an opcode substitutes HL/H/L/(HL) with IX/IY
//! forms. It does not implement indexed instruction execution or DDCB/FDCB.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IndexOpcodeClass {
    UsesIndex,
    Ignored,
    IndexedCb,
}

/// Classify the terminal opcode after a DD/FD prefix.
///
/// UsesIndex routes the terminal byte to the DD/FD executor; any member not
/// implemented there remains fail-closed. Ignored permits the existing BASE
/// decoder to run without refetching the already sampled opcode byte.
pub(crate) const fn classify_index_opcode(opcode: u8) -> IndexOpcodeClass {
    if opcode == 0xCB {
        return IndexOpcodeClass::IndexedCb;
    }

    if matches!(
        opcode,
        0x09 | 0x19
            | 0x21
            | 0x22
            | 0x23
            | 0x29
            | 0x2A
            | 0x2B
            | 0x39
            | 0xE1
            | 0xE3
            | 0xE5
            | 0xE9
            | 0xF9
            | 0x24
            | 0x25
            | 0x26
            | 0x2C
            | 0x2D
            | 0x2E
            | 0x34
            | 0x35
            | 0x36
    ) {
        return IndexOpcodeClass::UsesIndex;
    }

    if opcode >= 0x40 && opcode <= 0x7F && opcode != 0x76 {
        let destination = (opcode >> 3) & 0x07;
        let source = opcode & 0x07;
        if matches!(destination, 4..=6) || matches!(source, 4..=6) {
            return IndexOpcodeClass::UsesIndex;
        }
    }

    if opcode >= 0x80 && opcode <= 0xBF && matches!(opcode & 0x07, 4..=6) {
        return IndexOpcodeClass::UsesIndex;
    }

    IndexOpcodeClass::Ignored
}


use super::alu8::Alu8Operation;
use super::base_decode::{alu8_indirect_hl_operation, alu8_register_operation};
use super::Z80Register8;

pub(super) fn indexed_memory_load_register(opcode: u8) -> Option<Z80Register8> {
    match opcode {
        0x46 => Some(Z80Register8::B),
        0x4E => Some(Z80Register8::C),
        0x56 => Some(Z80Register8::D),
        0x5E => Some(Z80Register8::E),
        0x66 => Some(Z80Register8::H),
        0x6E => Some(Z80Register8::L),
        0x7E => Some(Z80Register8::A),
        _ => None,
    }
}

pub(super) fn indexed_memory_store_register(opcode: u8) -> Option<Z80Register8> {
    match opcode {
        0x70 => Some(Z80Register8::B),
        0x71 => Some(Z80Register8::C),
        0x72 => Some(Z80Register8::D),
        0x73 => Some(Z80Register8::E),
        0x74 => Some(Z80Register8::H),
        0x75 => Some(Z80Register8::L),
        0x77 => Some(Z80Register8::A),
        _ => None,
    }
}

pub(super) fn is_indexed_memory_e4a_opcode(opcode: u8) -> bool {
    opcode == 0x36
        || indexed_memory_load_register(opcode).is_some()
        || indexed_memory_store_register(opcode).is_some()
}

pub(super) fn is_indexed_memory_alu_e4b_opcode(opcode: u8) -> bool {
    alu8_indirect_hl_operation(opcode).is_some()
}

pub(super) fn is_indexed_memory_inc_dec_e4c_opcode(opcode: u8) -> bool {
    matches!(opcode, 0x34 | 0x35)
}

pub(super) fn indexed_half_alu_operation(opcode: u8) -> Option<(Alu8Operation, u8)> {
    if !(0x80..=0xBF).contains(&opcode) || !matches!(opcode & 0x07, 4 | 5) {
        return None;
    }
    let (operation, _) = alu8_register_operation(opcode)?;
    Some((operation, opcode & 0x07))
}

pub(super) fn indexed_half_register_transfer_fields(opcode: u8) -> Option<(u8, u8)> {
    if opcode & 0xC0 != 0x40 || opcode == 0x76 {
        return None;
    }
    let destination = (opcode >> 3) & 0x07;
    let source = opcode & 0x07;
    if destination == 6 || source == 6 || !(matches!(destination, 4 | 5) || matches!(source, 4 | 5))
    {
        return None;
    }
    Some((destination, source))
}

#[cfg(test)]
mod tests {
    use super::{IndexOpcodeClass, classify_index_opcode};

    #[test]
    fn classifies_index_register_and_indexed_memory_families() {
        for opcode in [
            0x09, 0x19, 0x21, 0x22, 0x23, 0x29, 0x2A, 0x2B, 0x39, 0xE1, 0xE3, 0xE5, 0xE9, 0xF9,
            0x24, 0x25, 0x26, 0x2C, 0x2D, 0x2E, 0x34, 0x35, 0x36, 0x46, 0x4E, 0x56, 0x5E, 0x66,
            0x6E, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, 0x7E, 0x86, 0x8E, 0x96, 0x9E, 0xA6,
            0xAE, 0xB6, 0xBE, 0x84, 0x85, 0x8C, 0x8D, 0x94, 0x95, 0x9C, 0x9D, 0xA4, 0xA5, 0xAC,
            0xAD, 0xB4, 0xB5, 0xBC, 0xBD,
        ] {
            assert_eq!(
                classify_index_opcode(opcode),
                IndexOpcodeClass::UsesIndex,
                "{opcode:02X}"
            );
        }
    }

    #[test]
    fn preserves_documented_ignored_prefix_exceptions() {
        for opcode in [0x00, 0x08, 0x10, 0x18, 0x76, 0xC3, 0xC5, 0xEB, 0xF3, 0xFB] {
            assert_eq!(
                classify_index_opcode(opcode),
                IndexOpcodeClass::Ignored,
                "{opcode:02X}"
            );
        }
    }

    #[test]
    fn routes_cb_to_the_separate_indexed_cb_family() {
        assert_eq!(classify_index_opcode(0xCB), IndexOpcodeClass::IndexedCb);
    }


    #[test]
    fn indexed_memory_classifiers_cover_load_store_alu_and_inc_dec_families() {
        use super::{
            indexed_memory_load_register, indexed_memory_store_register,
            is_indexed_memory_alu_e4b_opcode, is_indexed_memory_e4a_opcode,
            is_indexed_memory_inc_dec_e4c_opcode,
        };
        use crate::Z80Register8;

        for (opcode, register) in [
            (0x46, Z80Register8::B),
            (0x4E, Z80Register8::C),
            (0x56, Z80Register8::D),
            (0x5E, Z80Register8::E),
            (0x66, Z80Register8::H),
            (0x6E, Z80Register8::L),
            (0x7E, Z80Register8::A),
        ] {
            assert_eq!(indexed_memory_load_register(opcode), Some(register));
            assert!(is_indexed_memory_e4a_opcode(opcode));
        }
        for (opcode, register) in [
            (0x70, Z80Register8::B),
            (0x71, Z80Register8::C),
            (0x72, Z80Register8::D),
            (0x73, Z80Register8::E),
            (0x74, Z80Register8::H),
            (0x75, Z80Register8::L),
            (0x77, Z80Register8::A),
        ] {
            assert_eq!(indexed_memory_store_register(opcode), Some(register));
            assert!(is_indexed_memory_e4a_opcode(opcode));
        }
        assert!(is_indexed_memory_e4a_opcode(0x36));
        assert_eq!(indexed_memory_load_register(0x40), None);
        assert_eq!(indexed_memory_store_register(0x76), None);
        assert!(!is_indexed_memory_e4a_opcode(0x34));

        for opcode in [0x86, 0x8E, 0x96, 0x9E, 0xA6, 0xAE, 0xB6, 0xBE] {
            assert!(is_indexed_memory_alu_e4b_opcode(opcode), "{opcode:02X}");
        }
        assert!(!is_indexed_memory_alu_e4b_opcode(0x84));
        assert!(is_indexed_memory_inc_dec_e4c_opcode(0x34));
        assert!(is_indexed_memory_inc_dec_e4c_opcode(0x35));
        assert!(!is_indexed_memory_inc_dec_e4c_opcode(0x36));
    }

    #[test]
    fn indexed_half_register_classifiers_reject_memory_and_non_index_fields() {
        use super::{indexed_half_alu_operation, indexed_half_register_transfer_fields};
        use crate::alu8::Alu8Operation;

        for (opcode, operation, field) in [
            (0x84, Alu8Operation::Add, 4),
            (0x85, Alu8Operation::Add, 5),
            (0x8C, Alu8Operation::Adc, 4),
            (0x8D, Alu8Operation::Adc, 5),
            (0x94, Alu8Operation::Sub, 4),
            (0x95, Alu8Operation::Sub, 5),
            (0x9C, Alu8Operation::Sbc, 4),
            (0x9D, Alu8Operation::Sbc, 5),
            (0xA4, Alu8Operation::And, 4),
            (0xA5, Alu8Operation::And, 5),
            (0xAC, Alu8Operation::Xor, 4),
            (0xAD, Alu8Operation::Xor, 5),
            (0xB4, Alu8Operation::Or, 4),
            (0xB5, Alu8Operation::Or, 5),
            (0xBC, Alu8Operation::Compare, 4),
            (0xBD, Alu8Operation::Compare, 5),
        ] {
            assert_eq!(indexed_half_alu_operation(opcode), Some((operation, field)));
        }
        for opcode in [0x80, 0x86, 0xC4, 0xA6] {
            assert_eq!(indexed_half_alu_operation(opcode), None, "{opcode:02X}");
        }

        for opcode in 0x40_u8..=0x7F {
            let destination = (opcode >> 3) & 7;
            let source = opcode & 7;
            let expected = if opcode != 0x76
                && destination != 6
                && source != 6
                && (matches!(destination, 4 | 5) || matches!(source, 4 | 5))
            {
                Some((destination, source))
            } else {
                None
            };
            assert_eq!(
                indexed_half_register_transfer_fields(opcode),
                expected,
                "{opcode:02X}"
            );
        }
    }

    #[test]
    fn every_opcode_has_one_deterministic_classification() {
        for opcode in 0_u8..=u8::MAX {
            assert!(matches!(
                classify_index_opcode(opcode),
                IndexOpcodeClass::UsesIndex
                    | IndexOpcodeClass::Ignored
                    | IndexOpcodeClass::IndexedCb
            ));
        }
    }
}
