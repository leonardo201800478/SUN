//! Pure BASE opcode classifiers and operand/flag helpers.
//!
//! Instruction sequencing, microstate, bus transactions, WAIT handling and
//! snapshots remain owned by the parent Z80 state machine.

use super::{Alu8Operation, Z80Register8, Z80RegisterPair};

pub(super) fn jump_condition_matches(opcode: u8, flags: u8, condition_taken: bool) -> bool {
    if opcode == 0xC3 {
        condition_taken
    } else {
        jump_condition(opcode, flags) == Some(condition_taken)
    }
}

pub(super) fn relative_jump_condition(opcode: u8, flags: u8) -> Option<bool> {
    if opcode & 0xE7 != 0x20 {
        return None;
    }
    let (mask, set_means_true) = match (opcode >> 3) & 0x03 {
        0 => (0x40, false), // NZ
        1 => (0x40, true),  // Z
        2 => (0x01, false), // NC
        3 => (0x01, true),  // C
        _ => return None,
    };
    Some(((flags & mask) != 0) == set_means_true)
}

pub(super) fn jump_condition(opcode: u8, flags: u8) -> Option<bool> {
    if opcode & 0xC7 != 0xC2 && opcode & 0xC7 != 0xC0 && opcode & 0xC7 != 0xC4 {
        return None;
    }

    let condition = (opcode >> 3) & 0x07;
    let (mask, set_means_true) = match condition {
        0 => (0x40, false), // NZ
        1 => (0x40, true),  // Z
        2 => (0x01, false), // NC
        3 => (0x01, true),  // C
        4 => (0x04, false), // PO
        5 => (0x04, true),  // PE
        6 => (0x80, false), // P
        7 => (0x80, true),  // M
        _ => return None,
    };
    Some(((flags & mask) != 0) == set_means_true)
}

pub(super) fn alu8_immediate_operation(opcode: u8) -> Option<Alu8Operation> {
    match opcode {
        0xC6 => Some(Alu8Operation::Add),
        0xCE => Some(Alu8Operation::Adc),
        0xD6 => Some(Alu8Operation::Sub),
        0xDE => Some(Alu8Operation::Sbc),
        0xE6 => Some(Alu8Operation::And),
        0xEE => Some(Alu8Operation::Xor),
        0xF6 => Some(Alu8Operation::Or),
        0xFE => Some(Alu8Operation::Compare),
        _ => None,
    }
}

pub(super) fn alu8_indirect_hl_operation(opcode: u8) -> Option<Alu8Operation> {
    match opcode {
        0x86 => Some(Alu8Operation::Add),
        0x8E => Some(Alu8Operation::Adc),
        0x96 => Some(Alu8Operation::Sub),
        0x9E => Some(Alu8Operation::Sbc),
        0xA6 => Some(Alu8Operation::And),
        0xAE => Some(Alu8Operation::Xor),
        0xB6 => Some(Alu8Operation::Or),
        0xBE => Some(Alu8Operation::Compare),
        _ => None,
    }
}

pub(super) fn alu8_register_operation(opcode: u8) -> Option<(Alu8Operation, Z80Register8)> {
    if !(0x80..=0xBF).contains(&opcode) {
        return None;
    }

    let operation = match (opcode >> 3) & 0x07 {
        0 => Alu8Operation::Add,
        1 => Alu8Operation::Adc,
        2 => Alu8Operation::Sub,
        3 => Alu8Operation::Sbc,
        4 => Alu8Operation::And,
        5 => Alu8Operation::Xor,
        6 => Alu8Operation::Or,
        7 => Alu8Operation::Compare,
        _ => return None,
    };
    let source = Z80Register8::from_opcode_field(opcode & 0x07)?;
    Some((operation, source))
}

pub(super) fn inc_dec_register_pair_operation(opcode: u8) -> Option<(Z80RegisterPair, bool)> {
    match opcode {
        0x03 => Some((Z80RegisterPair::BC, true)),
        0x13 => Some((Z80RegisterPair::DE, true)),
        0x23 => Some((Z80RegisterPair::HL, true)),
        0x33 => Some((Z80RegisterPair::SP, true)),
        0x0B => Some((Z80RegisterPair::BC, false)),
        0x1B => Some((Z80RegisterPair::DE, false)),
        0x2B => Some((Z80RegisterPair::HL, false)),
        0x3B => Some((Z80RegisterPair::SP, false)),
        _ => None,
    }
}

pub(super) fn add_hl_register_pair_operation(opcode: u8) -> Option<Z80RegisterPair> {
    match opcode {
        0x09 => Some(Z80RegisterPair::BC),
        0x19 => Some(Z80RegisterPair::DE),
        0x29 => Some(Z80RegisterPair::HL),
        0x39 => Some(Z80RegisterPair::SP),
        _ => None,
    }
}

