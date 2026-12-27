//! Pure ED opcode decoding and arithmetic helpers.
//!
//! Instruction sequencing, microstate, bus transactions and snapshots remain
//! owned by the parent Z80 state machine.

use super::{Z80InterruptMode, Z80Register8, Z80RegisterPair};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdLoadSpecialRegisterTarget {
    I,
    R,
    AccumulatorFromI,
    AccumulatorFromR,
}

pub(super) fn ed_load_special_register_target(opcode: u8) -> Option<EdLoadSpecialRegisterTarget> {
    match opcode {
        0x47 => Some(EdLoadSpecialRegisterTarget::I),
        0x4F => Some(EdLoadSpecialRegisterTarget::R),
        0x57 => Some(EdLoadSpecialRegisterTarget::AccumulatorFromI),
        0x5F => Some(EdLoadSpecialRegisterTarget::AccumulatorFromR),
        _ => None,
    }
}
/// Return the RRD/RLD result and flags. Documented flags follow ZiLOG; F3/F5
/// remain an explicit V1 compatibility observation.
pub(super) fn ed_nibble_rotate_result(
    opcode: u8,
    accumulator: u8,
    memory: u8,
    previous_flags: u8,
) -> Option<(u8, u8, u8)> {
    let (result_a, result_memory) = match opcode {
        0x67 => (
            (accumulator & 0xF0) | (memory & 0x0F),
            ((accumulator & 0x0F) << 4) | (memory >> 4),
        ),
        0x6F => (
            (accumulator & 0xF0) | (memory >> 4),
            (memory << 4) | (accumulator & 0x0F),
        ),
        _ => return None,
    };
    let mut flags = (previous_flags & 0x01) | (result_a & 0xA8);
    if result_a == 0 {
        flags |= 0x40;
    }
    if result_a.count_ones() % 2 == 0 {
        flags |= 0x04;
    }
    Some((result_a, result_memory, flags))
}
pub(super) fn ed_block_io_direction(opcode: u8) -> Option<i16> {
    match opcode {
        0xA2 | 0xA3 | 0xB2 | 0xB3 => Some(1),
        0xAA | 0xAB | 0xBA | 0xBB => Some(-1),
        _ => None,
    }
}
pub(super) fn ed_block_io_is_input(opcode: u8) -> bool {
    matches!(opcode, 0xA2 | 0xAA | 0xB2 | 0xBA)
}
pub(super) fn ed_block_io_is_repeat(opcode: u8) -> bool {
    matches!(opcode, 0xB2 | 0xBA | 0xB3 | 0xBB)
}
pub(super) fn ed_neg_alias(opcode: u8) -> bool {
    opcode & 0xC7 == 0x44
}
pub(super) fn ed_interrupt_mode(opcode: u8) -> Option<Z80InterruptMode> {
    match opcode {
        0x46 | 0x4E | 0x66 | 0x6E => Some(Z80InterruptMode::Mode0),
        0x56 | 0x76 => Some(Z80InterruptMode::Mode1),
        0x5E | 0x7E => Some(Z80InterruptMode::Mode2),
        _ => None,
    }
}
pub(super) fn ed_in_register(opcode: u8) -> Option<Z80Register8> {
    match opcode {
        0x40 => Some(Z80Register8::B),
        0x48 => Some(Z80Register8::C),
        0x50 => Some(Z80Register8::D),
        0x58 => Some(Z80Register8::E),
        0x60 => Some(Z80Register8::H),
        0x68 => Some(Z80Register8::L),
        0x78 => Some(Z80Register8::A),
        _ => None,
    }
}
pub(super) fn ed_adc_sbc_hl_operation(opcode: u8) -> Option<(Z80RegisterPair, bool)> {
    let is_subtract = matches!(opcode, 0x42 | 0x52 | 0x62 | 0x72);
    let pair = match opcode {
        0x4A | 0x42 => Z80RegisterPair::BC,
        0x5A | 0x52 => Z80RegisterPair::DE,
        0x6A | 0x62 => Z80RegisterPair::HL,
        0x7A | 0x72 => Z80RegisterPair::SP,
        _ => return None,
    };
    Some((pair, is_subtract))
}
pub(super) fn ed_adc_sbc_hl_result(
    opcode: u8,
    lhs: u16,
    rhs: u16,
    previous_flags: u8,
) -> Option<(u16, u8)> {
    let (_, is_subtract) = ed_adc_sbc_hl_operation(opcode)?;
    let carry_in = u32::from(previous_flags & 0x01 != 0);
    let rhs_u32 = u32::from(rhs);
    let (result, half, overflow, carry) = if is_subtract {
        let subtrahend = rhs_u32 + carry_in;
        let result = u32::from(lhs).wrapping_sub(subtrahend) as u16;
        let half_borrow = u32::from(lhs & 0x0FFF) < u32::from(rhs & 0x0FFF) + carry_in;
        let overflow = ((lhs ^ rhs) & (lhs ^ result) & 0x8000) != 0;
        (result, half_borrow, overflow, u32::from(lhs) < subtrahend)
    } else {
        let sum = u32::from(lhs) + rhs_u32 + carry_in;
        let result = sum as u16;
        let half_carry = u32::from(lhs & 0x0FFF) + u32::from(rhs & 0x0FFF) + carry_in > 0x0FFF;
        let overflow = (!(lhs ^ rhs) & (lhs ^ result) & 0x8000) != 0;
        (result, half_carry, overflow, sum > 0xFFFF)
    };
    // F3/F5 are not specified by the cited source; preserve them as UNKNOWN.
    let mut flags = previous_flags & 0x28;
    if result & 0x8000 != 0 {
        flags |= 0x80;
    }
    if result == 0 {
        flags |= 0x40;
    }
    if half {
        flags |= 0x10;
    }
    if overflow {
        flags |= 0x04;
    }
    if is_subtract {
        flags |= 0x02;
    }
    if carry {
        flags |= 0x01;
    }
    Some((result, flags))
}
