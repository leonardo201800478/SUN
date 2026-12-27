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
    (previous_flags & 0xEC)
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

pub(super) fn register_transfer_fields(opcode: u8) -> Option<(Z80Register8, Z80Register8)> {
    if opcode & 0xC0 != 0x40 {
        return None;
    }

    let destination = Z80Register8::from_opcode_field((opcode >> 3) & 0x07)?;
    let source = Z80Register8::from_opcode_field(opcode & 0x07)?;
    Some((destination, source))
}