pub(super) fn index_add_register_pair_operation(opcode: u8) -> Option<Z80RegisterPair> {
    match opcode {
        0x09 => Some(Z80RegisterPair::BC),
        0x19 => Some(Z80RegisterPair::DE),
        0x29 => Some(Z80RegisterPair::HL),
        0x39 => Some(Z80RegisterPair::SP),
        _ => None,
    }
}

pub(super) fn add_hl_flags(previous_flags: u8, lhs: u16, rhs: u16) -> u8 {
    let sum = u32::from(lhs) + u32::from(rhs);
    let half_carry = (lhs & 0x0FFF) + (rhs & 0x0FFF) > 0x0FFF;
    (previous_flags & 0xC4)
        | (((sum as u16 >> 8) as u8) & 0x28)
        | if half_carry { 0x10 } else { 0 }
        | if sum > 0xFFFF { 0x01 } else { 0 }
}

pub(super) fn inc_dec_register_operation(opcode: u8) -> Option<(Z80Register8, bool)> {
    let is_increment = opcode & 0xC7 == 0x04;
    let is_decrement = opcode & 0xC7 == 0x05;
    if !is_increment && !is_decrement {
        return None;
    }

    let register = Z80Register8::from_opcode_field((opcode >> 3) & 0x07)?;
    Some((register, is_increment))
}

pub(super) fn immediate_load_register(opcode: u8) -> Option<Z80Register8> {
    match opcode {
        0x06 => Some(Z80Register8::B),
        0x0E => Some(Z80Register8::C),
        0x16 => Some(Z80Register8::D),
        0x1E => Some(Z80Register8::E),
        0x26 => Some(Z80Register8::H),
        0x2E => Some(Z80Register8::L),
        0x3E => Some(Z80Register8::A),
        _ => None,
    }
}

pub(super) fn immediate_load_register_pair(opcode: u8) -> Option<Z80RegisterPair> {
    match opcode {
        0x01 => Some(Z80RegisterPair::BC),
        0x11 => Some(Z80RegisterPair::DE),
        0x21 => Some(Z80RegisterPair::HL),
        0x31 => Some(Z80RegisterPair::SP),
        _ => None,
    }
}

pub(super) fn register_transfer_fields(opcode: u8) -> Option<(Z80Register8, Z80Register8)> {
    if opcode & 0xC0 != 0x40 {
        return None;
    }

    let destination = Z80Register8::from_opcode_field((opcode >> 3) & 0x07)?;
    let source = Z80Register8::from_opcode_field(opcode & 0x07)?;
    Some((destination, source))
}

#[cfg(test)]
mod tests {
    use super::{
        add_hl_flags, add_hl_register_pair_operation, alu8_immediate_operation,
        alu8_indirect_hl_operation, alu8_register_operation, immediate_load_register,
        immediate_load_register_pair, inc_dec_register_operation, inc_dec_register_pair_operation,
        index_add_register_pair_operation, jump_condition, jump_condition_matches,
        register_transfer_fields, relative_jump_condition,
    };
    use crate::{Alu8Operation, Z80Register8, Z80RegisterPair};

    #[test]
    fn conditional_control_flow_classifiers_cover_all_conditions() {
        let conditions = [
            (0x40, false),
            (0x40, true),
            (0x01, false),
            (0x01, true),
            (0x04, false),
            (0x04, true),
            (0x80, false),
            (0x80, true),
        ];
        for (condition, (mask, set_means_true)) in conditions.into_iter().enumerate() {
            let flags = 0;
            let expected = !set_means_true;
            for base in [0xC2, 0xC0, 0xC4] {
                let opcode = base | ((condition as u8) << 3);
                assert_eq!(
                    jump_condition(opcode, flags),
                    Some(expected),
                    "{opcode:02X}"
                );
                assert_eq!(
                    jump_condition(opcode, flags | mask),
                    Some(set_means_true),
                    "{opcode:02X}"
                );
            }
            let relative_opcode = 0x20 + ((condition as u8) << 3);
            if condition < 4 {
                assert_eq!(
                    relative_jump_condition(relative_opcode, flags),
                    Some(expected),
                    "{relative_opcode:02X}"
                );
                assert_eq!(
                    relative_jump_condition(relative_opcode, flags | mask),
                    Some(set_means_true),
                    "{relative_opcode:02X}"
                );
            } else {
                assert_eq!(relative_jump_condition(relative_opcode, flags), None);
            }
        }
        assert_eq!(jump_condition(0xC3, 0), None);
        assert!(jump_condition_matches(0xC3, 0, true));
        assert!(!jump_condition_matches(0xC3, 0, false));
        assert_eq!(relative_jump_condition(0x18, 0), None);
    }

