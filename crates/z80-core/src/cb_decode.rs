//! Pure opcode-field decoding and ALU helpers for CB and indexed-CB operations.
//!
//! Cycle sequencing and bus effects remain owned by the Z80 execution state machine.

use crate::Z80Register8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CbRotateShiftOperation {
    Rlc,
    Rrc,
    Rl,
    Rr,
    Sla,
    Sra,
    Sll,
    Srl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CbBitResSetOperation {
    Bit(u8),
    Reset(u8),
    Set(u8),
}

/// CB-2: BIT/RES/SET register operands only. HL-indirect forms remain unsupported.
pub(super) fn cb_bit_res_set_kind(subopcode: u8) -> Option<CbBitResSetOperation> {
    let bit = (subopcode >> 3) & 0x07;
    match subopcode >> 6 {
        1 => Some(CbBitResSetOperation::Bit(bit)),
        2 => Some(CbBitResSetOperation::Reset(bit)),
        3 => Some(CbBitResSetOperation::Set(bit)),
        _ => None,
    }
}

pub(super) fn cb_bit_res_set_operation(
    subopcode: u8,
) -> Option<(CbBitResSetOperation, Z80Register8)> {
    let operation = cb_bit_res_set_kind(subopcode)?;
    let register = Z80Register8::from_opcode_field(subopcode & 0x07)?;
    Some((operation, register))
}

pub(super) fn apply_cb_bit_res_set(
    operation: CbBitResSetOperation,
    value: u8,
    previous_flags: u8,
) -> (u8, u8) {
    match operation {
        CbBitResSetOperation::Bit(bit) => {
            let set = value & (1 << bit) != 0;
            // Z/H/N/C are documented. S, P/V, F3 and F5 are UNKNOWN
            // in UM008011-0816 and are preserved rather than guessed.
            let mut flags = (previous_flags & 0xAD) | 0x10;
            if !set {
                flags |= 0x40;
            }
            (value, flags)
        }
        CbBitResSetOperation::Reset(bit) => (value & !(1 << bit), previous_flags),
        CbBitResSetOperation::Set(bit) => (value | (1 << bit), previous_flags),
    }
}

pub(super) fn cb_rotate_shift_kind(subopcode: u8) -> Option<CbRotateShiftOperation> {
    match subopcode & 0xF8 {
        0x00 => Some(CbRotateShiftOperation::Rlc),
        0x08 => Some(CbRotateShiftOperation::Rrc),
        0x10 => Some(CbRotateShiftOperation::Rl),
        0x18 => Some(CbRotateShiftOperation::Rr),
        0x20 => Some(CbRotateShiftOperation::Sla),
        0x28 => Some(CbRotateShiftOperation::Sra),
        0x30 => Some(CbRotateShiftOperation::Sll),
        0x38 => Some(CbRotateShiftOperation::Srl),
        _ => None,
    }
}

/// CB-1: documented rotate/shift operations plus V1-observed SLL in registers.
/// Field 6 ((HL)) is decoded separately by the memory-cycle sequencer.
pub(super) fn cb_rotate_shift_operation(
    subopcode: u8,
) -> Option<(CbRotateShiftOperation, Z80Register8)> {
    let operation = cb_rotate_shift_kind(subopcode)?;
    let register = Z80Register8::from_opcode_field(subopcode & 0x07)?;
    Some((operation, register))
}

pub(super) fn cb_parity_even(value: u8) -> bool {
    // PV = 1 when the result has even parity (ZiLOG rotate/shift flags).
    let folded = value ^ (value >> 4);
    let folded = folded ^ (folded >> 2);
    let folded = folded ^ (folded >> 1);
    folded & 1 == 0
}

pub(super) fn apply_cb_rotate_shift(
    operation: CbRotateShiftOperation,
    value: u8,
    carry_in: u8,
) -> (u8, u8) {
    let carry_in = carry_in & 0x01;
    match operation {
        CbRotateShiftOperation::Rlc => (value.rotate_left(1), value >> 7),
        CbRotateShiftOperation::Rrc => (value.rotate_right(1), value & 0x01),
        CbRotateShiftOperation::Rl => (((value << 1) | carry_in), value >> 7),
        CbRotateShiftOperation::Rr => (((value >> 1) | (carry_in << 7)), value & 0x01),
        CbRotateShiftOperation::Sla => ((value << 1), value >> 7),
        CbRotateShiftOperation::Sra => (((value >> 1) | (value & 0x80)), value & 0x01),
        CbRotateShiftOperation::Sll => (((value << 1) | 0x01), value >> 7),
        CbRotateShiftOperation::Srl => ((value >> 1), value & 0x01),
    }
}

pub(super) fn cb_rotate_shift_flags(result: u8, carry_out: u8, previous_flags: u8) -> u8 {
    let mut flags = previous_flags & 0x28;
    if result & 0x80 != 0 {
        flags |= 0x80;
    }
    if result == 0 {
        flags |= 0x40;
    }
    if cb_parity_even(result) {
        flags |= 0x04;
    }
    flags | (carry_out & 0x01)
}

pub(super) fn cb_memory_result_and_flags(
    subopcode: u8,
    value: u8,
    previous_flags: u8,
) -> Option<(u8, u8)> {
    match subopcode >> 6 {
        0 => {
            let operation = cb_rotate_shift_kind(subopcode)?;
            let (result, carry_out) =
                apply_cb_rotate_shift(operation, value, previous_flags & 0x01);
            Some((
                result,
                cb_rotate_shift_flags(result, carry_out, previous_flags),
            ))
        }
        2 | 3 => {
            let operation = cb_bit_res_set_kind(subopcode)?;
            Some(apply_cb_bit_res_set(operation, value, previous_flags))
        }
        _ => None,
    }
}

pub(super) fn indexed_cb_result_and_flags(
    subopcode: u8,
    value: u8,
    previous_flags: u8,
) -> Option<(u8, u8, bool)> {
    match subopcode >> 6 {
        0 | 2 | 3 => {
            let (result, flags) = cb_memory_result_and_flags(subopcode, value, previous_flags)?;
            Some((result, flags, true))
        }
        1 => {
            let (result, flags) = apply_cb_bit_res_set(
                CbBitResSetOperation::Bit((subopcode >> 3) & 0x07),
                value,
                previous_flags,
            );
            Some((result, flags, false))
        }
        _ => None,
    }
}

pub(super) fn indexed_cb_destination(subopcode: u8) -> Option<Z80Register8> {
    if subopcode >> 6 == 1 {
        return None;
    }
    Z80Register8::from_opcode_field(subopcode & 0x07)
}