    #[test]
    fn alu8_opcode_classifiers_cover_register_indirect_and_immediate_forms() {
        let operations = [
            Alu8Operation::Add,
            Alu8Operation::Adc,
            Alu8Operation::Sub,
            Alu8Operation::Sbc,
            Alu8Operation::And,
            Alu8Operation::Xor,
            Alu8Operation::Or,
            Alu8Operation::Compare,
        ];
        let immediate = [0xC6, 0xCE, 0xD6, 0xDE, 0xE6, 0xEE, 0xF6, 0xFE];
        let indirect = [0x86, 0x8E, 0x96, 0x9E, 0xA6, 0xAE, 0xB6, 0xBE];
        for (index, operation) in operations.into_iter().enumerate() {
            assert_eq!(alu8_immediate_operation(immediate[index]), Some(operation));
            assert_eq!(alu8_indirect_hl_operation(indirect[index]), Some(operation));
            for field in 0..8 {
                let opcode = 0x80 | ((index as u8) << 3) | field;
                let expected =
                    Z80Register8::from_opcode_field(field).map(|register| (operation, register));
                assert_eq!(alu8_register_operation(opcode), expected, "{opcode:02X}");
            }
        }
        assert_eq!(alu8_immediate_operation(0xC7), None);
        assert_eq!(alu8_indirect_hl_operation(0x87), None);
        assert_eq!(alu8_register_operation(0xC0), None);
    }

    #[test]
    fn immediate_load_classifiers_cover_all_base_register_targets() {
        let registers = [
            (0x06, Z80Register8::B),
            (0x0E, Z80Register8::C),
            (0x16, Z80Register8::D),
            (0x1E, Z80Register8::E),
            (0x26, Z80Register8::H),
            (0x2E, Z80Register8::L),
            (0x3E, Z80Register8::A),
        ];
        for (opcode, register) in registers {
            assert_eq!(immediate_load_register(opcode), Some(register));
        }
        let pairs = [
            (0x01, Z80RegisterPair::BC),
            (0x11, Z80RegisterPair::DE),
            (0x21, Z80RegisterPair::HL),
            (0x31, Z80RegisterPair::SP),
        ];
        for (opcode, pair) in pairs {
            assert_eq!(immediate_load_register_pair(opcode), Some(pair));
        }
        for opcode in [0x00, 0x34, 0x36, 0x40, 0x76, 0xC6] {
            assert_eq!(immediate_load_register(opcode), None);
            assert_eq!(immediate_load_register_pair(opcode), None);
        }
    }

    #[test]
    fn register_and_pair_classifiers_reject_memory_and_unsupported_fields() {
        let registers = [
            Z80Register8::B,
            Z80Register8::C,
            Z80Register8::D,
            Z80Register8::E,
            Z80Register8::H,
            Z80Register8::L,
            Z80Register8::A,
        ];
        for (field, register) in [0_u8, 1, 2, 3, 4, 5, 7].into_iter().zip(registers) {
            assert_eq!(
                inc_dec_register_operation(0x04 | (field << 3)),
                Some((register, true))
            );
            assert_eq!(
                inc_dec_register_operation(0x05 | (field << 3)),
                Some((register, false))
            );
        }
        assert_eq!(inc_dec_register_operation(0x34), None);
        assert_eq!(inc_dec_register_operation(0x35), None);

        for opcode in 0x40_u8..=0x7F {
            let destination = Z80Register8::from_opcode_field((opcode >> 3) & 7);
            let source = Z80Register8::from_opcode_field(opcode & 7);
            let expected = if opcode == 0x76 {
                None
            } else {
                destination.zip(source)
            };
            assert_eq!(register_transfer_fields(opcode), expected, "{opcode:02X}");
        }

        let pairs = [
            (0x03, Z80RegisterPair::BC, true),
            (0x13, Z80RegisterPair::DE, true),
            (0x23, Z80RegisterPair::HL, true),
            (0x33, Z80RegisterPair::SP, true),
            (0x0B, Z80RegisterPair::BC, false),
            (0x1B, Z80RegisterPair::DE, false),
            (0x2B, Z80RegisterPair::HL, false),
            (0x3B, Z80RegisterPair::SP, false),
        ];
        for (opcode, pair, increment) in pairs {
            assert_eq!(
                inc_dec_register_pair_operation(opcode),
                Some((pair, increment))
            );
        }
        for (opcode, pair) in [
            (0x09, Z80RegisterPair::BC),
            (0x19, Z80RegisterPair::DE),
            (0x29, Z80RegisterPair::HL),
            (0x39, Z80RegisterPair::SP),
        ] {
            assert_eq!(add_hl_register_pair_operation(opcode), Some(pair));
            assert_eq!(index_add_register_pair_operation(opcode), Some(pair));
        }
        assert_eq!(inc_dec_register_pair_operation(0x02), None);
        assert_eq!(add_hl_register_pair_operation(0x08), None);
        assert_eq!(index_add_register_pair_operation(0x08), None);
    }

    #[test]
    fn add_hl_flags_take_xy_from_result_high_byte() {
        assert_eq!(add_hl_flags(0xFF, 0x0FFF, 0x0001), 0xD4);
        assert_eq!(add_hl_flags(0xFF, 0xFFFF, 0x0001), 0xD5);
        assert_eq!(add_hl_flags(0x00, 0x0001, 0x0001), 0x00);
    }
}
