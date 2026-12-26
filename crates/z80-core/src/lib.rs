#![forbid(unsafe_code)]

//! Minimal temporal Z80 participant for SUN V2.
//!
//! The CPU never advances machine time. CHRONOS grants local T-states and the
//! bus adapter supplies typed WAIT observations and sampled bus values at declared edges.

mod alu8;
mod architectural_state;
mod index_prefix;

pub use architectural_state::{
    Z80_SNAPSHOT_VERSION, Z80AlternateRegisters, Z80ArchitecturalState, Z80InterruptLines,
    Z80InterruptMode,
};

use alu8::{Alu8Operation, apply_accumulator, decimal_adjust, decrement, increment};
use index_prefix::{IndexOpcodeClass, classify_index_opcode};
use sun_bus_core::{
    BusBoundary, BusSample, CommitReceipt, TransactionKey, WaitBoundary, WaitObservation,
    WaitSource,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80Register8 {
    A,
    B,
    C,
    D,
    E,
    H,
    L,
}

impl Z80Register8 {
    const fn from_opcode_field(field: u8) -> Option<Self> {
        match field {
            0 => Some(Self::B),
            1 => Some(Self::C),
            2 => Some(Self::D),
            3 => Some(Self::E),
            4 => Some(Self::H),
            5 => Some(Self::L),
            6 => None,
            7 => Some(Self::A),
            _ => None,
        }
    }

    const fn immediate_load_opcode(self) -> u8 {
        match self {
            Self::B => 0x06,
            Self::C => 0x0E,
            Self::D => 0x16,
            Self::E => 0x1E,
            Self::H => 0x26,
            Self::L => 0x2E,
            Self::A => 0x3E,
        }
    }

    const fn indirect_hl_load_opcode(self) -> u8 {
        match self {
            Self::B => 0x46,
            Self::C => 0x4E,
            Self::D => 0x56,
            Self::E => 0x5E,
            Self::H => 0x66,
            Self::L => 0x6E,
            Self::A => 0x7E,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80RegisterPair {
    BC,
    DE,
    HL,
    SP,
}

impl Z80RegisterPair {
    const fn immediate_load_opcode(self) -> u8 {
        match self {
            Self::BC => 0x01,
            Self::DE => 0x11,
            Self::HL => 0x21,
            Self::SP => 0x31,
        }
    }
}

/// Word register pairs supported by absolute 16-bit load/store instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80AbsoluteRegisterPair {
    BC,
    DE,
    HL,
    SP,
    IX,
    IY,
}

/// Register pairs accepted by the base Z80 PUSH/POP instructions.
/// AF is intentionally separate from Z80RegisterPair because F is stored
/// in Z80ArchitecturalState rather than Z80Registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80StackRegisterPair {
    BC,
    DE,
    HL,
    AF,
    IX,
    IY,
}

impl Z80StackRegisterPair {
    const fn push_opcode(self) -> u8 {
        match self {
            Self::BC => 0xC5,
            Self::DE => 0xD5,
            Self::HL | Self::IX | Self::IY => 0xE5,
            Self::AF => 0xF5,
        }
    }

    const fn pop_opcode(self) -> u8 {
        match self {
            Self::BC => 0xC1,
            Self::DE => 0xD1,
            Self::HL | Self::IX | Self::IY => 0xE1,
            Self::AF => 0xF1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CbRotateShiftOperation {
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
enum CbBitResSetOperation {
    Bit(u8),
    Reset(u8),
    Set(u8),
}

/// CB-2: BIT/RES/SET register operands only. HL-indirect forms remain unsupported.
fn cb_bit_res_set_kind(subopcode: u8) -> Option<CbBitResSetOperation> {
    let bit = (subopcode >> 3) & 0x07;
    match subopcode >> 6 {
        1 => Some(CbBitResSetOperation::Bit(bit)),
        2 => Some(CbBitResSetOperation::Reset(bit)),
        3 => Some(CbBitResSetOperation::Set(bit)),
        _ => None,
    }
}

fn cb_bit_res_set_operation(subopcode: u8) -> Option<(CbBitResSetOperation, Z80Register8)> {
    let operation = cb_bit_res_set_kind(subopcode)?;
    let register = Z80Register8::from_opcode_field(subopcode & 0x07)?;
    Some((operation, register))
}

fn apply_cb_bit_res_set(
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

fn cb_rotate_shift_kind(subopcode: u8) -> Option<CbRotateShiftOperation> {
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
fn cb_rotate_shift_operation(subopcode: u8) -> Option<(CbRotateShiftOperation, Z80Register8)> {
    let operation = cb_rotate_shift_kind(subopcode)?;
    let register = Z80Register8::from_opcode_field(subopcode & 0x07)?;
    Some((operation, register))
}

fn cb_parity_even(value: u8) -> bool {
    // PV = 1 when the result has even parity (ZiLOG rotate/shift flags).
    let folded = value ^ (value >> 4);
    let folded = folded ^ (folded >> 2);
    let folded = folded ^ (folded >> 1);
    folded & 1 == 0
}

fn ed_in_flags(value: u8, previous_flags: u8) -> u8 {
    // S/Z/PV/H/N and C are defined by ZiLOG. F3/F5 copied from the input
    // byte are retained as a V1 OBSERVATION, not promoted to a silicon FACT.
    let mut flags = (previous_flags & 0x01) | (value & 0xA8);
    if value == 0 {
        flags |= 0x40;
    }
    if cb_parity_even(value) {
        flags |= 0x04;
    }
    flags
}

fn apply_cb_rotate_shift(operation: CbRotateShiftOperation, value: u8, carry_in: u8) -> (u8, u8) {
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

fn cb_rotate_shift_flags(result: u8, carry_out: u8, previous_flags: u8) -> u8 {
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

fn cb_memory_result_and_flags(subopcode: u8, value: u8, previous_flags: u8) -> Option<(u8, u8)> {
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

fn push_stack_pair_opcode(opcode: u8) -> Option<Z80StackRegisterPair> {
    match opcode {
        0xC5 => Some(Z80StackRegisterPair::BC),
        0xD5 => Some(Z80StackRegisterPair::DE),
        0xE5 => Some(Z80StackRegisterPair::HL),
        0xF5 => Some(Z80StackRegisterPair::AF),
        _ => None,
    }
}

fn pop_stack_pair_opcode(opcode: u8) -> Option<Z80StackRegisterPair> {
    match opcode {
        0xC1 => Some(Z80StackRegisterPair::BC),
        0xD1 => Some(Z80StackRegisterPair::DE),
        0xE1 => Some(Z80StackRegisterPair::HL),
        0xF1 => Some(Z80StackRegisterPair::AF),
        _ => None,
    }
}

fn read_absolute_register_pair(
    registers: &Z80Registers,
    architectural_state: &Z80ArchitecturalState,
    pair: Z80AbsoluteRegisterPair,
) -> u16 {
    match pair {
        Z80AbsoluteRegisterPair::BC => registers.bc,
        Z80AbsoluteRegisterPair::DE => registers.de,
        Z80AbsoluteRegisterPair::HL => registers.hl,
        Z80AbsoluteRegisterPair::SP => registers.sp,
        Z80AbsoluteRegisterPair::IX => architectural_state.ix,
        Z80AbsoluteRegisterPair::IY => architectural_state.iy,
    }
}

fn write_absolute_register_pair(
    registers: &mut Z80Registers,
    architectural_state: &mut Z80ArchitecturalState,
    pair: Z80AbsoluteRegisterPair,
    value: u16,
) {
    match pair {
        Z80AbsoluteRegisterPair::BC => registers.bc = value,
        Z80AbsoluteRegisterPair::DE => registers.de = value,
        Z80AbsoluteRegisterPair::HL => registers.hl = value,
        Z80AbsoluteRegisterPair::SP => registers.sp = value,
        Z80AbsoluteRegisterPair::IX => architectural_state.ix = value,
        Z80AbsoluteRegisterPair::IY => architectural_state.iy = value,
    }
}

fn ed_absolute_pair_transfer(
    opcode: u8,
) -> Option<(Z80AbsoluteRegisterPair, AbsolutePairDirection)> {
    let direction = match opcode & 0xCF {
        0x43 => AbsolutePairDirection::Store,
        0x4B => AbsolutePairDirection::Load,
        _ => return None,
    };
    let pair = match (opcode >> 4) & 0x03 {
        0 => Z80AbsoluteRegisterPair::BC,
        1 => Z80AbsoluteRegisterPair::DE,
        2 => Z80AbsoluteRegisterPair::HL,
        3 => Z80AbsoluteRegisterPair::SP,
        _ => unreachable!("two-bit register pair"),
    };
    Some((pair, direction))
}

fn index_absolute_pair_transfer(
    prefix: M1Prefix,
    opcode: u8,
) -> Option<(Z80AbsoluteRegisterPair, AbsolutePairDirection)> {
    let direction = match opcode {
        0x22 => AbsolutePairDirection::Store,
        0x2A => AbsolutePairDirection::Load,
        _ => return None,
    };
    let pair = match prefix {
        M1Prefix::IndexIx => Z80AbsoluteRegisterPair::IX,
        M1Prefix::IndexIy => Z80AbsoluteRegisterPair::IY,
        M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => return None,
    };
    Some((pair, direction))
}

fn absolute_pair_transfer_valid(transfer: AbsolutePairTransfer) -> bool {
    match transfer.prefix {
        M1Prefix::Ed => {
            ed_absolute_pair_transfer(transfer.opcode) == Some((transfer.pair, transfer.direction))
        }
        M1Prefix::IndexIx | M1Prefix::IndexIy => {
            index_absolute_pair_transfer(transfer.prefix, transfer.opcode)
                == Some((transfer.pair, transfer.direction))
        }
        M1Prefix::Base | M1Prefix::Cb => false,
    }
}

fn indexed_memory_load_register(opcode: u8) -> Option<Z80Register8> {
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

fn indexed_memory_store_register(opcode: u8) -> Option<Z80Register8> {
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

fn is_indexed_memory_e4a_opcode(opcode: u8) -> bool {
    opcode == 0x36
        || indexed_memory_load_register(opcode).is_some()
        || indexed_memory_store_register(opcode).is_some()
}

fn is_indexed_memory_alu_e4b_opcode(opcode: u8) -> bool {
    alu8_indirect_hl_operation(opcode).is_some()
}

fn is_indexed_memory_inc_dec_e4c_opcode(opcode: u8) -> bool {
    matches!(opcode, 0x34 | 0x35)
}

fn indexed_cb_result_and_flags(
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

fn indexed_cb_destination(subopcode: u8) -> Option<Z80Register8> {
    if subopcode >> 6 == 1 {
        return None;
    }
    Z80Register8::from_opcode_field(subopcode & 0x07)
}

fn indexed_cb_internal_context(state: InternalTStateState) -> Option<IndexedMemoryContext> {
    let prefix = state.index_target?;
    if !matches!(prefix, M1Prefix::IndexIx | M1Prefix::IndexIy) {
        return None;
    }
    let displacement_transaction_id = state.transaction_id.checked_sub(1)?;
    Some(IndexedMemoryContext {
        opcode: 0xCB,
        prefix,
        pc_after_opcode: state.instruction_address,
        index_base: state.original_value,
        effective_address: state.result,
        previous_flags: state.previous_flags,
        refresh_after_m1: state.refresh_after_m1,
        m1_transaction_id: displacement_transaction_id.checked_sub(1)?,
        displacement_transaction_id,
    })
}

fn indexed_cb_internal_state_valid(
    state: InternalTStateState,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let Some(context) = indexed_cb_internal_context(state) else {
        return false;
    };
    let displacement = context.effective_address.wrapping_sub(context.index_base) as i16;
    matches!(
        state.phase,
        InternalTStatePhase::T12 | InternalTStatePhase::T13
    ) && indexed_memory_context_valid(context, registers, architectural_state)
        && state.register_pair == Z80RegisterPair::HL
        && state.source_is_index
        && state.original_value == context.index_base
        && state.source_value == Some(displacement as u16)
        && (-128..=127).contains(&displacement)
        && state.result == context.effective_address
        && state.result_flags == state.previous_flags
        && registers.pc == context.pc_after_opcode.wrapping_add(2)
        && registers.r == context.refresh_after_m1
        && architectural_state.f == context.previous_flags
        && architectural_state.wz == Some(context.effective_address)
        && state.transaction_id.checked_add(1) == Some(next_transaction_id)
}

fn indexed_memory_context_valid(
    context: IndexedMemoryContext,
    _registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
) -> bool {
    let index_matches = match context.prefix {
        M1Prefix::IndexIx => architectural_state.ix == context.index_base,
        M1Prefix::IndexIy => architectural_state.iy == context.index_base,
        _ => false,
    };
    (is_indexed_memory_e4a_opcode(context.opcode)
        || is_indexed_memory_alu_e4b_opcode(context.opcode)
        || is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
        || context.opcode == 0xCB)
        && index_matches
        && context.m1_transaction_id.checked_add(1) == Some(context.displacement_transaction_id)
}

fn indexed_memory_context_from_internal(
    state: InternalTStateState,
) -> Option<IndexedMemoryContext> {
    let displacement_transaction_id = if state.opcode == 0x36 {
        state.transaction_id.checked_sub(1)?
    } else {
        state.transaction_id
    };
    Some(IndexedMemoryContext {
        opcode: state.opcode,
        prefix: state.index_target?,
        pc_after_opcode: state.instruction_address,
        index_base: state.original_value,
        effective_address: state.result,
        previous_flags: state.previous_flags,
        refresh_after_m1: state.refresh_after_m1,
        m1_transaction_id: displacement_transaction_id.checked_sub(1)?,
        displacement_transaction_id,
    })
}

fn indexed_memory_internal_state_valid(
    state: InternalTStateState,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let Some(context) = indexed_memory_context_from_internal(state) else {
        return false;
    };
    let immediate = context.opcode == 0x36;
    let indexed_alu = is_indexed_memory_alu_e4b_opcode(context.opcode);
    let phase_valid = if immediate {
        matches!(
            state.phase,
            InternalTStatePhase::T15 | InternalTStatePhase::T16
        ) && state
            .source_value
            .is_some_and(|value| value <= u8::MAX as u16)
    } else if indexed_alu {
        matches!(
            state.phase,
            InternalTStatePhase::T12
                | InternalTStatePhase::T13
                | InternalTStatePhase::T14
                | InternalTStatePhase::T15
                | InternalTStatePhase::T16
        ) && state
            .source_value
            .is_some_and(|value| value <= u8::MAX as u16)
    } else {
        matches!(
            state.phase,
            InternalTStatePhase::T12
                | InternalTStatePhase::T13
                | InternalTStatePhase::T14
                | InternalTStatePhase::T15
                | InternalTStatePhase::T16
        ) && state.source_value.is_none()
    };
    indexed_memory_context_valid(context, registers, architectural_state)
        && state.register_pair == Z80RegisterPair::HL
        && state.source_is_index
        && state.original_value == context.index_base
        && state.result == context.effective_address
        && state.result_flags == state.previous_flags
        && registers.pc
            == context
                .pc_after_opcode
                .wrapping_add(if immediate { 2 } else { 1 })
        && registers.r == context.refresh_after_m1
        && architectural_state.f == context.previous_flags
        && architectural_state.wz == Some(context.effective_address)
        && state.transaction_id.checked_add(1) == Some(next_transaction_id)
        && (!indexed_alu || state.source_value == Some(u16::from(registers.a)))
        && phase_valid
}

fn stack_pair_prefix_matches(prefix: Option<M1Prefix>, pair: Z80StackRegisterPair) -> bool {
    match prefix {
        None => pair == Z80StackRegisterPair::HL,
        Some(M1Prefix::IndexIx) => pair == Z80StackRegisterPair::IX,
        Some(M1Prefix::IndexIy) => pair == Z80StackRegisterPair::IY,
        Some(M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb) => false,
    }
}

fn stack_pair_prefix_valid(
    prefix: Option<M1Prefix>,
    pair: Z80StackRegisterPair,
    opcode: u8,
    push: bool,
) -> bool {
    let expected_opcode = if push {
        pair.push_opcode()
    } else {
        pair.pop_opcode()
    };
    if opcode != expected_opcode {
        return false;
    }
    match prefix {
        None => !matches!(pair, Z80StackRegisterPair::IX | Z80StackRegisterPair::IY),
        Some(M1Prefix::IndexIx) => pair == Z80StackRegisterPair::IX,
        Some(M1Prefix::IndexIy) => pair == Z80StackRegisterPair::IY,
        Some(M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb) => false,
    }
}

fn read_stack_pair(
    registers: &Z80Registers,
    architectural_state: &Z80ArchitecturalState,
    pair: Z80StackRegisterPair,
) -> u16 {
    match pair {
        Z80StackRegisterPair::BC => registers.bc,
        Z80StackRegisterPair::DE => registers.de,
        Z80StackRegisterPair::HL => registers.hl,
        Z80StackRegisterPair::AF => u16::from_be_bytes([registers.a, architectural_state.f]),
        Z80StackRegisterPair::IX => architectural_state.ix,
        Z80StackRegisterPair::IY => architectural_state.iy,
    }
}

fn write_stack_pair(
    registers: &mut Z80Registers,
    architectural_state: &mut Z80ArchitecturalState,
    pair: Z80StackRegisterPair,
    value: u16,
) {
    let [high, low] = value.to_be_bytes();
    match pair {
        Z80StackRegisterPair::BC => registers.bc = value,
        Z80StackRegisterPair::DE => registers.de = value,
        Z80StackRegisterPair::HL => registers.hl = value,
        Z80StackRegisterPair::IX => architectural_state.ix = value,
        Z80StackRegisterPair::IY => architectural_state.iy = value,
        Z80StackRegisterPair::AF => {
            registers.a = high;
            architectural_state.f = low;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Z80Registers {
    pub pc: u16,
    pub a: u8,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    /// Stack pointer (SP), part of the architectural Z80 register state.
    pub sp: u16,
    pub i: u8,
    pub r: u8,
}

impl Z80Registers {
    fn read_register8(&self, register: Z80Register8) -> u8 {
        match register {
            Z80Register8::A => self.a,
            Z80Register8::B => (self.bc >> 8) as u8,
            Z80Register8::C => self.bc as u8,
            Z80Register8::D => (self.de >> 8) as u8,
            Z80Register8::E => self.de as u8,
            Z80Register8::H => (self.hl >> 8) as u8,
            Z80Register8::L => self.hl as u8,
        }
    }

    fn write_register8(&mut self, register: Z80Register8, value: u8) {
        match register {
            Z80Register8::A => self.a = value,
            Z80Register8::B => {
                self.bc = (u16::from(value) << 8) | (self.bc & 0x00FF);
            }
            Z80Register8::C => {
                self.bc = (self.bc & 0xFF00) | u16::from(value);
            }
            Z80Register8::D => {
                self.de = (u16::from(value) << 8) | (self.de & 0x00FF);
            }
            Z80Register8::E => {
                self.de = (self.de & 0xFF00) | u16::from(value);
            }
            Z80Register8::H => {
                self.hl = (u16::from(value) << 8) | (self.hl & 0x00FF);
            }
            Z80Register8::L => {
                self.hl = (self.hl & 0xFF00) | u16::from(value);
            }
        }
    }

    fn read_register_pair(&self, register: Z80RegisterPair) -> u16 {
        match register {
            Z80RegisterPair::BC => self.bc,
            Z80RegisterPair::DE => self.de,
            Z80RegisterPair::HL => self.hl,
            Z80RegisterPair::SP => self.sp,
        }
    }

    fn write_register_pair(&mut self, register: Z80RegisterPair, value: u16) {
        match register {
            Z80RegisterPair::BC => self.bc = value,
            Z80RegisterPair::DE => self.de = value,
            Z80RegisterPair::HL => self.hl = value,
            Z80RegisterPair::SP => self.sp = value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M1Phase {
    T1,
    T2,
    Wait,
    T3,
    T4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterruptAcknowledgePhase {
    T1, T2, Tw1, Tw2, TwExternal, T3, T4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InternalTStatePhase {
    /// First modeled internal T-state after the four-T M1 fetch.
    T5,
    /// Second modeled internal T-state.
    T6,
    /// Third modeled internal T-state in the eleven-T ADD HL,ss sequence.
    T7,
    /// Fourth modeled internal T-state in the eleven-T ADD HL,ss sequence.
    T8,
    /// Fifth modeled internal T-state in the eleven-T ADD HL,ss sequence.
    T9,
    /// Sixth modeled internal T-state in the eleven-T ADD HL,ss sequence.
    T10,
    /// Final modeled internal T-state in the eleven-T ADD HL,ss sequence.
    T11,
    /// Fifth CPU-local T-state in the twelve-T JR e / taken JR cc sequence.
    T12,
    /// Fifth CPU-local T-state in the thirteen-T taken DJNZ sequence.
    T13,
    /// T-state 14 in extended prefixed arithmetic and RRD/RLD internal sequencing.
    T14,
    /// T-state 15 in DD/FD ADD IX/IY,rr and RRD/RLD internal sequencing.
    T15,
    /// Second internal tail T-state after a block-transfer memory write.
    T16,
    /// First repeat-only internal T-state after a repeating block transfer.
    T17,
    /// Second repeat-only internal T-state after a repeating block transfer.
    T18,
    /// Third repeat-only internal T-state after a repeating block transfer.
    T19,
    /// Fourth repeat-only internal T-state after a repeating block transfer.
    T20,
    /// Fifth repeat-only internal T-state after a repeating block transfer.
    T21,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdBlockTransferInternalStage {
    WriteTail,
    RepeatInternal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdBlockCompareInternalStage {
    CompareTail,
    RepeatInternal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M1Purpose {
    /// Normal opcode fetch; the sampled byte participates in instruction decode.
    OpcodeFetch,
    /// Repeated HALT M1 fetch; the sampled byte is ignored and PC is not incremented.
    HaltFetch,
    /// NMI acknowledge read; the sampled byte is ignored and PC is not incremented.
    NmiAcknowledge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M1Prefix {
    Base,
    Ed,
    Cb,
    /// DD prefix selects IX for the next opcode fetch.
    IndexIx,
    /// FD prefix selects IY for the next opcode fetch.
    IndexIy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedMemoryContext {
    pub opcode: u8,
    pub prefix: M1Prefix,
    pub pc_after_opcode: u16,
    pub index_base: u16,
    pub effective_address: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
    pub m1_transaction_id: u64,
    pub displacement_transaction_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryReadPhase {
    T1,
    T2,
    Wait,
    T3,
    /// The fourth T-state in documented read M-cycles that complete after the T3 sample.
    T4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryReadPins {
    pub transaction_id: u64,
    pub phase: MemoryReadPhase,
    pub address: u16,
    pub m1_n: bool,
    pub mreq_n: bool,
    pub rd_n: bool,
    pub rfsh_n: bool,
    pub wait_sample: bool,
    pub data_sample: bool,
    /// True when this T-state closes the current memory-read transaction.
    pub transaction_complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryWritePhase {
    T1,
    T2,
    Wait,
    T3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdBlockIoContext {
    pub instruction_address: u16,
    pub opcode: u8,
    pub original_hl: u16,
    pub original_bc: u16,
    pub original_a: u8,
    pub previous_flags: u8,
    pub previous_q: Option<u8>,
    pub previous_wz: Option<u16>,
    pub second_m1_transaction_id: u64,
    pub refresh_after_m1: u8,
    pub port_address: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryWritePurpose {
    StoreAIndirectBc,
    StoreAIndirectDe,
    StoreAIndirectHl,
    StoreAAbsolute,
    StoreHlAbsoluteLow {
        address: u16,
        high_byte: u8,
    },
    StoreHlAbsoluteHigh {
        address: u16,
        low_byte: u8,
    },
    AbsolutePairStoreLow {
        transfer: AbsolutePairTransfer,
        address: u16,
        high_byte: u8,
    },
    AbsolutePairStoreHigh {
        transfer: AbsolutePairTransfer,
        address: u16,
        low_byte: u8,
    },
    ExSpHlLow {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_hl: u16,
        memory_word: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    ExSpHlHigh {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_hl: u16,
        memory_word: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    StoreRegisterIndirectHl(Z80Register8),
    IndexedStore {
        context: IndexedMemoryContext,
        value: u8,
        immediate: bool,
    },
    StoreImmediateIndirectHl,
    IncDecIndirectHl {
        is_increment: bool,
        original_data: u8,
        previous_flags: u8,
        flags: u8,
    },
    IndexedIncDec {
        context: IndexedMemoryContext,
        is_increment: bool,
        original_data: u8,
        previous_flags: u8,
        flags: u8,
    },
    IndexedCb {
        context: IndexedMemoryContext,
        subopcode: u8,
        sampled_value: u8,
        result: u8,
        flags: u8,
    },
    CallReturnHigh {
        opcode: u8,
        instruction_address: u16,
        original_sp: u16,
        return_pc: u16,
        target_low: u8,
        target_high: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    CallReturnLow {
        opcode: u8,
        instruction_address: u16,
        original_sp: u16,
        return_pc: u16,
        target_low: u8,
        target_high: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    RstReturnHigh {
        opcode: u8,
        instruction_address: u16,
        original_sp: u16,
        return_pc: u16,
        target_pc: u16,
        is_nmi: bool,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    RstReturnLow {
        opcode: u8,
        instruction_address: u16,
        original_sp: u16,
        return_pc: u16,
        target_pc: u16,
        is_nmi: bool,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    InterruptMode2ReturnHigh { context: InterruptMode2ServiceContext },
    InterruptMode2ReturnLow { context: InterruptMode2ServiceContext },
    PushHigh {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        pair_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    PushLow {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        pair_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    EdNibbleRotate {
        instruction_address: u16,
        opcode: u8,
        original_hl: u16,
        original_a: u8,
        previous_flags: u8,
        previous_q: Option<u8>,
        sampled_value: u8,
        result_a: u8,
        result_memory: u8,
        flags: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    EdBlockIoInput {
        context: EdBlockIoContext,
        value: u8,
    },
    EdBlockTransfer {
        instruction_address: u16,
        opcode: u8,
        original_hl: u16,
        original_de: u16,
        original_bc: u16,
        original_a: u8,
        previous_flags: u8,
        previous_q: Option<u8>,
        previous_wz: Option<u16>,
        sampled_value: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    CbMemory {
        instruction_address: u16,
        subopcode: u8,
        original_hl: u16,
        previous_flags: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
        sampled_value: u8,
        result: u8,
        flags: u8,
    },
}

impl MemoryWritePurpose {
    const fn opcode(self) -> u8 {
        match self {
            Self::StoreAIndirectBc => 0x02,
            Self::StoreAIndirectDe => 0x12,
            Self::StoreAIndirectHl => 0x77,
            Self::StoreAAbsolute => 0x32,
            Self::StoreHlAbsoluteLow { .. } | Self::StoreHlAbsoluteHigh { .. } => 0x22,
            Self::AbsolutePairStoreLow { transfer, .. }
            | Self::AbsolutePairStoreHigh { transfer, .. } => transfer.opcode,
            Self::ExSpHlLow { .. } | Self::ExSpHlHigh { .. } => 0xE3,
            Self::StoreRegisterIndirectHl(Z80Register8::B) => 0x70,
            Self::StoreRegisterIndirectHl(Z80Register8::C) => 0x71,
            Self::StoreRegisterIndirectHl(Z80Register8::D) => 0x72,
            Self::StoreRegisterIndirectHl(Z80Register8::E) => 0x73,
            Self::StoreRegisterIndirectHl(Z80Register8::H) => 0x74,
            Self::StoreRegisterIndirectHl(Z80Register8::L) => 0x75,
            Self::StoreRegisterIndirectHl(Z80Register8::A) => 0x77,
            Self::StoreImmediateIndirectHl => 0x36,
            Self::IncDecIndirectHl {
                is_increment: true, ..
            } => 0x34,
            Self::IncDecIndirectHl {
                is_increment: false,
                ..
            } => 0x35,
            Self::CallReturnHigh { opcode, .. } | Self::CallReturnLow { opcode, .. } => opcode,
            Self::RstReturnHigh { opcode, .. } | Self::RstReturnLow { opcode, .. } => opcode,
            Self::InterruptMode2ReturnHigh { .. } | Self::InterruptMode2ReturnLow { .. } => 0xFF,
            Self::PushHigh { pair, .. } | Self::PushLow { pair, .. } => pair.push_opcode(),
            Self::EdNibbleRotate { opcode, .. } | Self::EdBlockTransfer { opcode, .. } => opcode,
            Self::EdBlockIoInput { context, .. } => context.opcode,
            Self::CbMemory { subopcode, .. } => subopcode,
            Self::IndexedStore { context, .. } => context.opcode,
            Self::IndexedIncDec { context, .. } => context.opcode,
            Self::IndexedCb { subopcode, .. } => subopcode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryWritePins {
    pub transaction_id: u64,
    pub phase: MemoryWritePhase,
    pub address: u16,
    pub data: u8,
    pub m1_n: bool,
    pub mreq_n: bool,
    pub rd_n: bool,
    pub wr_n: bool,
    pub rfsh_n: bool,
    pub wait_sample: bool,
    pub commit_boundary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoCyclePhase {
    T1,
    T2,
    TwAutomatic,
    TwExternal,
    T3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoReadPins {
    pub transaction_id: u64,
    pub phase: IoCyclePhase,
    pub port_address: u16,
    pub iorq_n: bool,
    pub rd_n: bool,
    pub wait_sample: bool,
    pub data_sample: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoWritePins {
    pub transaction_id: u64,
    pub phase: IoCyclePhase,
    pub port_address: u16,
    pub data: u8,
    pub iorq_n: bool,
    pub wr_n: bool,
    pub wait_sample: bool,
    pub device_commit_pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M1Pins {
    pub transaction_id: u64,
    pub phase: M1Phase,
    pub address: u16,
    pub m1_n: bool,
    pub mreq_n: bool,
    pub rd_n: bool,
    pub rfsh_n: bool,
    pub wait_sample: bool,
    pub opcode_sample: bool,
}

/// T-state-granular INTACK output. The T3 action represents the vector SAMPLE
/// window before the documented near-T3 signal-release/refresh sub-edges; it
/// does not claim to expose those intra-T3 electrical transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptAcknowledgePins {
    pub transaction_id: u64,
    pub phase: InterruptAcknowledgePhase,
    /// PC remains on the address bus through the acknowledge SAMPLE window.
    pub address: u16,
    /// I:R refresh address metadata; not a separately granted bus sub-phase.
    pub refresh_address: u16,
    pub interrupt_mode: Z80InterruptMode,
    /// Active-low M1 state at the beginning of the granted T-state/sample window.
    pub m1_n: bool,
    /// Active-low IORQ state at the beginning of the granted T-state/sample window.
    pub iorq_n: bool,
    /// MREQ is asserted for the final T4 refresh tail.
    pub mreq_n: bool,
    pub rd_n: bool,
    pub wr_n: bool,
    /// RFSH is asserted for the final T4 refresh tail.
    pub rfsh_n: bool,
    pub wait_sample: bool,
    /// True only when a mode-specific vector byte must be sampled at T3.
    pub vector_sample: bool,
    /// CPU-local R update/refresh metadata is committed at T4 completion.
    pub refresh_on_completion: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80Action {
    M1(M1Pins),
    InterruptAcknowledge(InterruptAcknowledgePins),
    InterruptAcknowledgeComplete {
        transaction_id: u64,
        interrupt_mode: Z80InterruptMode,
        vector: Option<u8>,
    },
    MemoryRead(MemoryReadPins),
    MemoryWrite(MemoryWritePins),
    IoRead(IoReadPins),
    IoWrite(IoWritePins),
    /// A CPU-local T-state with no external bus transaction or sampled pins.
    InternalTState {
        opcode: u8,
        phase: InternalTStatePhase,
    },
    /// CPU-local fifth T-state in the Z80 non-maskable interrupt response.
    NmiInternalTState {
        phase: InternalTStatePhase,
    },
    InstructionBoundary {
        opcode: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Z80TStateInput {
    /// Required only at T2 and each Tw; issued by the bus transaction ledger.
    pub wait_observation: Option<WaitObservation>,
    /// Required only at the end of M1 T3, with the active transaction identity.
    pub opcode_sample: Option<BusSample>,
    /// Required only at the end of a standard memory-read T3.
    pub memory_sample: Option<BusSample>,
    /// Required at WR deactivation for a memory-write M-cycle.
    pub memory_commit: Option<CommitReceipt>,
    /// Required at the T3 sample boundary for an I/O-read M-cycle.
    pub io_sample: Option<BusSample>,
    /// Required at the device-specific commit boundary for an I/O-write M-cycle.
    pub io_commit: Option<CommitReceipt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80Error {
    InstructionAlreadyActive,
    NoInstructionActive,
    InstructionBoundaryPending,
    NoInstructionBoundary,
    /// INT was accepted, but the IM0/IM2 service dispatch is not part of this stage.
    InterruptServicePending,
    MissingInterruptVectorSample,
    InvalidInterruptVectorSample,
    RequestIdExhausted,
    UnexpectedInput,
    MissingWaitObservation,
    InvalidWaitObservation,
    InvalidBusSample,
    WrongTransactionKey {
        expected: TransactionKey,
        received: TransactionKey,
    },
    MissingOpcodeSample,
    MissingMemorySample,
    MissingMemoryCommit,
    InvalidMemoryCommit,
    MissingIoSample,
    MissingIoCommit,
    InvalidIoCommit,
    UnsupportedOpcode {
        opcode: u8,
        address: u16,
    },
    InvalidSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoPortDirection {
    InputAccumulator,
    OutputAccumulator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdIoAliasContext {
    pub instruction_address: u16,
    pub second_m1_transaction_id: u64,
    pub refresh_after_m1: u8,
    pub previous_flags: u8,
    pub previous_q: Option<u8>,
    pub previous_q_previous: Option<u8>,
    pub previous_wz: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoReadSource {
    ImmediateAccumulator,
    Register(Z80Register8),
    EdDiscard(EdIoAliasContext),
    EdBlockIoInput(EdBlockIoContext),
}

impl IoReadSource {
    const fn instruction_opcode(self) -> u8 {
        match self {
            Self::ImmediateAccumulator => 0xDB,
            Self::Register(Z80Register8::B) => 0x40,
            Self::Register(Z80Register8::C) => 0x48,
            Self::Register(Z80Register8::D) => 0x50,
            Self::Register(Z80Register8::E) => 0x58,
            Self::Register(Z80Register8::H) => 0x60,
            Self::Register(Z80Register8::L) => 0x68,
            Self::Register(Z80Register8::A) => 0x78,
            Self::EdDiscard(_) => 0x70,
            Self::EdBlockIoInput(context) => context.opcode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdLoadSpecialRegisterTarget {
    I,
    R,
    AccumulatorFromI,
    AccumulatorFromR,
}

fn ed_load_special_register_target(opcode: u8) -> Option<EdLoadSpecialRegisterTarget> {
    match opcode {
        0x47 => Some(EdLoadSpecialRegisterTarget::I),
        0x4F => Some(EdLoadSpecialRegisterTarget::R),
        0x57 => Some(EdLoadSpecialRegisterTarget::AccumulatorFromI),
        0x5F => Some(EdLoadSpecialRegisterTarget::AccumulatorFromR),
        _ => None,
    }
}

/// Return the RRD/RLD result and flags. Documented flags follow ZiLOG; F3/F5
/// are retained as an explicit V1 compatibility observation.
fn ed_nibble_rotate_result(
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

fn ed_nibble_rotate_phase(remaining_tstates: u8) -> Option<InternalTStatePhase> {
    match remaining_tstates {
        4 => Some(InternalTStatePhase::T12),
        3 => Some(InternalTStatePhase::T13),
        2 => Some(InternalTStatePhase::T14),
        1 => Some(InternalTStatePhase::T15),
        _ => None,
    }
}

/// Inputs captured at ED block-transfer admission and memory-read completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockTransferOperands {
    opcode: u8,
    instruction_address: u16,
    original_hl: u16,
    original_de: u16,
    original_bc: u16,
    accumulator: u8,
    value: u8,
    previous_flags: u8,
    previous_wz: Option<u16>,
}

/// Compute the V1-observed block-transfer register, flag, repeat and WZ result.
/// ZiLOG remains authoritative for documented transfer semantics and nominal timing.
fn ed_block_transfer_result(
    operands: EdBlockTransferOperands,
) -> Option<(u16, u16, u16, u8, bool, Option<u16>)> {
    let direction = match operands.opcode {
        0xA0 | 0xB0 => 1_i16,
        0xA8 | 0xB8 => -1_i16,
        _ => return None,
    };
    let next_hl = operands.original_hl.wrapping_add_signed(direction);
    let next_de = operands.original_de.wrapping_add_signed(direction);
    let next_bc = operands.original_bc.wrapping_sub(1);
    let repeat = matches!(operands.opcode, 0xB0 | 0xB8) && next_bc != 0;
    let sum = operands.accumulator.wrapping_add(operands.value);
    let mut flags = operands.previous_flags & 0xC1;
    if next_bc != 0 {
        flags |= 0x04;
    }
    // OBSERVATION: V1 maps undocumented F3/F5 from A + transferred byte.
    flags |= sum & 0x08;
    flags |= (sum & 0x02) << 4;
    let result_wz = if repeat {
        // OBSERVATION: V1 rewinds PC and exposes PC+1 through WZ on repeat.
        let repeated_pc = operands.instruction_address;
        flags = (flags & !0x28) | (((repeated_pc >> 8) as u8) & 0x28);
        Some(repeated_pc.wrapping_add(1))
    } else {
        operands.previous_wz
    };
    Some((next_hl, next_de, next_bc, flags, repeat, result_wz))
}

/// Inputs captured at ED block-compare admission and memory-read completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockCompareOperands {
    opcode: u8,
    instruction_address: u16,
    original_hl: u16,
    original_bc: u16,
    accumulator: u8,
    value: u8,
    previous_flags: u8,
    previous_wz: Option<u16>,
}

/// Compute ED block-I/O register and flag state from the V1 behavioral oracle.
/// Direction/count behavior follows ZiLOG; undocumented flags and MEMPTR are OBSERVATION.
fn ed_block_io_direction(opcode: u8) -> Option<i16> {
    match opcode {
        0xA2 | 0xA3 | 0xB2 | 0xB3 => Some(1),
        0xAA | 0xAB | 0xBA | 0xBB => Some(-1),
        _ => None,
    }
}

fn ed_block_io_is_input(opcode: u8) -> bool {
    matches!(opcode, 0xA2 | 0xAA | 0xB2 | 0xBA)
}

fn ed_block_io_is_repeat(opcode: u8) -> bool {
    matches!(opcode, 0xB2 | 0xBA | 0xB3 | 0xBB)
}

fn ed_block_io_repeat_phase(remaining_tstates: u8) -> Option<InternalTStatePhase> {
    match remaining_tstates {
        5 => Some(InternalTStatePhase::T17),
        4 => Some(InternalTStatePhase::T18),
        3 => Some(InternalTStatePhase::T19),
        2 => Some(InternalTStatePhase::T20),
        1 => Some(InternalTStatePhase::T21),
        _ => None,
    }
}

fn ed_block_io_context_valid(context: EdBlockIoContext, next_transaction_id: u64) -> bool {
    if ed_block_io_direction(context.opcode).is_none() {
        return false;
    }
    let input = ed_block_io_is_input(context.opcode);
    let next_b = ((context.original_bc >> 8) as u8).wrapping_sub(1);
    let expected_port = if input {
        context.original_bc
    } else {
        (u16::from(next_b) << 8) | (context.original_bc & 0x00FF)
    };
    context.port_address == expected_port
        && context.second_m1_transaction_id.checked_add(3) == Some(next_transaction_id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockIoResult {
    next_hl: u16,
    next_bc: u16,
    flags: u8,
    repeat: bool,
    wz: u16,
}

fn ed_block_io_result(context: EdBlockIoContext, value: u8) -> Option<EdBlockIoResult> {
    let direction = ed_block_io_direction(context.opcode)?;
    let input = ed_block_io_is_input(context.opcode);
    let next_b = ((context.original_bc >> 8) as u8).wrapping_sub(1);
    let next_bc = (u16::from(next_b) << 8) | (context.original_bc & 0x00FF);
    let next_hl = context.original_hl.wrapping_add_signed(direction);
    let low_term = if input {
        (context.original_bc as u8).wrapping_add_signed(direction as i8)
    } else {
        next_hl as u8
    };
    let sum = u16::from(value) + u16::from(low_term);
    let mut flags = next_b & 0xA8;
    if next_b == 0 {
        flags |= 0x40;
    }
    if value & 0x80 != 0 {
        flags |= 0x02;
    }
    if sum > 0xFF {
        flags |= 0x11;
    }
    let parity_arg = (sum as u8 & 0x07) ^ next_b;
    if parity_arg.count_ones().is_multiple_of(2) {
        flags |= 0x04;
    }

    let repeat = ed_block_io_is_repeat(context.opcode) && next_b != 0;
    let wz = if repeat {
        flags = (flags & !0x28) | (((context.instruction_address >> 8) as u8) & 0x28);
        let carry = flags & 0x01 != 0;
        let parity_value = if carry {
            if value & 0x80 != 0 {
                next_b.wrapping_sub(1) & 0x07
            } else {
                next_b.wrapping_add(1) & 0x07
            }
        } else {
            next_b & 0x07
        };
        let parity = parity_value.count_ones().is_multiple_of(2);
        if (flags & 0x04 != 0) ^ parity ^ true {
            flags |= 0x04;
        } else {
            flags &= !0x04;
        }
        if carry {
            let half = if value & 0x80 != 0 {
                next_b & 0x0F == 0
            } else {
                next_b & 0x0F == 0x0F
            };
            if half {
                flags |= 0x10;
            } else {
                flags &= !0x10;
            }
        }
        context.instruction_address.wrapping_add(1)
    } else {
        context.port_address.wrapping_add_signed(direction)
    };
    Some(EdBlockIoResult {
        next_hl,
        next_bc,
        flags,
        repeat,
        wz,
    })
}

fn ed_block_io_initial_state_valid(
    state: EdBlockIoInitialInternalSnapshot,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let context = state.context;
    ed_block_io_context_valid(context, next_transaction_id)
        && state.transaction_id == context.second_m1_transaction_id
        && registers.pc == context.instruction_address.wrapping_add(2)
        && registers.hl == context.original_hl
        && registers.bc == context.original_bc
        && registers.a == context.original_a
        && registers.r == context.refresh_after_m1
        && !architectural_state.halted
        && architectural_state.f == context.previous_flags
        && architectural_state.q == Some(0)
        && architectural_state.q_previous == context.previous_q
        && architectural_state.wz == context.previous_wz
}

fn ed_block_io_repeat_state_valid(
    state: EdBlockIoRepeatInternalSnapshot,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let Some(expected) = ed_block_io_result(state.context, state.value) else {
        return false;
    };
    ed_block_io_context_valid(state.context, next_transaction_id)
        && state.transaction_id == state.context.second_m1_transaction_id
        && expected.repeat
        && state.next_hl == expected.next_hl
        && state.next_bc == expected.next_bc
        && state.result_flags == expected.flags
        && state.result_wz == expected.wz
        && (1..=5).contains(&state.remaining_tstates)
        && registers.pc == state.context.instruction_address
        && registers.hl == state.next_hl
        && registers.bc == state.next_bc
        && registers.a == state.context.original_a
        && registers.r == state.context.refresh_after_m1
        && !architectural_state.halted
        && architectural_state.f == state.result_flags
        && architectural_state.q == Some(state.result_flags)
        && architectural_state.q_previous == state.context.previous_q
        && architectural_state.wz == Some(state.result_wz)
}

fn ed_block_compare_result(
    operands: EdBlockCompareOperands,
) -> Option<(u16, u16, u8, bool, Option<u16>)> {
    let direction = match operands.opcode {
        0xA1 | 0xB1 => 1_i16,
        0xA9 | 0xB9 => -1_i16,
        _ => return None,
    };
    let next_hl = operands.original_hl.wrapping_add_signed(direction);
    let next_bc = operands.original_bc.wrapping_sub(1);
    let result = operands.accumulator.wrapping_sub(operands.value);
    let half = (operands.accumulator & 0x0F) < (operands.value & 0x0F);
    let adjusted = result.wrapping_sub(u8::from(half));
    let repeat = matches!(operands.opcode, 0xB1 | 0xB9) && next_bc != 0 && result != 0;

    let mut flags = (operands.previous_flags & 0x01) | 0x02 | (result & 0x80);
    if result == 0 {
        flags |= 0x40;
    }
    if half {
        flags |= 0x10;
    }
    if next_bc != 0 {
        flags |= 0x04;
    }
    // OBSERVATION: V1 derives undocumented F3/F5 from result - half-borrow.
    flags |= adjusted & 0x08;
    flags |= (adjusted & 0x02) << 4;

    let result_wz = if repeat {
        // OBSERVATION: V1 rewinds to the ED prefix and exposes PC+1 through WZ.
        flags = (flags & !0x28) | (((operands.instruction_address >> 8) as u8) & 0x28);
        Some(operands.instruction_address.wrapping_add(1))
    } else {
        operands
            .previous_wz
            .map(|wz| wz.wrapping_add_signed(direction))
    };
    Some((next_hl, next_bc, flags, repeat, result_wz))
}

fn ed_block_compare_phase(
    stage: EdBlockCompareInternalStage,
    remaining_tstates: u8,
) -> Option<InternalTStatePhase> {
    match (stage, remaining_tstates) {
        (EdBlockCompareInternalStage::CompareTail, 5) => Some(InternalTStatePhase::T12),
        (EdBlockCompareInternalStage::CompareTail, 4) => Some(InternalTStatePhase::T13),
        (EdBlockCompareInternalStage::CompareTail, 3) => Some(InternalTStatePhase::T14),
        (EdBlockCompareInternalStage::CompareTail, 2) => Some(InternalTStatePhase::T15),
        (EdBlockCompareInternalStage::CompareTail, 1) => Some(InternalTStatePhase::T16),
        (EdBlockCompareInternalStage::RepeatInternal, 5) => Some(InternalTStatePhase::T17),
        (EdBlockCompareInternalStage::RepeatInternal, 4) => Some(InternalTStatePhase::T18),
        (EdBlockCompareInternalStage::RepeatInternal, 3) => Some(InternalTStatePhase::T19),
        (EdBlockCompareInternalStage::RepeatInternal, 2) => Some(InternalTStatePhase::T20),
        (EdBlockCompareInternalStage::RepeatInternal, 1) => Some(InternalTStatePhase::T21),
        _ => None,
    }
}

fn ed_block_compare_internal_state_valid(
    state: EdBlockCompareInternalSnapshot,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let expected = ed_block_compare_result(EdBlockCompareOperands {
        opcode: state.opcode,
        instruction_address: state.instruction_address,
        original_hl: state.original_hl,
        original_bc: state.original_bc,
        accumulator: state.original_a,
        value: state.sampled_value,
        previous_flags: state.previous_flags,
        previous_wz: state.previous_wz,
    });
    if expected
        != Some((
            state.next_hl,
            state.next_bc,
            state.result_flags,
            state.repeat,
            state.result_wz,
        ))
        || !matches!(state.opcode, 0xA1 | 0xA9 | 0xB1 | 0xB9)
        || state.transaction_id.checked_add(2) != Some(next_transaction_id)
        || registers.r != state.refresh_after_m1
        || registers.a != state.original_a
        || architectural_state.halted
        || ed_block_compare_phase(state.stage, state.remaining_tstates).is_none()
    {
        return false;
    }
    match state.stage {
        EdBlockCompareInternalStage::CompareTail => {
            registers.pc == state.instruction_address.wrapping_add(2)
                && registers.hl == state.original_hl
                && registers.bc == state.original_bc
                && architectural_state.f == state.previous_flags
                && architectural_state.q == Some(0)
                && architectural_state.q_previous == state.previous_q
                && architectural_state.wz == state.previous_wz
        }
        EdBlockCompareInternalStage::RepeatInternal => {
            state.repeat
                && registers.pc == state.instruction_address
                && registers.hl == state.next_hl
                && registers.bc == state.next_bc
                && architectural_state.f == state.result_flags
                && architectural_state.q == Some(state.result_flags)
                && architectural_state.q_previous == state.previous_q
                && architectural_state.wz == state.result_wz
        }
    }
}

fn ed_block_transfer_phase(
    stage: EdBlockTransferInternalStage,
    remaining_tstates: u8,
) -> Option<InternalTStatePhase> {
    match (stage, remaining_tstates) {
        (EdBlockTransferInternalStage::WriteTail, 2) => Some(InternalTStatePhase::T15),
        (EdBlockTransferInternalStage::WriteTail, 1) => Some(InternalTStatePhase::T16),
        (EdBlockTransferInternalStage::RepeatInternal, 5) => Some(InternalTStatePhase::T17),
        (EdBlockTransferInternalStage::RepeatInternal, 4) => Some(InternalTStatePhase::T18),
        (EdBlockTransferInternalStage::RepeatInternal, 3) => Some(InternalTStatePhase::T19),
        (EdBlockTransferInternalStage::RepeatInternal, 2) => Some(InternalTStatePhase::T20),
        (EdBlockTransferInternalStage::RepeatInternal, 1) => Some(InternalTStatePhase::T21),
        _ => None,
    }
}

fn ed_block_transfer_internal_state_valid(
    state: EdBlockTransferInternalSnapshot,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let expected = ed_block_transfer_result(EdBlockTransferOperands {
        opcode: state.opcode,
        instruction_address: state.instruction_address,
        original_hl: state.original_hl,
        original_de: state.original_de,
        original_bc: state.original_bc,
        accumulator: state.original_a,
        value: state.sampled_value,
        previous_flags: state.previous_flags,
        previous_wz: state.previous_wz,
    });
    if expected
        != Some((
            state.next_hl,
            state.next_de,
            state.next_bc,
            state.result_flags,
            state.repeat,
            state.result_wz,
        ))
        || !matches!(state.opcode, 0xA0 | 0xA8 | 0xB0 | 0xB8)
        || state.transaction_id.checked_add(3) != Some(next_transaction_id)
        || registers.r != state.refresh_after_m1
        || registers.a != state.original_a
        || architectural_state.halted
        || ed_block_transfer_phase(state.stage, state.remaining_tstates).is_none()
    {
        return false;
    }
    match state.stage {
        EdBlockTransferInternalStage::WriteTail => {
            registers.pc == state.instruction_address.wrapping_add(2)
                && registers.hl == state.original_hl
                && registers.de == state.original_de
                && registers.bc == state.original_bc
                && architectural_state.f == state.previous_flags
                && architectural_state.q == Some(0)
                && architectural_state.q_previous == state.previous_q
                && architectural_state.wz == state.previous_wz
        }
        EdBlockTransferInternalStage::RepeatInternal => {
            state.repeat
                && registers.pc == state.instruction_address
                && registers.hl == state.next_hl
                && registers.de == state.next_de
                && registers.bc == state.next_bc
                && architectural_state.f == state.result_flags
                && architectural_state.q == Some(state.result_flags)
                && architectural_state.q_previous == state.previous_q
                && architectural_state.wz == state.result_wz
        }
    }
}

fn ed_neg_alias(opcode: u8) -> bool {
    opcode & 0xC7 == 0x44
}

fn ed_interrupt_mode(opcode: u8) -> Option<Z80InterruptMode> {
    match opcode {
        0x46 | 0x4E | 0x66 | 0x6E => Some(Z80InterruptMode::Mode0),
        0x56 | 0x76 => Some(Z80InterruptMode::Mode1),
        0x5E | 0x7E => Some(Z80InterruptMode::Mode2),
        _ => None,
    }
}

fn ed_in_register(opcode: u8) -> Option<Z80Register8> {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoWriteSource {
    ImmediateAccumulator,
    Register(Z80Register8),
    EdZero(EdIoAliasContext),
    EdBlockIoOutput {
        context: EdBlockIoContext,
        value: u8,
    },
}

impl IoWriteSource {
    const fn instruction_opcode(self) -> u8 {
        match self {
            Self::ImmediateAccumulator => 0xD3,
            Self::Register(Z80Register8::B) => 0x41,
            Self::Register(Z80Register8::C) => 0x49,
            Self::Register(Z80Register8::D) => 0x51,
            Self::Register(Z80Register8::E) => 0x59,
            Self::Register(Z80Register8::H) => 0x61,
            Self::Register(Z80Register8::L) => 0x69,
            Self::Register(Z80Register8::A) => 0x79,
            Self::EdZero(_) => 0x71,
            Self::EdBlockIoOutput { context, .. } => context.opcode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbsolutePairDirection {
    Load,
    Store,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbsolutePairTransfer {
    pub instruction_address: u16,
    pub opcode: u8,
    pub prefix: M1Prefix,
    pub pair: Z80AbsoluteRegisterPair,
    pub direction: AbsolutePairDirection,
    pub pair_value: u16,
    pub previous_flags: u8,
    pub second_m1_transaction_id: u64,
    pub refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryReadPurpose {
    LoadRegisterImmediate(Z80Register8),
    LoadIndexHalfImmediate {
        prefix: M1Prefix,
        field: u8,
    },
    Alu8Immediate {
        opcode: u8,
    },
    Alu8IndirectHl {
        opcode: u8,
    },
    IncDecIndirectHl {
        is_increment: bool,
    },
    IncDecIndirectHlPendingWrite {
        is_increment: bool,
        original_data: u8,
        previous_flags: u8,
        result: u8,
        flags: u8,
    },
    IndexedIncDec {
        context: IndexedMemoryContext,
        is_increment: bool,
    },
    IndexedIncDecPendingWrite {
        context: IndexedMemoryContext,
        is_increment: bool,
        original_data: u8,
        previous_flags: u8,
        result: u8,
        flags: u8,
    },
    LoadRegisterIndirectHl(Z80Register8),
    IndexedDisplacement(IndexedMemoryContext),
    IndexedImmediate(IndexedMemoryContext),
    IndexedLoad(IndexedMemoryContext),
    /// Indexed-memory ALU source; A and flags commit after the effective read sample.
    IndexedAlu {
        context: IndexedMemoryContext,
        accumulator: u8,
    },
    IndexedCbDisplacement(IndexedMemoryContext),
    IndexedCbOpcode(IndexedMemoryContext),
    IndexedCbEffective {
        context: IndexedMemoryContext,
        subopcode: u8,
    },
    IndexedCbEffectivePending {
        context: IndexedMemoryContext,
        subopcode: u8,
        sampled_value: u8,
        result: u8,
        flags: u8,
        write_transaction_id: Option<u64>,
    },
    LoadRegisterPairImmediateLow(Z80RegisterPair),
    LoadRegisterPairImmediateHigh {
        register: Z80RegisterPair,
        low_byte: u8,
    },
    LoadIndexPairImmediateLow {
        prefix: M1Prefix,
        instruction_address: u16,
        original_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    LoadIndexPairImmediateHigh {
        prefix: M1Prefix,
        instruction_address: u16,
        original_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
        low_byte: u8,
    },
    JumpImmediateLow {
        instruction_address: u16,
        opcode: u8,
        condition_taken: bool,
    },
    JumpImmediateHigh {
        instruction_address: u16,
        opcode: u8,
        condition_taken: bool,
        low_byte: u8,
    },
    CallAddressLow {
        opcode: u8,
        condition_taken: bool,
        instruction_address: u16,
        original_sp: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    CallAddressHigh {
        opcode: u8,
        condition_taken: bool,
        instruction_address: u16,
        original_sp: u16,
        low_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    CallAddressHighPending {
        opcode: u8,
        condition_taken: bool,
        instruction_address: u16,
        original_sp: u16,
        low_byte: u8,
        high_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    ReturnLow {
        opcode: u8,
        prefix: M1Prefix,
        instruction_address: u16,
        original_sp: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    ReturnHigh {
        opcode: u8,
        prefix: M1Prefix,
        instruction_address: u16,
        original_sp: u16,
        low_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    PopLow {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_pair_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    PopHigh {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_pair_value: u16,
        low_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    ExSpHlLow {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_hl: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    ExSpHlHigh {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_hl: u16,
        low_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    ExSpHlHighPending {
        instruction_address: u16,
        original_sp: u16,
        prefix: Option<M1Prefix>,
        pair: Z80StackRegisterPair,
        original_hl: u16,
        low_byte: u8,
        high_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    /// BIT b,(HL): 4T read cycle before the T3 sample.
    CbBit {
        instruction_address: u16,
        subopcode: u8,
        original_hl: u16,
        previous_flags: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    /// BIT b,(HL) T3 sampled; T4 closes the read and commits flags.
    CbBitPending {
        instruction_address: u16,
        subopcode: u8,
        original_hl: u16,
        previous_flags: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
        sampled_value: u8,
        flags: u8,
    },
    /// CB rotate/shift, RES or SET on (HL), before the T3 memory sample.
    CbMemory {
        instruction_address: u16,
        subopcode: u8,
        original_hl: u16,
        previous_flags: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
        write_transaction_id: u64,
    },
    /// CB (HL) T3 sampled; T4 closes the read before the 3T memory write.
    CbMemoryPending {
        instruction_address: u16,
        subopcode: u8,
        original_hl: u16,
        previous_flags: u8,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
        write_transaction_id: u64,
        sampled_value: u8,
        result: u8,
        flags: u8,
    },
    RelativeJumpDisplacement {
        instruction_address: u16,
        opcode: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    DjnzDisplacement {
        instruction_address: u16,
        original_b: u8,
        decremented_b: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    StoreImmediateIndirectHl,
    LoadAIndirectBc,
    LoadAIndirectDe,
    LoadAIndirectHl,
    LoadAAbsoluteAddressLow,
    StoreAAbsoluteAddressLow,
    StoreAAbsoluteAddressHigh {
        low_byte: u8,
        data: u8,
    },
    StoreHlAbsoluteAddressLow {
        data: u16,
    },
    StoreHlAbsoluteAddressHigh {
        low_byte: u8,
        data: u16,
    },
    LoadAAbsoluteAddressHigh {
        low_byte: u8,
    },
    LoadAAbsolute {
        address: u16,
    },
    LoadHlAbsoluteAddressLow,
    LoadHlAbsoluteAddressHigh {
        low_byte: u8,
    },
    LoadHlAbsoluteLow {
        address: u16,
    },
    LoadHlAbsoluteHigh {
        address: u16,
        low_byte: u8,
    },
    AbsolutePairAddressLow(AbsolutePairTransfer),
    AbsolutePairAddressHigh {
        transfer: AbsolutePairTransfer,
        low_address_byte: u8,
    },
    AbsolutePairLoadLow {
        transfer: AbsolutePairTransfer,
        address: u16,
    },
    AbsolutePairLoadHigh {
        transfer: AbsolutePairTransfer,
        address: u16,
        low_data_byte: u8,
    },
    EdNibbleRotate {
        instruction_address: u16,
        opcode: u8,
        original_hl: u16,
        original_a: u8,
        previous_flags: u8,
        previous_q: Option<u8>,
        previous_wz: Option<u16>,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    EdBlockIoOutput(EdBlockIoContext),
    EdBlockCompare {
        instruction_address: u16,
        opcode: u8,
        original_hl: u16,
        original_bc: u16,
        original_a: u8,
        previous_flags: u8,
        previous_q: Option<u8>,
        previous_wz: Option<u16>,
        second_m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    EdBlockTransfer {
        instruction_address: u16,
        opcode: u8,
        original_hl: u16,
        original_de: u16,
        original_bc: u16,
        original_a: u8,
        previous_flags: u8,
        previous_q: Option<u8>,
        previous_wz: Option<u16>,
        second_m1_transaction_id: u64,
        write_transaction_id: u64,
        refresh_after_m1: u8,
    },
    InterruptMode2VectorLow { context: InterruptMode2ServiceContext },
    InterruptMode2VectorHigh {
        context: InterruptMode2ServiceContext,
        low_byte: u8,
    },
    IoPortImmediate {
        direction: IoPortDirection,
        high_address: u8,
        output_data: Option<u8>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryReadSnapshot {
    pub transaction_id: u64,
    pub address: u16,
    pub phase: MemoryReadPhase,
    pub purpose: MemoryReadPurpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryWriteSnapshot {
    pub transaction_id: u64,
    pub address: u16,
    pub data: u8,
    pub phase: MemoryWritePhase,
    pub purpose: MemoryWritePurpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoReadSnapshot {
    pub transaction_id: u64,
    pub port_address: u16,
    pub phase: IoCyclePhase,
    pub source: IoReadSource,
    pub previous_flags: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoWriteSnapshot {
    pub transaction_id: u64,
    pub port_address: u16,
    pub data: u8,
    pub phase: IoCyclePhase,
    pub source: IoWriteSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M1Snapshot {
    pub transaction_id: u64,
    pub operand_transaction_id: u64,
    pub address: u16,
    pub refresh_address: u16,
    pub refresh_after_m1: u8,
    pub phase: M1Phase,
    pub opcode: Option<u8>,
    pub prefix: M1Prefix,
    pub purpose: M1Purpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptAcknowledgeSnapshot {
    pub transaction_id: u64,
    pub address: u16,
    pub refresh_address: u16,
    pub refresh_after_m1: u8,
    pub phase: InterruptAcknowledgePhase,
    pub interrupt_mode: Z80InterruptMode,
    /// Raw device byte latched at the vector sample boundary; never normalized by the core.
    pub vector: Option<u8>,
    pub wait_sample_count: u32,
    pub wait_source: Option<WaitSource>,
    pub last_wait_asserted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptMode2ServiceContext {
    pub m1_transaction_id: u64,
    pub raw_vector: u8,
    pub vector_table_address: u16,
    pub original_registers: Z80Registers,
    pub architectural_state: Z80ArchitecturalState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterruptMode2PreWriteSnapshot {
    pub transaction_id: u64,
    pub context: InterruptMode2ServiceContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternalTStateSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub register_pair: Z80RegisterPair,
    /// IX/IY destination when this state belongs to a DD/FD instruction.
    pub index_target: Option<M1Prefix>,
    /// ADD IX,IX / ADD IY,IY read the selected index register as the source.
    pub source_is_index: bool,
    pub original_value: u16,
    pub source_value: Option<u16>,
    pub result: u16,
    pub previous_flags: u8,
    pub result_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdLoadSpecialRegisterSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub target: EdLoadSpecialRegisterTarget,
    pub source_a: u8,
    pub original_target_value: u8,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdNibbleRotateSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub original_hl: u16,
    pub original_a: u8,
    pub previous_flags: u8,
    pub previous_q: Option<u8>,
    pub previous_wz: Option<u16>,
    pub sampled_value: u8,
    pub result_a: u8,
    pub result_memory: u8,
    pub result_flags: u8,
    pub refresh_after_m1: u8,
    pub remaining_tstates: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdBlockIoInitialInternalSnapshot {
    pub transaction_id: u64,
    pub context: EdBlockIoContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdBlockIoRepeatInternalSnapshot {
    pub transaction_id: u64,
    pub context: EdBlockIoContext,
    pub value: u8,
    pub next_hl: u16,
    pub next_bc: u16,
    pub result_flags: u8,
    pub result_wz: u16,
    pub remaining_tstates: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdBlockCompareInternalSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub original_hl: u16,
    pub original_bc: u16,
    pub original_a: u8,
    pub previous_flags: u8,
    pub previous_q: Option<u8>,
    pub previous_wz: Option<u16>,
    pub sampled_value: u8,
    pub next_hl: u16,
    pub next_bc: u16,
    pub result_flags: u8,
    pub result_wz: Option<u16>,
    pub repeat: bool,
    pub refresh_after_m1: u8,
    pub stage: EdBlockCompareInternalStage,
    pub remaining_tstates: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdBlockTransferInternalSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub original_hl: u16,
    pub original_de: u16,
    pub original_bc: u16,
    pub original_a: u8,
    pub previous_flags: u8,
    pub previous_q: Option<u8>,
    pub previous_wz: Option<u16>,
    pub sampled_value: u8,
    pub next_hl: u16,
    pub next_de: u16,
    pub next_bc: u16,
    pub result_flags: u8,
    pub result_wz: Option<u16>,
    pub repeat: bool,
    pub refresh_after_m1: u8,
    pub stage: EdBlockTransferInternalStage,
    pub remaining_tstates: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelativeJumpSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub displacement: i8,
    pub target_pc: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DjnzPreReadSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub original_b: u8,
    pub decremented_b: u8,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushPreWriteSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub prefix: Option<M1Prefix>,
    pub pair: Z80StackRegisterPair,
    pub original_sp: u16,
    pub pair_value: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RstPreWriteSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub return_pc: u16,
    pub target_pc: u16,
    pub is_nmi: bool,
    pub original_sp: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetCcTakenPreReadSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub original_sp: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LdSpHlSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub prefix: M1Prefix,
    pub original_hl: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetCcNotTakenSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub original_sp: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DjnzTakenSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub displacement: i8,
    pub target_pc: u16,
    pub decremented_b: u8,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExSpHlSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub original_sp: u16,
    pub prefix: Option<M1Prefix>,
    pub pair: Z80StackRegisterPair,
    pub original_hl: u16,
    pub memory_word: u16,
    pub previous_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80ExecutionSnapshot {
    Ready,
    M1(M1Snapshot),
    InterruptAcknowledge(InterruptAcknowledgeSnapshot),
    InterruptAcknowledgeComplete {
        transaction_id: u64,
        interrupt_mode: Z80InterruptMode,
        vector: Option<u8>,
    },
    MemoryRead(MemoryReadSnapshot),
    MemoryWrite(MemoryWriteSnapshot),
    IoRead(IoReadSnapshot),
    IoWrite(IoWriteSnapshot),
    InternalTState(InternalTStateSnapshot),
    EdLoadSpecialRegister(EdLoadSpecialRegisterSnapshot),
    EdNibbleRotate(EdNibbleRotateSnapshot),
    EdBlockTransferInternal(EdBlockTransferInternalSnapshot),
    EdBlockCompareInternal(EdBlockCompareInternalSnapshot),
    EdBlockIoInitialInternal(EdBlockIoInitialInternalSnapshot),
    EdBlockIoRepeatInternal(EdBlockIoRepeatInternalSnapshot),
    RelativeJump(RelativeJumpSnapshot),
    DjnzPreRead(DjnzPreReadSnapshot),
    PushPreWrite(PushPreWriteSnapshot),
    RstPreWrite(RstPreWriteSnapshot),
    InterruptMode2PreWrite(InterruptMode2PreWriteSnapshot),
    DjnzTaken(DjnzTakenSnapshot),
    RetCcNotTaken(RetCcNotTakenSnapshot),
    RetCcTakenPreRead(RetCcTakenPreReadSnapshot),
    LdSpHl(LdSpHlSnapshot),
    ExSpHl(ExSpHlSnapshot),
    InstructionBoundary { opcode: u8 },
    PrefixedInstructionBoundary { prefix: M1Prefix, opcode: u8 },
    IndexedCbInstructionBoundary { prefix: M1Prefix, opcode: u8 },
    Fault { opcode: u8, address: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80Snapshot {
    pub version: u16,
    pub registers: Z80Registers,
    pub architectural_state: Z80ArchitecturalState,
    pub owner: u64,
    pub generation: u64,
    pub next_transaction_id: u64,
    pub execution: Z80ExecutionSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MemoryWriteState {
    transaction_id: u64,
    address: u16,
    data: u8,
    phase: MemoryWritePhase,
    purpose: MemoryWritePurpose,
}

impl From<MemoryWriteState> for MemoryWriteSnapshot {
    fn from(value: MemoryWriteState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            address: value.address,
            data: value.data,
            phase: value.phase,
            purpose: value.purpose,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IoReadState {
    transaction_id: u64,
    port_address: u16,
    phase: IoCyclePhase,
    source: IoReadSource,
    previous_flags: u8,
}

impl From<IoReadState> for IoReadSnapshot {
    fn from(value: IoReadState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            port_address: value.port_address,
            phase: value.phase,
            source: value.source,
            previous_flags: value.previous_flags,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IoWriteState {
    transaction_id: u64,
    port_address: u16,
    data: u8,
    phase: IoCyclePhase,
    source: IoWriteSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InternalTStateState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    register_pair: Z80RegisterPair,
    index_target: Option<M1Prefix>,
    source_is_index: bool,
    original_value: u16,
    source_value: Option<u16>,
    result: u16,
    previous_flags: u8,
    result_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdLoadSpecialRegisterState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    target: EdLoadSpecialRegisterTarget,
    source_a: u8,
    original_target_value: u8,
    previous_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdNibbleRotateState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    original_hl: u16,
    original_a: u8,
    previous_flags: u8,
    previous_q: Option<u8>,
    previous_wz: Option<u16>,
    sampled_value: u8,
    result_a: u8,
    result_memory: u8,
    result_flags: u8,
    refresh_after_m1: u8,
    remaining_tstates: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockIoInitialInternalState {
    transaction_id: u64,
    context: EdBlockIoContext,
}

impl From<EdBlockIoInitialInternalState> for EdBlockIoInitialInternalSnapshot {
    fn from(value: EdBlockIoInitialInternalState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            context: value.context,
        }
    }
}

impl From<EdBlockIoInitialInternalSnapshot> for EdBlockIoInitialInternalState {
    fn from(value: EdBlockIoInitialInternalSnapshot) -> Self {
        Self {
            transaction_id: value.transaction_id,
            context: value.context,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockIoRepeatInternalState {
    transaction_id: u64,
    context: EdBlockIoContext,
    value: u8,
    next_hl: u16,
    next_bc: u16,
    result_flags: u8,
    result_wz: u16,
    remaining_tstates: u8,
}

impl From<EdBlockIoRepeatInternalState> for EdBlockIoRepeatInternalSnapshot {
    fn from(value: EdBlockIoRepeatInternalState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            context: value.context,
            value: value.value,
            next_hl: value.next_hl,
            next_bc: value.next_bc,
            result_flags: value.result_flags,
            result_wz: value.result_wz,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

impl From<EdBlockIoRepeatInternalSnapshot> for EdBlockIoRepeatInternalState {
    fn from(value: EdBlockIoRepeatInternalSnapshot) -> Self {
        Self {
            transaction_id: value.transaction_id,
            context: value.context,
            value: value.value,
            next_hl: value.next_hl,
            next_bc: value.next_bc,
            result_flags: value.result_flags,
            result_wz: value.result_wz,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockCompareInternalState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    original_hl: u16,
    original_bc: u16,
    original_a: u8,
    previous_flags: u8,
    previous_q: Option<u8>,
    previous_wz: Option<u16>,
    sampled_value: u8,
    next_hl: u16,
    next_bc: u16,
    result_flags: u8,
    result_wz: Option<u16>,
    repeat: bool,
    refresh_after_m1: u8,
    stage: EdBlockCompareInternalStage,
    remaining_tstates: u8,
}

impl From<EdBlockCompareInternalState> for EdBlockCompareInternalSnapshot {
    fn from(value: EdBlockCompareInternalState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_hl: value.original_hl,
            original_bc: value.original_bc,
            original_a: value.original_a,
            previous_flags: value.previous_flags,
            previous_q: value.previous_q,
            previous_wz: value.previous_wz,
            sampled_value: value.sampled_value,
            next_hl: value.next_hl,
            next_bc: value.next_bc,
            result_flags: value.result_flags,
            result_wz: value.result_wz,
            repeat: value.repeat,
            refresh_after_m1: value.refresh_after_m1,
            stage: value.stage,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

impl From<EdBlockCompareInternalSnapshot> for EdBlockCompareInternalState {
    fn from(value: EdBlockCompareInternalSnapshot) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_hl: value.original_hl,
            original_bc: value.original_bc,
            original_a: value.original_a,
            previous_flags: value.previous_flags,
            previous_q: value.previous_q,
            previous_wz: value.previous_wz,
            sampled_value: value.sampled_value,
            next_hl: value.next_hl,
            next_bc: value.next_bc,
            result_flags: value.result_flags,
            result_wz: value.result_wz,
            repeat: value.repeat,
            refresh_after_m1: value.refresh_after_m1,
            stage: value.stage,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EdBlockTransferInternalState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    original_hl: u16,
    original_de: u16,
    original_bc: u16,
    original_a: u8,
    previous_flags: u8,
    previous_q: Option<u8>,
    previous_wz: Option<u16>,
    sampled_value: u8,
    next_hl: u16,
    next_de: u16,
    next_bc: u16,
    result_flags: u8,
    result_wz: Option<u16>,
    repeat: bool,
    refresh_after_m1: u8,
    stage: EdBlockTransferInternalStage,
    remaining_tstates: u8,
}

impl From<EdBlockTransferInternalState> for EdBlockTransferInternalSnapshot {
    fn from(value: EdBlockTransferInternalState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_hl: value.original_hl,
            original_de: value.original_de,
            original_bc: value.original_bc,
            original_a: value.original_a,
            previous_flags: value.previous_flags,
            previous_q: value.previous_q,
            previous_wz: value.previous_wz,
            sampled_value: value.sampled_value,
            next_hl: value.next_hl,
            next_de: value.next_de,
            next_bc: value.next_bc,
            result_flags: value.result_flags,
            result_wz: value.result_wz,
            repeat: value.repeat,
            refresh_after_m1: value.refresh_after_m1,
            stage: value.stage,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

impl From<EdBlockTransferInternalSnapshot> for EdBlockTransferInternalState {
    fn from(value: EdBlockTransferInternalSnapshot) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_hl: value.original_hl,
            original_de: value.original_de,
            original_bc: value.original_bc,
            original_a: value.original_a,
            previous_flags: value.previous_flags,
            previous_q: value.previous_q,
            previous_wz: value.previous_wz,
            sampled_value: value.sampled_value,
            next_hl: value.next_hl,
            next_de: value.next_de,
            next_bc: value.next_bc,
            result_flags: value.result_flags,
            result_wz: value.result_wz,
            repeat: value.repeat,
            refresh_after_m1: value.refresh_after_m1,
            stage: value.stage,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

impl From<EdNibbleRotateState> for EdNibbleRotateSnapshot {
    fn from(value: EdNibbleRotateState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_hl: value.original_hl,
            original_a: value.original_a,
            previous_flags: value.previous_flags,
            previous_q: value.previous_q,
            previous_wz: value.previous_wz,
            sampled_value: value.sampled_value,
            result_a: value.result_a,
            result_memory: value.result_memory,
            result_flags: value.result_flags,
            refresh_after_m1: value.refresh_after_m1,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

impl From<EdNibbleRotateSnapshot> for EdNibbleRotateState {
    fn from(value: EdNibbleRotateSnapshot) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_hl: value.original_hl,
            original_a: value.original_a,
            previous_flags: value.previous_flags,
            previous_q: value.previous_q,
            previous_wz: value.previous_wz,
            sampled_value: value.sampled_value,
            result_a: value.result_a,
            result_memory: value.result_memory,
            result_flags: value.result_flags,
            refresh_after_m1: value.refresh_after_m1,
            remaining_tstates: value.remaining_tstates,
        }
    }
}

impl From<EdLoadSpecialRegisterState> for EdLoadSpecialRegisterSnapshot {
    fn from(value: EdLoadSpecialRegisterState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            target: value.target,
            source_a: value.source_a,
            original_target_value: value.original_target_value,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
        }
    }
}

impl From<EdLoadSpecialRegisterSnapshot> for EdLoadSpecialRegisterState {
    fn from(value: EdLoadSpecialRegisterSnapshot) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            target: value.target,
            source_a: value.source_a,
            original_target_value: value.original_target_value,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RelativeJumpState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    displacement: i8,
    target_pc: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DjnzPreReadState {
    transaction_id: u64,
    instruction_address: u16,
    original_b: u8,
    decremented_b: u8,
    previous_flags: u8,
    refresh_after_m1: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RstPreWriteState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    return_pc: u16,
    target_pc: u16,
    is_nmi: bool,
    original_sp: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
}

impl From<RstPreWriteState> for RstPreWriteSnapshot {
    fn from(value: RstPreWriteState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            return_pc: value.return_pc,
            target_pc: value.target_pc,
            is_nmi: value.is_nmi,
            original_sp: value.original_sp,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InterruptMode2PreWriteState {
    transaction_id: u64,
    context: InterruptMode2ServiceContext,
}

impl From<InterruptMode2PreWriteState> for InterruptMode2PreWriteSnapshot {
    fn from(value: InterruptMode2PreWriteState) -> Self {
        Self { transaction_id: value.transaction_id, context: value.context }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RetCcTakenPreReadState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    original_sp: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
}

impl From<RetCcTakenPreReadState> for RetCcTakenPreReadSnapshot {
    fn from(value: RetCcTakenPreReadState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_sp: value.original_sp,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RetCcNotTakenState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    original_sp: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
}

impl From<RetCcNotTakenState> for RetCcNotTakenSnapshot {
    fn from(value: RetCcNotTakenState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            original_sp: value.original_sp,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PushPreWriteState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    prefix: Option<M1Prefix>,
    pair: Z80StackRegisterPair,
    original_sp: u16,
    pair_value: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
}

impl From<PushPreWriteState> for PushPreWriteSnapshot {
    fn from(value: PushPreWriteState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            prefix: value.prefix,
            pair: value.pair,
            original_sp: value.original_sp,
            pair_value: value.pair_value,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
        }
    }
}

impl From<DjnzPreReadState> for DjnzPreReadSnapshot {
    fn from(value: DjnzPreReadState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            original_b: value.original_b,
            decremented_b: value.decremented_b,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LdSpHlState {
    transaction_id: u64,
    instruction_address: u16,
    opcode: u8,
    prefix: M1Prefix,
    original_hl: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
}

impl From<LdSpHlState> for LdSpHlSnapshot {
    fn from(value: LdSpHlState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            prefix: value.prefix,
            original_hl: value.original_hl,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DjnzTakenState {
    transaction_id: u64,
    instruction_address: u16,
    displacement: i8,
    target_pc: u16,
    decremented_b: u8,
    previous_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
}

impl From<DjnzTakenState> for DjnzTakenSnapshot {
    fn from(value: DjnzTakenState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            displacement: value.displacement,
            target_pc: value.target_pc,
            decremented_b: value.decremented_b,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
        }
    }
}

impl From<RelativeJumpState> for RelativeJumpSnapshot {
    fn from(value: RelativeJumpState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            opcode: value.opcode,
            displacement: value.displacement,
            target_pc: value.target_pc,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
        }
    }
}

impl From<IoWriteState> for IoWriteSnapshot {
    fn from(value: IoWriteState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            port_address: value.port_address,
            data: value.data,
            phase: value.phase,
            source: value.source,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct M1State {
    transaction_id: u64,
    operand_transaction_id: u64,
    address: u16,
    refresh_address: u16,
    refresh_after_m1: u8,
    phase: M1Phase,
    opcode: Option<u8>,
    prefix: M1Prefix,
    purpose: M1Purpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InterruptAcknowledgeState {
    transaction_id: u64,
    address: u16,
    refresh_address: u16,
    refresh_after_m1: u8,
    phase: InterruptAcknowledgePhase,
    interrupt_mode: Z80InterruptMode,
    vector: Option<u8>,
    wait_sample_count: u32,
    wait_source: Option<WaitSource>,
    last_wait_asserted: bool,
}

impl From<M1State> for M1Snapshot {
    fn from(value: M1State) -> Self {
        Self {
            transaction_id: value.transaction_id,
            operand_transaction_id: value.operand_transaction_id,
            address: value.address,
            refresh_address: value.refresh_address,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
            opcode: value.opcode,
            prefix: value.prefix,
            purpose: value.purpose,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MemoryReadState {
    transaction_id: u64,
    address: u16,
    phase: MemoryReadPhase,
    purpose: MemoryReadPurpose,
}

impl From<MemoryReadState> for MemoryReadSnapshot {
    fn from(value: MemoryReadState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            address: value.address,
            phase: value.phase,
            purpose: value.purpose,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ExSpHlState {
    transaction_id: u64,
    instruction_address: u16,
    original_sp: u16,
    prefix: Option<M1Prefix>,
    pair: Z80StackRegisterPair,
    original_hl: u16,
    memory_word: u16,
    previous_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
}

impl From<ExSpHlState> for ExSpHlSnapshot {
    fn from(value: ExSpHlState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            instruction_address: value.instruction_address,
            original_sp: value.original_sp,
            prefix: value.prefix,
            pair: value.pair,
            original_hl: value.original_hl,
            memory_word: value.memory_word,
            previous_flags: value.previous_flags,
            refresh_after_m1: value.refresh_after_m1,
            phase: value.phase,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Execution {
    Ready,
    M1(M1State),
    InterruptAcknowledge(InterruptAcknowledgeState),
    InterruptAcknowledgeComplete {
        transaction_id: u64,
        interrupt_mode: Z80InterruptMode,
        vector: Option<u8>,
    },
    MemoryRead(MemoryReadState),
    MemoryWrite(MemoryWriteState),
    IoRead(IoReadState),
    IoWrite(IoWriteState),
    EdBlockIoInitialInternal(EdBlockIoInitialInternalState),
    EdBlockIoRepeatInternal(EdBlockIoRepeatInternalState),
    InternalTState(InternalTStateState),
    EdLoadSpecialRegister(EdLoadSpecialRegisterState),
    EdNibbleRotate(EdNibbleRotateState),
    EdBlockTransferInternal(EdBlockTransferInternalState),
    EdBlockCompareInternal(EdBlockCompareInternalState),
    RelativeJump(RelativeJumpState),
    DjnzPreRead(DjnzPreReadState),
    PushPreWrite(PushPreWriteState),
    RstPreWrite(RstPreWriteState),
    InterruptMode2PreWrite(InterruptMode2PreWriteState),
    DjnzTaken(DjnzTakenState),
    RetCcNotTaken(RetCcNotTakenState),
    RetCcTakenPreRead(RetCcTakenPreReadState),
    LdSpHl(LdSpHlState),
    ExSpHl(ExSpHlState),
    InstructionBoundary { opcode: u8 },
    PrefixedInstructionBoundary { prefix: M1Prefix, opcode: u8 },
    IndexedCbInstructionBoundary { prefix: M1Prefix, opcode: u8 },
    Fault { opcode: u8, address: u16 },
}

/// Z80 architectural subset and resumable M1 continuation.
///
/// This type deliberately contains no timestamp, clock-domain accumulator,
/// scheduler, event queue, or method that advances common machine time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80 {
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    owner: u64,
    generation: u64,
    next_transaction_id: u64,
    execution: Execution,
}

impl Z80 {
    /// Construct a CPU with an explicit synthetic or externally restored architectural state.
    ///
    /// This constructor does not apply a hardware reset profile. Callers must
    /// supply the state appropriate to their selected machine/profile.
    pub fn new_with_architectural_state(
        registers: Z80Registers,
        architectural_state: Z80ArchitecturalState,
    ) -> Self {
        Self::new_with_identity_and_architectural_state(registers, architectural_state, 0, 0)
    }

    pub fn new(registers: Z80Registers) -> Self {
        Self::new_with_identity(registers, 0, 0)
    }

    /// Construct a CPU bound to one owner/generation with an explicit full state.
    pub fn new_with_identity_and_architectural_state(
        registers: Z80Registers,
        architectural_state: Z80ArchitecturalState,
        owner: u64,
        generation: u64,
    ) -> Self {
        Self {
            registers,
            architectural_state,
            owner,
            generation,
            next_transaction_id: 0,
            execution: Execution::Ready,
        }
    }

    /// Compatibility constructor using deterministic synthetic extension state.
    /// The default is not a physical Z80/SMS power-on or reset value.
    pub fn new_with_identity(registers: Z80Registers, owner: u64, generation: u64) -> Self {
        Self::new_with_identity_and_architectural_state(
            registers,
            Z80ArchitecturalState::synthetic_zeroed(),
            owner,
            generation,
        )
    }

    pub const fn transaction_key(&self, id: u64) -> TransactionKey {
        TransactionKey {
            owner: self.owner,
            id,
            generation: self.generation,
        }
    }

    pub const fn registers(&self) -> Z80Registers {
        self.registers
    }

    /// Return the explicit architectural extension and interrupt input state.
    pub const fn architectural_state(&self) -> Z80ArchitecturalState {
        self.architectural_state
    }

    /// Publish logical active levels for the external INT and NMI inputs.
    ///
    /// Callers must invoke this at the corresponding CHRONOS causal boundary.
    /// `true` means the active-low physical input is asserted. An
    /// inactive-to-active NMI transition latches one pending edge; holding NMI
    /// active does not retrigger, and deassertion rearms edge detection without
    /// clearing an already pending edge.
    ///
    /// This updates input state only: it does not advance time or accept,
    /// acknowledge, or service an interrupt.
    pub fn set_interrupt_lines(&mut self, int_active: bool, nmi_active: bool) {
        let previous = self.architectural_state.interrupt_lines;
        self.architectural_state.interrupt_lines = Z80InterruptLines {
            int_level: int_active,
            nmi_level: nmi_active,
            nmi_edge_pending: previous.nmi_edge_pending || (!previous.nmi_level && nmi_active),
        };
    }

    /// Begin the next opcode fetch or HALT refresh M1. The previous boundary must be acknowledged.
    /// Returns InterruptServicePending when a maskable INT has already been accepted
    /// but the dedicated acknowledge sequencer has not yet been integrated.
    ///
    /// Each instruction reserves two monotonic transaction IDs before any T-state
    /// grant: one for M1 and one for its first operand bus cycle. A later bus cycle
    /// in a multi-cycle instruction reserves its own ID when the preceding operand
    /// is sampled.
    pub fn begin_instruction(&mut self) -> Result<u64, Z80Error> {
        match self.execution {
            Execution::Ready => {}
            Execution::InterruptAcknowledgeComplete { .. } => {
                return Err(Z80Error::InterruptServicePending);
            }
            Execution::InterruptAcknowledge(_)
            | Execution::M1(_)
            | Execution::MemoryRead(_)
            | Execution::MemoryWrite(_)
            | Execution::IoRead(_)
            | Execution::IoWrite(_)
            | Execution::InternalTState(_)
            | Execution::EdLoadSpecialRegister(_)
            | Execution::EdNibbleRotate(_)
            | Execution::EdBlockTransferInternal(_)
            | Execution::EdBlockCompareInternal(_)
            | Execution::EdBlockIoInitialInternal(_)
            | Execution::EdBlockIoRepeatInternal(_)
            | Execution::RelativeJump(_)
            | Execution::DjnzPreRead(_)
            | Execution::PushPreWrite(_)
            | Execution::DjnzTaken(_)
            | Execution::RstPreWrite(_)
            | Execution::InterruptMode2PreWrite(_)
            | Execution::RetCcNotTaken(_)
            | Execution::RetCcTakenPreRead(_)
            | Execution::LdSpHl(_)
            | Execution::ExSpHl(_) => {
                return Err(Z80Error::InstructionAlreadyActive);
            }
            Execution::InstructionBoundary { .. }
            | Execution::PrefixedInstructionBoundary { .. }
            | Execution::IndexedCbInstructionBoundary { .. } => {
                return Err(Z80Error::InstructionBoundaryPending);
            }
            Execution::Fault { .. } => return Err(Z80Error::NoInstructionActive),
        }

        // An accepted INT starts the dedicated six-T-state INTACK M1 cycle.
        // Reserve one transaction identity only; no normal opcode/operand IDs
        // are consumed and PC remains at the next instruction.
        if self.architectural_state.int_accept_pending {
            let transaction_id = self.next_transaction_id;
            let next_transaction_id = transaction_id
                .checked_add(1)
                .ok_or(Z80Error::RequestIdExhausted)?;
            match self.architectural_state.interrupt_mode {
                Z80InterruptMode::Mode1 => {
                    transaction_id.checked_add(3).ok_or(Z80Error::RequestIdExhausted)?;
                }
                Z80InterruptMode::Mode2 => {
                    transaction_id.checked_add(5).ok_or(Z80Error::RequestIdExhausted)?;
                }
                Z80InterruptMode::Mode0 => {
                    transaction_id.checked_add(2).ok_or(Z80Error::RequestIdExhausted)?;
                }
            }
            let refresh_after_m1 =
                (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
            let refresh_address = u16::from_be_bytes([self.registers.i, refresh_after_m1]);
            self.next_transaction_id = next_transaction_id;
            self.architectural_state.int_accept_pending = false;
            self.execution = Execution::InterruptAcknowledge(InterruptAcknowledgeState {
                transaction_id,
                address: self.registers.pc,
                refresh_address,
                refresh_after_m1,
                phase: InterruptAcknowledgePhase::T1,
                interrupt_mode: self.architectural_state.interrupt_mode,
                vector: None,
                wait_sample_count: 0,
                wait_source: None,
                last_wait_asserted: false,
            });
            return Ok(transaction_id);
        }

        let transaction_id = self.next_transaction_id;
        let operand_transaction_id = transaction_id
            .checked_add(1)
            .ok_or(Z80Error::RequestIdExhausted)?;
        let next_transaction_id = transaction_id
            .checked_add(2)
            .ok_or(Z80Error::RequestIdExhausted)?;
        let refresh_after_m1 =
            (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
        let refresh_address = u16::from_be_bytes([self.registers.i, refresh_after_m1]);
        let purpose = if self.architectural_state.halted {
            // HALT repeats M1/refresh until a latched NMI edge is sampled at
            // the documented T4 boundary. INT acceptance is a later slice;
            // NMI acknowledge starts after this cycle's boundary is acknowledged.
            M1Purpose::HaltFetch
        } else if self.architectural_state.interrupt_lines.nmi_edge_pending {
            self.architectural_state.interrupt_lines.nmi_edge_pending = false;
            self.architectural_state.iff1 = false;
            M1Purpose::NmiAcknowledge
        } else {
            M1Purpose::OpcodeFetch
        };
        self.next_transaction_id = next_transaction_id;
        self.execution = Execution::M1(M1State {
            transaction_id,
            operand_transaction_id,
            address: self.registers.pc,
            refresh_address,
            refresh_after_m1,
            phase: M1Phase::T1,
            opcode: None,
            prefix: M1Prefix::Base,
            purpose,
        });
        Ok(transaction_id)
    }

    /// Return the current CPU obligation without changing CPU or machine state.
    ///
    /// The coordinator should query this before granting each local T-state.
    /// A returned action is persistent until its corresponding completion call.
    pub fn next_action(&self) -> Result<Z80Action, Z80Error> {
        match self.execution {
            Execution::M1(m1) => Ok(Z80Action::M1(m1_pins(m1))),
            Execution::InterruptAcknowledge(state) => {
                Ok(Z80Action::InterruptAcknowledge(interrupt_acknowledge_pins(state)))
            }
            Execution::InterruptAcknowledgeComplete {
                transaction_id,
                interrupt_mode,
                vector,
            } => Ok(Z80Action::InterruptAcknowledgeComplete {
                transaction_id,
                interrupt_mode,
                vector,
            }),
            Execution::MemoryRead(read) => Ok(Z80Action::MemoryRead(memory_read_pins(read))),
            Execution::MemoryWrite(write) => Ok(Z80Action::MemoryWrite(memory_write_pins(write))),
            Execution::IoRead(read) => Ok(Z80Action::IoRead(io_read_pins(read))),
            Execution::IoWrite(write) => Ok(Z80Action::IoWrite(io_write_pins(write))),
            Execution::InternalTState(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: state.phase,
            }),
            Execution::EdLoadSpecialRegister(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: state.phase,
            }),
            Execution::EdNibbleRotate(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: ed_nibble_rotate_phase(state.remaining_tstates)
                    .ok_or(Z80Error::InvalidSnapshot)?,
            }),
            Execution::EdBlockTransferInternal(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: ed_block_transfer_phase(state.stage, state.remaining_tstates)
                    .ok_or(Z80Error::InvalidSnapshot)?,
            }),
            Execution::EdBlockCompareInternal(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: ed_block_compare_phase(state.stage, state.remaining_tstates)
                    .ok_or(Z80Error::InvalidSnapshot)?,
            }),
            Execution::EdBlockIoInitialInternal(state) => Ok(Z80Action::InternalTState {
                opcode: state.context.opcode,
                phase: InternalTStatePhase::T9,
            }),
            Execution::EdBlockIoRepeatInternal(state) => Ok(Z80Action::InternalTState {
                opcode: state.context.opcode,
                phase: ed_block_io_repeat_phase(state.remaining_tstates)
                    .ok_or(Z80Error::InvalidSnapshot)?,
            }),
            Execution::RelativeJump(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: state.phase,
            }),
            Execution::DjnzPreRead(_) => Ok(Z80Action::InternalTState {
                opcode: 0x10,
                phase: InternalTStatePhase::T5,
            }),
            Execution::PushPreWrite(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: InternalTStatePhase::T5,
            }),
            Execution::InterruptMode2PreWrite(_) => Ok(Z80Action::InternalTState {
                opcode: 0xFF,
                phase: InternalTStatePhase::T5,
            }),
            Execution::RstPreWrite(state) => {
                if state.is_nmi {
                    Ok(Z80Action::NmiInternalTState {
                        phase: InternalTStatePhase::T5,
                    })
                } else {
                    Ok(Z80Action::InternalTState {
                        opcode: state.opcode,
                        phase: InternalTStatePhase::T5,
                    })
                }
            }
            Execution::DjnzTaken(state) => Ok(Z80Action::InternalTState {
                opcode: 0x10,
                phase: state.phase,
            }),
            Execution::RetCcNotTaken(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: InternalTStatePhase::T5,
            }),
            Execution::RetCcTakenPreRead(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: InternalTStatePhase::T5,
            }),
            Execution::LdSpHl(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: state.phase,
            }),
            Execution::ExSpHl(state) => Ok(Z80Action::InternalTState {
                opcode: 0xE3,
                phase: state.phase,
            }),
            Execution::InstructionBoundary { opcode }
            | Execution::PrefixedInstructionBoundary { opcode, .. }
            | Execution::IndexedCbInstructionBoundary { opcode, .. } => {
                Ok(Z80Action::InstructionBoundary { opcode })
            }
            Execution::Ready => Err(Z80Error::NoInstructionActive),
            Execution::Fault { opcode, address } => {
                Err(Z80Error::UnsupportedOpcode { opcode, address })
            }
        }
    }

    /// Complete exactly one local T-state granted by CHRONOS.
    ///
    /// Input shape is phase-checked. A protocol error leaves the continuation
    /// unchanged, but the granted common-time interval has already elapsed: the
    /// coordinator must stop/fault the machine and must not replay that grant.
    /// The opcode is sampled only at T3; PC/R are committed at T4.
    /// Register-register LD, ALU register-source, and 8-bit INC/DEC register forms
    /// commit at M1 T4. INC/DEC 16-bit register pairs continue through two
    /// CPU-local internal T-states; memory INC/DEC uses its separate RMW path.
    /// Implemented instructions remain an explicit subset; unsupported opcodes fault.
    /// Complete one T-state of the maskable interrupt acknowledge M1.
    /// Sequence: T1, T2, two mandatory automatic TW states, T3 vector sample,
    /// then T4 refresh tail. The T4 tail completes the six-T-state M1 cycle.
    pub fn complete_interrupt_acknowledge_tstate(
        &mut self,
        input: Z80TStateInput,
        vector_sample: Option<BusSample>,
    ) -> Result<(), Z80Error> {
        let Execution::InterruptAcknowledge(mut state) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };
        match state.phase {
            InterruptAcknowledgePhase::T1 => {
                if input != Z80TStateInput::default() || vector_sample.is_some() {
                    return Err(Z80Error::UnexpectedInput);
                }
                state.phase = InterruptAcknowledgePhase::T2;
            }
            InterruptAcknowledgePhase::T2
            | InterruptAcknowledgePhase::Tw1
            | InterruptAcknowledgePhase::Tw2
            | InterruptAcknowledgePhase::TwExternal => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                    || vector_sample.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                let expected_key = self.transaction_key(state.transaction_id);
                let expected_boundary = if state.phase == InterruptAcknowledgePhase::T2 {
                    WaitBoundary::T2Falling
                } else {
                    WaitBoundary::TwFalling
                };
                if observation.key() != expected_key
                    || observation.sample_id() != state.wait_sample_count
                    || observation.boundary() != expected_boundary
                    || observation.source() == WaitSource::AutomaticTw
                    || state.wait_source.is_some_and(|source| source != observation.source())
                {
                    return Err(Z80Error::InvalidWaitObservation);
                }
                if state.phase == InterruptAcknowledgePhase::T2
                    && state.wait_sample_count != 0
                    || state.phase != InterruptAcknowledgePhase::T2
                        && state.wait_sample_count == 0
                {
                    return Err(Z80Error::InvalidWaitObservation);
                }
                state.wait_source = Some(observation.source());
                state.wait_sample_count = state
                    .wait_sample_count
                    .checked_add(1)
                    .ok_or(Z80Error::InvalidWaitObservation)?;
                state.last_wait_asserted = observation.asserted();
                state.phase = match state.phase {
                    InterruptAcknowledgePhase::T2 => InterruptAcknowledgePhase::Tw1,
                    InterruptAcknowledgePhase::Tw1 => InterruptAcknowledgePhase::Tw2,
                    InterruptAcknowledgePhase::Tw2 => {
                        if observation.asserted() {
                            InterruptAcknowledgePhase::TwExternal
                        } else {
                            InterruptAcknowledgePhase::T3
                        }
                    }
                    InterruptAcknowledgePhase::TwExternal => {
                        if observation.asserted() {
                            InterruptAcknowledgePhase::TwExternal
                        } else {
                            InterruptAcknowledgePhase::T3
                        }
                    }
                    _ => return Err(Z80Error::InvalidSnapshot),
                };
            }
            InterruptAcknowledgePhase::T3 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                if state.wait_sample_count < 3 || state.last_wait_asserted {
                    return Err(Z80Error::MissingWaitObservation);
                }
                state.vector = match state.interrupt_mode {
                    Z80InterruptMode::Mode1 => {
                        if vector_sample.is_some() {
                            return Err(Z80Error::UnexpectedInput);
                        }
                        None
                    }
                    Z80InterruptMode::Mode0 | Z80InterruptMode::Mode2 => {
                        let sample = vector_sample.ok_or(Z80Error::MissingInterruptVectorSample)?;
                        let expected_key = self.transaction_key(state.transaction_id);
                        if sample.key() != expected_key
                            || sample.marker_id() != 0
                            || sample.boundary() != BusBoundary::InterruptVectorT3
                            || sample.value() > u8::MAX as u64
                        {
                            return Err(Z80Error::InvalidInterruptVectorSample);
                        }
                        Some(sample.value() as u8)
                    }
                };
                state.phase = InterruptAcknowledgePhase::T4;
            }
            InterruptAcknowledgePhase::T4 => {
                if input != Z80TStateInput::default() || vector_sample.is_some() {
                    return Err(Z80Error::UnexpectedInput);
                }
                let vector_valid = match (state.interrupt_mode, state.vector) {
                    (Z80InterruptMode::Mode1, None) => true,
                    (Z80InterruptMode::Mode0 | Z80InterruptMode::Mode2, Some(_)) => true,
                    _ => false,
                };
                if !vector_valid || state.wait_sample_count < 3 || state.last_wait_asserted {
                    return Err(Z80Error::InvalidInterruptVectorSample);
                }
                self.registers.r = state.refresh_after_m1;
                match state.interrupt_mode {
                    Z80InterruptMode::Mode1 => {
                        self.next_transaction_id = state.transaction_id
                            .checked_add(2)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.execution = Execution::RstPreWrite(RstPreWriteState {
                            transaction_id: state.transaction_id,
                            instruction_address: state.address.wrapping_sub(1),
                            opcode: 0xFF,
                            return_pc: state.address,
                            target_pc: 0x0038,
                            is_nmi: false,
                            original_sp: self.registers.sp,
                            previous_flags: self.architectural_state.f,
                            refresh_after_m1: state.refresh_after_m1,
                        });
                    }
                    Z80InterruptMode::Mode2 => {
                        let raw_vector = state.vector.ok_or(Z80Error::MissingInterruptVectorSample)?;
                        state.transaction_id.checked_add(5).ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = state.transaction_id
                            .checked_add(2)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        let context = InterruptMode2ServiceContext {
                            m1_transaction_id: state.transaction_id,
                            raw_vector,
                            vector_table_address: (u16::from(self.registers.i) << 8)
                                | u16::from(raw_vector),
                            original_registers: self.registers,
                            architectural_state: self.architectural_state,
                        };
                        self.execution = Execution::InterruptMode2PreWrite(
                            InterruptMode2PreWriteState { transaction_id: state.transaction_id, context },
                        );
                    }
                    Z80InterruptMode::Mode0 => {
                        let raw_opcode = state.vector.ok_or(Z80Error::MissingInterruptVectorSample)?;
                        let operand_transaction_id = state.transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = operand_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        // IM0 supplies the opcode during INTACK. PC is not
                        // incremented for that byte; the next memory fetch
                        // starts at the current PC. address=PC-1 is the
                        // synthetic instruction origin used by the existing
                        // sequential-PC invariants, not a bus address.
                        let injected_m1 = M1State {
                            transaction_id: state.transaction_id,
                            operand_transaction_id,
                            address: self.registers.pc.wrapping_sub(1),
                            refresh_address: (u16::from(self.registers.i) << 8)
                                | u16::from(state.refresh_after_m1),
                            refresh_after_m1: state.refresh_after_m1,
                            phase: M1Phase::T4,
                            opcode: Some(raw_opcode),
                            prefix: M1Prefix::Base,
                            purpose: M1Purpose::OpcodeFetch,
                        };
                        return self.complete_m1_t4(
                            injected_m1,
                            Z80TStateInput::default(),
                            false,
                        );
                    }
                }
                return Ok(());
            }
        }
        self.execution = Execution::InterruptAcknowledge(state);
        Ok(())
    }

    pub fn complete_m1_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        let Execution::M1(mut m1) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };

        match m1.phase {
            M1Phase::T1 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                m1.phase = M1Phase::T2;
            }
            M1Phase::T2 | M1Phase::Wait => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(m1.transaction_id),
                    observation,
                    m1.phase == M1Phase::Wait,
                )?;
                let wait_asserted = observation.asserted();
                if m1.phase == M1Phase::T2 {
                    m1.phase = if wait_asserted {
                        M1Phase::Wait
                    } else {
                        M1Phase::T3
                    };
                } else {
                    if !wait_asserted {
                        m1.phase = M1Phase::T3;
                    }
                }
            }
            M1Phase::T3 => {
                if input.wait_observation.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let sample = input.opcode_sample.ok_or(Z80Error::MissingOpcodeSample)?;
                let expected_key = self.transaction_key(m1.transaction_id);
                if sample.key() != expected_key {
                    return Err(Z80Error::WrongTransactionKey {
                        expected: expected_key,
                        received: sample.key(),
                    });
                }
                if sample.marker_id() != 0
                    || sample.boundary() != BusBoundary::M1OpcodeT3
                    || sample.value() > u8::MAX as u64
                {
                    return Err(Z80Error::InvalidBusSample);
                }
                if m1.opcode.is_some() {
                    return Err(Z80Error::UnexpectedInput);
                }
                m1.opcode = Some(sample.value() as u8);
                m1.phase = M1Phase::T4;
            }
            M1Phase::T4 => {
                return self.complete_m1_t4(m1, input, true);
            }
        }

        self.execution = Execution::M1(m1);
        Ok(())
    }

    /// Complete one T-state of a standard memory-read M-cycle granted by CHRONOS.
    ///
    /// The data byte is sampled at the T3 boundary. For LD r,n, PC advances and
    /// the selected register is updated exactly at that sample. For LD (HL),n,
    /// sampling the operand allocates the subsequent memory-write transaction.
    /// An error after a grant is terminal to the coordinator; the grant must not
    /// be replayed.

    fn complete_m1_t4(
        &mut self,
        mut m1: M1State,
        input: Z80TStateInput,
        advance_pc: bool,
    ) -> Result<(), Z80Error> {

                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                let opcode = m1.opcode.ok_or(Z80Error::InvalidSnapshot)?;
                if m1.purpose == M1Purpose::NmiAcknowledge {
                    if m1.prefix != M1Prefix::Base {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::RstPreWrite(RstPreWriteState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode: 0xFF,
                        return_pc: self.registers.pc,
                        target_pc: 0x0066,
                        is_nmi: true,
                        original_sp: self.registers.sp,
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                    });
                    return Ok(());
                }
                if m1.purpose == M1Purpose::HaltFetch {
                    if m1.prefix != M1Prefix::Base || !self.architectural_state.halted {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    // HALT repeats an M1 fetch at the already-advanced PC.
                    // The sampled byte is ignored; T4 advances refresh and
                    // samples the latched NMI edge. The NMI acknowledge M1
                    // begins only after this boundary is acknowledged.
                    self.registers.r = m1.refresh_after_m1;
                    if self.architectural_state.interrupt_lines.nmi_edge_pending {
                        self.architectural_state.halted = false;
                    }
                    self.execution = Execution::InstructionBoundary { opcode: 0x00 };
                    return Ok(());
                }
                let next_pc = if advance_pc { self.registers.pc.wrapping_add(1) } else { self.registers.pc };

                if m1.prefix == M1Prefix::Base && opcode == 0x76 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.architectural_state.halted = true;
                    // HALT is the instruction following EI when ei_delay is set;
                    // the inhibit expires on this same T4. Interrupt acceptance
                    // during repeated HALT M1 cycles is handled in Z80-07.
                    self.architectural_state.ei_delay = false;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                // DD/FD are resumable M1 prefixes. A later DD/FD replaces the
                // selected index register; ED terminates index substitution and
                // owns the following opcode. DDCB/FDCB is reserved for Z80-06.
                if m1.prefix == M1Prefix::Base && matches!(opcode, 0xDD | 0xFD) {
                    let next_m1_transaction_id = m1.operand_transaction_id;
                    let operand_transaction_id = self.next_transaction_id;
                    let next_transaction_id = operand_transaction_id
                        .checked_add(1)
                        .ok_or(Z80Error::RequestIdExhausted)?;
                    self.next_transaction_id = next_transaction_id;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    let refresh_after_m1 =
                        (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
                    let refresh_address = u16::from_be_bytes([self.registers.i, refresh_after_m1]);
                    self.execution = Execution::M1(M1State {
                        transaction_id: next_m1_transaction_id,
                        operand_transaction_id,
                        address: next_pc,
                        refresh_address,
                        refresh_after_m1,
                        phase: M1Phase::T1,
                        opcode: None,
                        prefix: if opcode == 0xDD {
                            M1Prefix::IndexIx
                        } else {
                            M1Prefix::IndexIy
                        },
                        purpose: M1Purpose::OpcodeFetch,
                    });
                    return Ok(());
                }

                if matches!(m1.prefix, M1Prefix::IndexIx | M1Prefix::IndexIy) {
                    // JP (IX)/(IY) is an 8-T instruction: the selected index
                    // register becomes PC at the opcode M1 boundary. The
                    // prefix remains visible in the completed instruction boundary.
                    if opcode == 0xE9 {
                        self.registers.pc = match m1.prefix {
                            M1Prefix::IndexIx => self.architectural_state.ix,
                            M1Prefix::IndexIy => self.architectural_state.iy,
                            M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => {
                                return Err(Z80Error::InvalidSnapshot);
                            }
                        };
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: m1.prefix,
                            opcode,
                        };
                        return Ok(());
                    }

                    // DD/FD is ignored before HALT; the terminal 0x76 still
                    // enters the architectural HALT state and expires EI delay.
                    if opcode == 0x76 {
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.architectural_state.halted = true;
                        self.architectural_state.ei_delay = false;
                        self.execution = Execution::InstructionBoundary { opcode };
                        return Ok(());
                    }

                    if matches!(opcode, 0xDD | 0xFD | 0xED) {
                        let next_m1_transaction_id = m1.operand_transaction_id;
                        let operand_transaction_id = self.next_transaction_id;
                        let next_transaction_id = operand_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        let refresh_after_m1 =
                            (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
                        let refresh_address =
                            u16::from_be_bytes([self.registers.i, refresh_after_m1]);
                        let prefix = match opcode {
                            0xDD => M1Prefix::IndexIx,
                            0xFD => M1Prefix::IndexIy,
                            _ => M1Prefix::Ed,
                        };
                        self.execution = Execution::M1(M1State {
                            transaction_id: next_m1_transaction_id,
                            operand_transaction_id,
                            address: next_pc,
                            refresh_address,
                            refresh_after_m1,
                            phase: M1Phase::T1,
                            opcode: None,
                            prefix,
                            purpose: M1Purpose::OpcodeFetch,
                        });
                        return Ok(());
                    }
                    if opcode == 0xCB
                        && classify_index_opcode(opcode) == IndexOpcodeClass::IndexedCb
                    {
                        let index_value = match m1.prefix {
                            M1Prefix::IndexIx => self.architectural_state.ix,
                            M1Prefix::IndexIy => self.architectural_state.iy,
                            M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => {
                                return Err(Z80Error::InvalidSnapshot);
                            }
                        };
                        let context = IndexedMemoryContext {
                            opcode: 0xCB,
                            prefix: m1.prefix,
                            pc_after_opcode: next_pc,
                            index_base: index_value,
                            effective_address: 0,
                            previous_flags: self.architectural_state.f,
                            refresh_after_m1: m1.refresh_after_m1,
                            m1_transaction_id: m1.transaction_id,
                            displacement_transaction_id: m1.operand_transaction_id,
                        };
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: m1.operand_transaction_id,
                            address: next_pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::IndexedCbDisplacement(context),
                        });
                        return Ok(());
                    }
                    if classify_index_opcode(opcode) == IndexOpcodeClass::IndexedCb {
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::Fault {
                            opcode,
                            address: m1.address,
                        };
                        return Err(Z80Error::UnsupportedOpcode {
                            opcode,
                            address: m1.address,
                        });
                    }
                    if classify_index_opcode(opcode) == IndexOpcodeClass::UsesIndex {
                        let instruction_address = m1.address.wrapping_sub(1);
                        let index_value = match m1.prefix {
                            M1Prefix::IndexIx => self.architectural_state.ix,
                            M1Prefix::IndexIy => self.architectural_state.iy,
                            M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => {
                                return Err(Z80Error::InvalidSnapshot);
                            }
                        };

                        if let Some((destination, source)) =
                            indexed_half_register_transfer_fields(opcode)
                        {
                            let value = read_indexed_half_register(
                                source,
                                m1.prefix,
                                &self.registers,
                                &self.architectural_state,
                            );
                            write_indexed_half_register(
                                destination,
                                value,
                                m1.prefix,
                                &mut self.registers,
                                &mut self.architectural_state,
                            );
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::PrefixedInstructionBoundary {
                                prefix: m1.prefix,
                                opcode,
                            };
                            return Ok(());
                        }

                        if let Some((operation, _)) = indexed_half_alu_operation(opcode) {
                            let operand = read_indexed_half_register(
                                opcode & 0x07,
                                m1.prefix,
                                &self.registers,
                                &self.architectural_state,
                            );
                            let result = apply_accumulator(
                                operation,
                                self.registers.a,
                                self.architectural_state.f,
                                operand,
                            );
                            if let Some(accumulator) = result.accumulator {
                                self.registers.a = accumulator;
                            }
                            self.architectural_state.f = result.flags;
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::PrefixedInstructionBoundary {
                                prefix: m1.prefix,
                                opcode,
                            };
                            return Ok(());
                        }

                        if matches!(opcode, 0x24 | 0x25 | 0x2C | 0x2D) {
                            let field = if opcode & 0x08 == 0 { 4 } else { 5 };
                            let is_increment = matches!(opcode, 0x24 | 0x2C);
                            let value = read_indexed_half_register(
                                field,
                                m1.prefix,
                                &self.registers,
                                &self.architectural_state,
                            );
                            let (result, flags) = if is_increment {
                                increment(value, self.architectural_state.f)
                            } else {
                                decrement(value, self.architectural_state.f)
                            };
                            write_indexed_half_register(
                                field,
                                result,
                                m1.prefix,
                                &mut self.registers,
                                &mut self.architectural_state,
                            );
                            self.architectural_state.f = flags;
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::PrefixedInstructionBoundary {
                                prefix: m1.prefix,
                                opcode,
                            };
                            return Ok(());
                        }

                        if matches!(opcode, 0x26 | 0x2E) {
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id: m1.operand_transaction_id,
                                address: next_pc,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::LoadIndexHalfImmediate {
                                    prefix: m1.prefix,
                                    field: if opcode == 0x26 { 4 } else { 5 },
                                },
                            });
                            return Ok(());
                        }

                        if is_indexed_memory_e4a_opcode(opcode)
                            || is_indexed_memory_alu_e4b_opcode(opcode)
                            || is_indexed_memory_inc_dec_e4c_opcode(opcode)
                        {
                            let context = IndexedMemoryContext {
                                opcode,
                                prefix: m1.prefix,
                                pc_after_opcode: next_pc,
                                index_base: index_value,
                                effective_address: 0,
                                previous_flags: self.architectural_state.f,
                                refresh_after_m1: m1.refresh_after_m1,
                                m1_transaction_id: m1.transaction_id,
                                displacement_transaction_id: m1.operand_transaction_id,
                            };
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id: m1.operand_transaction_id,
                                address: next_pc,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::IndexedDisplacement(context),
                            });
                            return Ok(());
                        }
                        if opcode == 0x21 {
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id: m1.operand_transaction_id,
                                address: next_pc,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::LoadIndexPairImmediateLow {
                                    prefix: m1.prefix,
                                    instruction_address,
                                    original_value: index_value,
                                    previous_flags: self.architectural_state.f,
                                    m1_transaction_id: m1.transaction_id,
                                    refresh_after_m1: m1.refresh_after_m1,
                                },
                            });
                            return Ok(());
                        }

                        if let Some((pair, direction)) =
                            index_absolute_pair_transfer(m1.prefix, opcode)
                        {
                            let transfer = AbsolutePairTransfer {
                                instruction_address,
                                opcode,
                                prefix: m1.prefix,
                                pair,
                                direction,
                                pair_value: index_value,
                                previous_flags: self.architectural_state.f,
                                second_m1_transaction_id: m1.transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                            };
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id: m1.operand_transaction_id,
                                address: next_pc,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::AbsolutePairAddressLow(transfer),
                            });
                            return Ok(());
                        }

                        if opcode == 0xE5 {
                            let pair = match m1.prefix {
                                M1Prefix::IndexIx => Z80StackRegisterPair::IX,
                                M1Prefix::IndexIy => Z80StackRegisterPair::IY,
                                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => {
                                    return Err(Z80Error::InvalidSnapshot);
                                }
                            };
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::PushPreWrite(PushPreWriteState {
                                transaction_id: m1.transaction_id,
                                instruction_address,
                                opcode,
                                prefix: Some(m1.prefix),
                                pair,
                                original_sp: self.registers.sp,
                                pair_value: index_value,
                                previous_flags: self.architectural_state.f,
                                refresh_after_m1: m1.refresh_after_m1,
                            });
                            return Ok(());
                        }

                        if opcode == 0xE1 {
                            let pair = match m1.prefix {
                                M1Prefix::IndexIx => Z80StackRegisterPair::IX,
                                M1Prefix::IndexIy => Z80StackRegisterPair::IY,
                                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => {
                                    return Err(Z80Error::InvalidSnapshot);
                                }
                            };
                            let original_sp = self.registers.sp;
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id: m1.operand_transaction_id,
                                address: original_sp,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::PopLow {
                                    instruction_address,
                                    original_sp,
                                    prefix: Some(m1.prefix),
                                    pair,
                                    original_pair_value: index_value,
                                    previous_flags: self.architectural_state.f,
                                    m1_transaction_id: m1.transaction_id,
                                    refresh_after_m1: m1.refresh_after_m1,
                                },
                            });
                            return Ok(());
                        }

                        if opcode == 0xE3 {
                            let pair = match m1.prefix {
                                M1Prefix::IndexIx => Z80StackRegisterPair::IX,
                                M1Prefix::IndexIy => Z80StackRegisterPair::IY,
                                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => {
                                    return Err(Z80Error::InvalidSnapshot);
                                }
                            };
                            let original_sp = self.registers.sp;
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id: m1.operand_transaction_id,
                                address: original_sp,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::ExSpHlLow {
                                    instruction_address,
                                    original_sp,
                                    prefix: Some(m1.prefix),
                                    pair,
                                    original_hl: index_value,
                                    previous_flags: self.architectural_state.f,
                                    m1_transaction_id: m1.transaction_id,
                                    refresh_after_m1: m1.refresh_after_m1,
                                },
                            });
                            return Ok(());
                        }

                        if matches!(opcode, 0x23 | 0x2B) {
                            let is_increment = opcode == 0x23;
                            let result = if is_increment {
                                index_value.wrapping_add(1)
                            } else {
                                index_value.wrapping_sub(1)
                            };
                            let previous_flags = self.architectural_state.f;
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::InternalTState(InternalTStateState {
                                transaction_id: m1.transaction_id,
                                instruction_address,
                                opcode,
                                register_pair: Z80RegisterPair::HL,
                                index_target: Some(m1.prefix),
                                source_is_index: false,
                                original_value: index_value,
                                source_value: None,
                                result,
                                previous_flags,
                                result_flags: previous_flags,
                                refresh_after_m1: m1.refresh_after_m1,
                                phase: InternalTStatePhase::T9,
                            });
                            return Ok(());
                        }

                        if let Some(source_pair) = index_add_register_pair_operation(opcode) {
                            let source_is_index = opcode == 0x29;
                            let source_value = if source_is_index {
                                index_value
                            } else {
                                self.registers.read_register_pair(source_pair)
                            };
                            let previous_flags = self.architectural_state.f;
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::InternalTState(InternalTStateState {
                                transaction_id: m1.transaction_id,
                                instruction_address,
                                opcode,
                                register_pair: source_pair,
                                index_target: Some(m1.prefix),
                                source_is_index,
                                original_value: index_value,
                                source_value: Some(source_value),
                                result: index_value.wrapping_add(source_value),
                                previous_flags,
                                result_flags: add_hl_flags(
                                    previous_flags,
                                    index_value,
                                    source_value,
                                ),
                                refresh_after_m1: m1.refresh_after_m1,
                                phase: InternalTStatePhase::T9,
                            });
                            return Ok(());
                        }

                        if opcode == 0xF9 {
                            self.registers.pc = next_pc;
                            self.registers.r = m1.refresh_after_m1;
                            self.execution = Execution::LdSpHl(LdSpHlState {
                                transaction_id: m1.transaction_id,
                                instruction_address,
                                opcode,
                                prefix: m1.prefix,
                                original_hl: index_value,
                                previous_flags: self.architectural_state.f,
                                refresh_after_m1: m1.refresh_after_m1,
                                phase: InternalTStatePhase::T9,
                            });
                            return Ok(());
                        }

                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::Fault {
                            opcode,
                            address: m1.address,
                        };
                        return Err(Z80Error::UnsupportedOpcode {
                            opcode,
                            address: m1.address,
                        });
                    }
                    // Prefix is ignored for this encoding: run the existing BASE
                    // decoder against the already-fetched terminal opcode.
                    m1.prefix = M1Prefix::Base;
                }

                if m1.prefix == M1Prefix::Base && opcode == 0xCB {
                    let next_m1_transaction_id = m1.operand_transaction_id;
                    let operand_transaction_id = self.next_transaction_id;
                    let next_transaction_id = operand_transaction_id
                        .checked_add(1)
                        .ok_or(Z80Error::RequestIdExhausted)?;
                    self.next_transaction_id = next_transaction_id;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    let refresh_after_m1 =
                        (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
                    let refresh_address = u16::from_be_bytes([self.registers.i, refresh_after_m1]);
                    self.execution = Execution::M1(M1State {
                        transaction_id: next_m1_transaction_id,
                        operand_transaction_id,
                        address: next_pc,
                        refresh_address,
                        refresh_after_m1,
                        phase: M1Phase::T1,
                        opcode: None,
                        prefix: M1Prefix::Cb,
                        purpose: M1Purpose::OpcodeFetch,
                    });
                    return Ok(());
                }

                if m1.prefix == M1Prefix::Base && opcode == 0xED {
                    let next_m1_transaction_id = m1.operand_transaction_id;
                    let operand_transaction_id = self.next_transaction_id;
                    let next_transaction_id = operand_transaction_id
                        .checked_add(1)
                        .ok_or(Z80Error::RequestIdExhausted)?;
                    self.next_transaction_id = next_transaction_id;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    let refresh_after_m1 =
                        (self.registers.r & 0x80) | (self.registers.r.wrapping_add(1) & 0x7F);
                    let refresh_address = u16::from_be_bytes([self.registers.i, refresh_after_m1]);
                    self.execution = Execution::M1(M1State {
                        transaction_id: next_m1_transaction_id,
                        operand_transaction_id,
                        address: next_pc,
                        refresh_address,
                        refresh_after_m1,
                        phase: M1Phase::T1,
                        opcode: None,
                        prefix: M1Prefix::Ed,
                        purpose: M1Purpose::OpcodeFetch,
                    });
                    return Ok(());
                }

                if m1.prefix == M1Prefix::Cb {
                    // BIT b,(HL) is the CB read-only memory form: M1+M1+4T read.
                    if opcode & 0xC7 == 0x46 {
                        let read_transaction_id = m1.operand_transaction_id;
                        if read_transaction_id.checked_add(1) != Some(self.next_transaction_id) {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let instruction_address = m1.address.wrapping_sub(1);
                        let original_hl = self.registers.hl;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read_transaction_id,
                            address: original_hl,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::CbBit {
                                instruction_address,
                                subopcode: opcode,
                                original_hl,
                                previous_flags: self.architectural_state.f,
                                second_m1_transaction_id: m1.transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                            },
                        });
                        return Ok(());
                    }
                    if opcode & 0x07 == 0x06 {
                        let read_transaction_id = m1.operand_transaction_id;
                        if read_transaction_id.checked_add(1) != Some(self.next_transaction_id) {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        let instruction_address = m1.address.wrapping_sub(1);
                        let original_hl = self.registers.hl;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read_transaction_id,
                            address: original_hl,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::CbMemory {
                                instruction_address,
                                subopcode: opcode,
                                original_hl,
                                previous_flags: self.architectural_state.f,
                                second_m1_transaction_id: m1.transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                                write_transaction_id,
                            },
                        });
                        return Ok(());
                    }
                    if let Some((operation, register)) = cb_rotate_shift_operation(opcode) {
                        let value = self.registers.read_register8(register);
                        let carry_in = self.architectural_state.f & 0x01;
                        let (result, carry_out) = apply_cb_rotate_shift(operation, value, carry_in);
                        self.registers.write_register8(register, result);
                        // S/Z/H/PV/N/C from result+carry; F3/F5 preserved verbatim (UNKNOWN policy).
                        self.architectural_state.f =
                            cb_rotate_shift_flags(result, carry_out, self.architectural_state.f);
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Cb,
                            opcode,
                        };
                        return Ok(());
                    }
                    if let Some((operation, register)) = cb_bit_res_set_operation(opcode) {
                        let value = self.registers.read_register8(register);
                        let (result, flags) =
                            apply_cb_bit_res_set(operation, value, self.architectural_state.f);
                        self.registers.write_register8(register, result);
                        self.architectural_state.f = flags;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Cb,
                            opcode,
                        };
                        return Ok(());
                    }
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::Fault {
                        opcode,
                        address: m1.address,
                    };
                    return Err(Z80Error::UnsupportedOpcode {
                        opcode,
                        address: m1.address,
                    });
                }

                if m1.prefix == M1Prefix::Ed {
                    if let Some((register_pair, _)) = ed_adc_sbc_hl_operation(opcode) {
                        let original_hl = self.registers.hl;
                        let source_value = self.registers.read_register_pair(register_pair);
                        let (result, result_flags) = ed_adc_sbc_hl_result(
                            opcode,
                            original_hl,
                            source_value,
                            self.architectural_state.f,
                        )
                        .ok_or(Z80Error::InvalidSnapshot)?;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::InternalTState(InternalTStateState {
                            transaction_id: m1.transaction_id,
                            instruction_address: m1.address,
                            opcode,
                            register_pair,
                            index_target: None,
                            source_is_index: false,
                            original_value: original_hl,
                            source_value: Some(source_value),
                            result,
                            previous_flags: self.architectural_state.f,
                            result_flags,
                            refresh_after_m1: m1.refresh_after_m1,
                            phase: InternalTStatePhase::T5,
                        });
                        return Ok(());
                    }
                    if let Some(mode) = ed_interrupt_mode(opcode) {
                        self.architectural_state.interrupt_mode = mode;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode,
                        };
                        return Ok(());
                    }
                    if opcode & 0xC7 == 0x45 {
                        let original_sp = self.registers.sp;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: m1.operand_transaction_id,
                            address: original_sp,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::ReturnLow {
                                opcode,
                                prefix: M1Prefix::Ed,
                                instruction_address: m1.address,
                                original_sp,
                                previous_flags: self.architectural_state.f,
                                m1_transaction_id: m1.transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                            },
                        });
                        return Ok(());
                    }
                    if ed_neg_alias(opcode) {
                        // NEG is A <- 0 - A. The ALU contract preserves the
                        // architecturally undefined F3/F5 bits instead of
                        // assigning a silicon-specific behavior.
                        let result = apply_accumulator(
                            Alu8Operation::Sub,
                            0,
                            self.architectural_state.f,
                            self.registers.a,
                        );
                        self.registers.a = result.accumulator.ok_or(Z80Error::InvalidSnapshot)?;
                        self.architectural_state.f = result.flags;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode,
                        };
                        return Ok(());
                    }
                    let register = match opcode {
                        0x41 => Some(Z80Register8::B),
                        0x49 => Some(Z80Register8::C),
                        0x51 => Some(Z80Register8::D),
                        0x59 => Some(Z80Register8::E),
                        0x61 => Some(Z80Register8::H),
                        0x69 => Some(Z80Register8::L),
                        0x79 => Some(Z80Register8::A),
                        _ => None,
                    };
                    if let Some(register) = register {
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::IoWrite(IoWriteState {
                            transaction_id: m1.operand_transaction_id,
                            port_address: self.registers.bc,
                            data: self.registers.read_register8(register),
                            phase: IoCyclePhase::T1,
                            source: IoWriteSource::Register(register),
                        });
                        return Ok(());
                    }
                    if opcode == 0x71 {
                        let context = EdIoAliasContext {
                            instruction_address: m1.address.wrapping_sub(1),
                            second_m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                            previous_flags: self.architectural_state.f,
                            previous_q: self.architectural_state.q,
                            previous_q_previous: self.architectural_state.q_previous,
                            previous_wz: self.architectural_state.wz,
                        };
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::IoWrite(IoWriteState {
                            transaction_id: m1.operand_transaction_id,
                            port_address: self.registers.bc,
                            data: 0,
                            phase: IoCyclePhase::T1,
                            source: IoWriteSource::EdZero(context),
                        });
                        return Ok(());
                    }
                    if let Some(register) = ed_in_register(opcode) {
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::IoRead(IoReadState {
                            transaction_id: m1.operand_transaction_id,
                            port_address: self.registers.bc,
                            phase: IoCyclePhase::T1,
                            source: IoReadSource::Register(register),
                            previous_flags: self.architectural_state.f,
                        });
                        return Ok(());
                    }
                    if opcode == 0x70 {
                        let context = EdIoAliasContext {
                            instruction_address: m1.address.wrapping_sub(1),
                            second_m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                            previous_flags: self.architectural_state.f,
                            previous_q: self.architectural_state.q,
                            previous_q_previous: self.architectural_state.q_previous,
                            previous_wz: self.architectural_state.wz,
                        };
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::IoRead(IoReadState {
                            transaction_id: m1.operand_transaction_id,
                            port_address: self.registers.bc,
                            phase: IoCyclePhase::T1,
                            source: IoReadSource::EdDiscard(context),
                            previous_flags: context.previous_flags,
                        });
                        return Ok(());
                    }
                    if let Some((pair, direction)) = ed_absolute_pair_transfer(opcode) {
                        let transfer = AbsolutePairTransfer {
                            instruction_address: m1.address.wrapping_sub(1),
                            opcode,
                            prefix: M1Prefix::Ed,
                            pair,
                            direction,
                            pair_value: read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                pair,
                            ),
                            previous_flags: self.architectural_state.f,
                            second_m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        };
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: m1.operand_transaction_id,
                            address: next_pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::AbsolutePairAddressLow(transfer),
                        });
                        return Ok(());
                    }
                    if matches!(opcode, 0xA0 | 0xA8 | 0xB0 | 0xB8) {
                        let instruction_address = m1.address.wrapping_sub(1);
                        let original_hl = self.registers.hl;
                        let original_de = self.registers.de;
                        let original_bc = self.registers.bc;
                        let original_a = self.registers.a;
                        let previous_flags = self.architectural_state.f;
                        let previous_q = self.architectural_state.q;
                        let previous_wz = self.architectural_state.wz;
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.architectural_state.q_previous = previous_q;
                        self.architectural_state.q = Some(0);
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: m1.operand_transaction_id,
                            address: original_hl,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::EdBlockTransfer {
                                instruction_address,
                                opcode,
                                original_hl,
                                original_de,
                                original_bc,
                                original_a,
                                previous_flags,
                                previous_q,
                                previous_wz,
                                second_m1_transaction_id: m1.transaction_id,
                                write_transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                            },
                        });
                        return Ok(());
                    }
                    if ed_block_io_direction(opcode).is_some() {
                        let instruction_address = m1.address.wrapping_sub(1);
                        let original_hl = self.registers.hl;
                        let original_bc = self.registers.bc;
                        let original_a = self.registers.a;
                        let previous_flags = self.architectural_state.f;
                        let previous_q = self.architectural_state.q;
                        let previous_wz = self.architectural_state.wz;
                        let input = ed_block_io_is_input(opcode);
                        let next_b = ((original_bc >> 8) as u8).wrapping_sub(1);
                        let port_address = if input {
                            original_bc
                        } else {
                            (u16::from(next_b) << 8) | (original_bc & 0x00FF)
                        };
                        let second_bus_transaction_id = self.next_transaction_id;
                        let next_transaction_id = second_bus_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        let context = EdBlockIoContext {
                            instruction_address,
                            opcode,
                            original_hl,
                            original_bc,
                            original_a,
                            previous_flags,
                            previous_q,
                            previous_wz,
                            second_m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                            port_address,
                        };
                        self.architectural_state.q_previous = previous_q;
                        self.architectural_state.q = Some(0);
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution =
                            Execution::EdBlockIoInitialInternal(EdBlockIoInitialInternalState {
                                transaction_id: m1.transaction_id,
                                context,
                            });
                        return Ok(());
                    }
                    if matches!(opcode, 0xA1 | 0xA9 | 0xB1 | 0xB9) {
                        let instruction_address = m1.address.wrapping_sub(1);
                        let original_hl = self.registers.hl;
                        let original_bc = self.registers.bc;
                        let original_a = self.registers.a;
                        let previous_flags = self.architectural_state.f;
                        let previous_q = self.architectural_state.q;
                        let previous_wz = self.architectural_state.wz;
                        self.architectural_state.q_previous = previous_q;
                        self.architectural_state.q = Some(0);
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: m1.operand_transaction_id,
                            address: original_hl,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::EdBlockCompare {
                                instruction_address,
                                opcode,
                                original_hl,
                                original_bc,
                                original_a,
                                previous_flags,
                                previous_q,
                                previous_wz,
                                second_m1_transaction_id: m1.transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                            },
                        });
                        return Ok(());
                    }
                    if matches!(opcode, 0x67 | 0x6F) {
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        let previous_q = self.architectural_state.q;
                        self.architectural_state.q_previous = previous_q;
                        self.architectural_state.q = Some(0);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: m1.operand_transaction_id,
                            address: self.registers.hl,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::EdNibbleRotate {
                                instruction_address: m1.address.wrapping_sub(1),
                                opcode,
                                original_hl: self.registers.hl,
                                original_a: self.registers.a,
                                previous_flags: self.architectural_state.f,
                                previous_q,
                                previous_wz: self.architectural_state.wz,
                                second_m1_transaction_id: m1.transaction_id,
                                refresh_after_m1: m1.refresh_after_m1,
                            },
                        });
                        return Ok(());
                    }
                    if let Some(target) = ed_load_special_register_target(opcode) {
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        let original_target_value = match target {
                            EdLoadSpecialRegisterTarget::I
                            | EdLoadSpecialRegisterTarget::AccumulatorFromI => self.registers.i,
                            EdLoadSpecialRegisterTarget::R
                            | EdLoadSpecialRegisterTarget::AccumulatorFromR => self.registers.r,
                        };
                        self.execution =
                            Execution::EdLoadSpecialRegister(EdLoadSpecialRegisterState {
                                transaction_id: m1.operand_transaction_id,
                                instruction_address: m1.address.wrapping_sub(1),
                                opcode,
                                target,
                                source_a: self.registers.a,
                                original_target_value,
                                previous_flags: self.architectural_state.f,
                                refresh_after_m1: m1.refresh_after_m1,
                                phase: InternalTStatePhase::T5,
                            });
                        return Ok(());
                    }
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::Fault {
                        opcode,
                        address: m1.address,
                    };
                    return Err(Z80Error::UnsupportedOpcode {
                        opcode,
                        address: m1.address,
                    });
                }

                if opcode == 0xE3 {
                    let original_sp = self.registers.sp;
                    let original_hl = self.registers.hl;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: original_sp,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::ExSpHlLow {
                            instruction_address: m1.address,
                            original_sp,
                            prefix: None,
                            pair: Z80StackRegisterPair::HL,
                            original_hl,
                            previous_flags: self.architectural_state.f,
                            m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        },
                    });
                    return Ok(());
                }

                if opcode & 0xC7 == 0xC7 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::RstPreWrite(RstPreWriteState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        return_pc: next_pc,
                        target_pc: u16::from(opcode & 0x38),
                        is_nmi: false,
                        original_sp: self.registers.sp,
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                    });
                    return Ok(());
                }

                if let Some(pair) = push_stack_pair_opcode(opcode) {
                    let pair_value =
                        read_stack_pair(&self.registers, &self.architectural_state, pair);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::PushPreWrite(PushPreWriteState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        prefix: None,
                        pair,
                        original_sp: self.registers.sp,
                        pair_value,
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                    });
                    return Ok(());
                }

                if let Some(pair) = pop_stack_pair_opcode(opcode) {
                    let original_sp = self.registers.sp;
                    let original_pair_value =
                        read_stack_pair(&self.registers, &self.architectural_state, pair);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: original_sp,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::PopLow {
                            instruction_address: m1.address,
                            original_sp,
                            prefix: None,
                            pair,
                            original_pair_value,
                            previous_flags: self.architectural_state.f,
                            m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        },
                    });
                    return Ok(());
                }

                if opcode == 0xF3 || opcode == 0xFB {
                    // DI/EI are single-M1 instructions. ZiLOG documents both
                    // IFF flip-flops as affected; EI additionally inhibits
                    // maskable interrupt acceptance through the next instruction.
                    let enabled = opcode == 0xFB;
                    self.architectural_state.iff1 = enabled;
                    self.architectural_state.iff2 = enabled;
                    self.architectural_state.ei_delay = enabled;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0xCD || opcode & 0xC7 == 0xC4 {
                    let condition_taken = opcode == 0xCD
                        || jump_condition(opcode, self.architectural_state.f).unwrap_or(false);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::CallAddressLow {
                            opcode,
                            condition_taken,
                            instruction_address: m1.address,
                            original_sp: self.registers.sp,
                            previous_flags: self.architectural_state.f,
                            m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        },
                    });
                    return Ok(());
                }

                if opcode & 0xC7 == 0xC0
                    && jump_condition(opcode, self.architectural_state.f) == Some(false)
                {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::RetCcNotTaken(RetCcNotTakenState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        original_sp: self.registers.sp,
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                    });
                    return Ok(());
                }

                if opcode & 0xC7 == 0xC0
                    && jump_condition(opcode, self.architectural_state.f) == Some(true)
                {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::RetCcTakenPreRead(RetCcTakenPreReadState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        original_sp: self.registers.sp,
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                    });
                    return Ok(());
                }

                if opcode == 0xC9 || opcode & 0xC7 == 0xC0 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.sp,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::ReturnLow {
                            opcode,
                            prefix: M1Prefix::Base,
                            instruction_address: m1.address,
                            original_sp: self.registers.sp,
                            previous_flags: self.architectural_state.f,
                            m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        },
                    });
                    return Ok(());
                }

                if opcode == 0x10 {
                    let original_b = self.registers.read_register8(Z80Register8::B);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::DjnzPreRead(DjnzPreReadState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        original_b,
                        decremented_b: original_b.wrapping_sub(1),
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                    });
                    return Ok(());
                }

                if opcode == 0x18
                    || relative_jump_condition(opcode, self.architectural_state.f).is_some()
                {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::RelativeJumpDisplacement {
                            instruction_address: m1.address,
                            opcode,
                            previous_flags: self.architectural_state.f,
                            m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        },
                    });
                    return Ok(());
                }

                if opcode == 0xE9 {
                    self.registers.pc = self.registers.hl;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0x08 {
                    core::mem::swap(
                        &mut self.registers.a,
                        &mut self.architectural_state.alternate.a,
                    );
                    core::mem::swap(
                        &mut self.architectural_state.f,
                        &mut self.architectural_state.alternate.f,
                    );
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0xD9 {
                    core::mem::swap(
                        &mut self.registers.bc,
                        &mut self.architectural_state.alternate.bc,
                    );
                    core::mem::swap(
                        &mut self.registers.de,
                        &mut self.architectural_state.alternate.de,
                    );
                    core::mem::swap(
                        &mut self.registers.hl,
                        &mut self.architectural_state.alternate.hl,
                    );
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0xF9 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::LdSpHl(LdSpHlState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        prefix: M1Prefix::Base,
                        original_hl: self.registers.hl,
                        previous_flags: self.architectural_state.f,
                        refresh_after_m1: m1.refresh_after_m1,
                        phase: InternalTStatePhase::T5,
                    });
                    return Ok(());
                }

                if opcode == 0x07 || opcode == 0x0F || opcode == 0x17 || opcode == 0x1F {
                    // RLCA/RRCA/RLA/RRA (4T): C = bit que sai; H=N=0; S/Z/PV inalterados;
                    // F3/F5 são UNKNOWN neste contrato e permanecem preservados.
                    let carry_in = self.architectural_state.f & 0x01;
                    let a = self.registers.a;
                    let (new_a, new_carry) = match opcode {
                        0x07 => (a.rotate_left(1), a >> 7),
                        0x0F => (a.rotate_right(1), a & 0x01),
                        0x17 => (((a << 1) | carry_in), a >> 7),
                        _ => (((a >> 1) | (carry_in << 7)), a & 0x01),
                    };
                    self.registers.a = new_a;
                    self.architectural_state.f = (self.architectural_state.f & 0xEC) | new_carry;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0xEB {
                    core::mem::swap(&mut self.registers.de, &mut self.registers.hl);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0x27 {
                    let (accumulator, flags) =
                        decimal_adjust(self.registers.a, self.architectural_state.f);
                    self.registers.a = accumulator;
                    self.architectural_state.f = flags;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0x2F {
                    self.registers.a = !self.registers.a;
                    self.architectural_state.f = (self.architectural_state.f & 0xED) | 0x12;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0x37 {
                    self.architectural_state.f = (self.architectural_state.f & 0xEC) | 0x01;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if opcode == 0x3F {
                    let previous_carry = self.architectural_state.f & 0x01;
                    self.architectural_state.f = (self.architectural_state.f & 0xEC)
                        | ((previous_carry ^ 0x01) | (previous_carry << 4));
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if let Some((operation, source)) = alu8_register_operation(opcode) {
                    let operand = self.registers.read_register8(source);
                    let result = apply_accumulator(
                        operation,
                        self.registers.a,
                        self.architectural_state.f,
                        operand,
                    );
                    if let Some(accumulator) = result.accumulator {
                        self.registers.a = accumulator;
                    }
                    self.architectural_state.f = result.flags;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if alu8_indirect_hl_operation(opcode).is_some() {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.hl,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::Alu8IndirectHl { opcode },
                    });
                    return Ok(());
                }

                if opcode == 0x34 || opcode == 0x35 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.hl,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::IncDecIndirectHl {
                            is_increment: opcode == 0x34,
                        },
                    });
                    return Ok(());
                }

                if let Some((register_pair, is_increment)) = inc_dec_register_pair_operation(opcode)
                {
                    let original_value = self.registers.read_register_pair(register_pair);
                    let result = if is_increment {
                        original_value.wrapping_add(1)
                    } else {
                        original_value.wrapping_sub(1)
                    };
                    let previous_flags = self.architectural_state.f;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InternalTState(InternalTStateState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        register_pair,
                        index_target: None,
                        source_is_index: false,
                        original_value,
                        source_value: None,
                        result,
                        previous_flags,
                        result_flags: previous_flags,
                        refresh_after_m1: m1.refresh_after_m1,
                        phase: InternalTStatePhase::T5,
                    });
                    return Ok(());
                }

                if let Some(register_pair) = add_hl_register_pair_operation(opcode) {
                    let original_value = self.registers.hl;
                    let source_value = self.registers.read_register_pair(register_pair);
                    let result = original_value.wrapping_add(source_value);
                    let previous_flags = self.architectural_state.f;
                    let result_flags = add_hl_flags(previous_flags, original_value, source_value);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InternalTState(InternalTStateState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        register_pair,
                        index_target: None,
                        source_is_index: false,
                        original_value,
                        source_value: Some(source_value),
                        result,
                        previous_flags,
                        result_flags,
                        refresh_after_m1: m1.refresh_after_m1,
                        phase: InternalTStatePhase::T5,
                    });
                    return Ok(());
                }

                if let Some((register, is_increment)) = inc_dec_register_operation(opcode) {
                    let value = self.registers.read_register8(register);
                    let (result, flags) = if is_increment {
                        increment(value, self.architectural_state.f)
                    } else {
                        decrement(value, self.architectural_state.f)
                    };
                    self.registers.write_register8(register, result);
                    self.architectural_state.f = flags;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }

                if alu8_immediate_operation(opcode).is_some() {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::Alu8Immediate { opcode },
                    });
                    return Ok(());
                }

                if opcode == 0xDB || opcode == 0xD3 {
                    let direction = if opcode == 0xDB {
                        IoPortDirection::InputAccumulator
                    } else {
                        IoPortDirection::OutputAccumulator
                    };
                    let output_data = (opcode == 0xD3).then_some(self.registers.a);
                    let high_address = self.registers.a;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::IoPortImmediate {
                            direction,
                            high_address,
                            output_data,
                        },
                    });
                    return Ok(());
                }
                let immediate_register = match opcode {
                    0x06 => Some(Z80Register8::B),
                    0x0E => Some(Z80Register8::C),
                    0x16 => Some(Z80Register8::D),
                    0x1E => Some(Z80Register8::E),
                    0x26 => Some(Z80Register8::H),
                    0x2E => Some(Z80Register8::L),
                    0x3E => Some(Z80Register8::A),
                    _ => None,
                };
                if let Some(register) = immediate_register {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadRegisterImmediate(register),
                    });
                    return Ok(());
                }
                let immediate_pair = match opcode {
                    0x01 => Some(Z80RegisterPair::BC),
                    0x11 => Some(Z80RegisterPair::DE),
                    0x21 => Some(Z80RegisterPair::HL),
                    0x31 => Some(Z80RegisterPair::SP),
                    _ => None,
                };
                if let Some(register) = immediate_pair {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadRegisterPairImmediateLow(register),
                    });
                    return Ok(());
                }
                let jump_taken = if opcode == 0xC3 {
                    Some(true)
                } else {
                    jump_condition(opcode, self.architectural_state.f)
                };
                if let Some(condition_taken) = jump_taken {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::JumpImmediateLow {
                            instruction_address: m1.address,
                            opcode,
                            condition_taken,
                        },
                    });
                    return Ok(());
                }
                if opcode == 0x3A {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadAAbsoluteAddressLow,
                    });
                    return Ok(());
                }
                if opcode == 0x2A {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadHlAbsoluteAddressLow,
                    });
                    return Ok(());
                }
                if opcode == 0x22 {
                    let data = self.registers.hl;
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::StoreHlAbsoluteAddressLow { data },
                    });
                    return Ok(());
                }
                if opcode == 0x32 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::StoreAAbsoluteAddressLow,
                    });
                    return Ok(());
                }
                if opcode == 0x36 {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: next_pc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::StoreImmediateIndirectHl,
                    });
                    return Ok(());
                }
                if opcode == 0x0A {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.bc,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadAIndirectBc,
                    });
                    return Ok(());
                }
                if opcode == 0x1A {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.de,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadAIndirectDe,
                    });
                    return Ok(());
                }
                let load_indirect_hl_register = match opcode {
                    0x46 => Some(Z80Register8::B),
                    0x4E => Some(Z80Register8::C),
                    0x56 => Some(Z80Register8::D),
                    0x5E => Some(Z80Register8::E),
                    0x66 => Some(Z80Register8::H),
                    0x6E => Some(Z80Register8::L),
                    _ => None,
                };
                if let Some(register) = load_indirect_hl_register {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.hl,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadRegisterIndirectHl(register),
                    });
                    return Ok(());
                }
                if opcode == 0x7E {
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryRead(MemoryReadState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.hl,
                        phase: MemoryReadPhase::T1,
                        purpose: MemoryReadPurpose::LoadAIndirectHl,
                    });
                    return Ok(());
                }
                let store_indirect_hl_register = match opcode {
                    0x70 => Some(Z80Register8::B),
                    0x71 => Some(Z80Register8::C),
                    0x72 => Some(Z80Register8::D),
                    0x73 => Some(Z80Register8::E),
                    0x74 => Some(Z80Register8::H),
                    0x75 => Some(Z80Register8::L),
                    _ => None,
                };
                if let Some(register) = store_indirect_hl_register {
                    let data = self.registers.read_register8(register);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryWrite(MemoryWriteState {
                        transaction_id: m1.operand_transaction_id,
                        address: self.registers.hl,
                        data,
                        phase: MemoryWritePhase::T1,
                        purpose: MemoryWritePurpose::StoreRegisterIndirectHl(register),
                    });
                    return Ok(());
                }
                if matches!(opcode, 0x02 | 0x12 | 0x77) {
                    let (address, purpose) = match opcode {
                        0x02 => (self.registers.bc, MemoryWritePurpose::StoreAIndirectBc),
                        0x12 => (self.registers.de, MemoryWritePurpose::StoreAIndirectDe),
                        _ => (self.registers.hl, MemoryWritePurpose::StoreAIndirectHl),
                    };
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::MemoryWrite(MemoryWriteState {
                        transaction_id: m1.operand_transaction_id,
                        address,
                        data: self.registers.a,
                        phase: MemoryWritePhase::T1,
                        purpose,
                    });
                    return Ok(());
                }
                if let Some((destination, source)) = register_transfer_fields(opcode) {
                    // Capture the source first: H/L share storage in the HL pair.
                    let value = self.registers.read_register8(source);
                    self.registers.write_register8(destination, value);
                    self.registers.pc = next_pc;
                    self.registers.r = m1.refresh_after_m1;
                    self.execution = Execution::InstructionBoundary { opcode };
                    return Ok(());
                }
                self.registers.pc = next_pc;
                self.registers.r = m1.refresh_after_m1;
                self.execution = if opcode == 0x00 {
                    Execution::InstructionBoundary { opcode }
                } else {
                    Execution::Fault {
                        opcode,
                        address: m1.address,
                    }
                };
                if opcode != 0x00 {
                    return Err(Z80Error::UnsupportedOpcode {
                        opcode,
                        address: m1.address,
                    });
                }
                return Ok(());
            
    }

    pub fn complete_memory_read_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        let Execution::MemoryRead(mut read) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };

        match read.phase {
            MemoryReadPhase::T1 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                if let MemoryReadPurpose::DjnzDisplacement {
                    instruction_address,
                    original_b,
                    decremented_b,
                    previous_flags,
                    m1_transaction_id,
                    refresh_after_m1,
                } = read.purpose
                {
                    if self.registers.pc != instruction_address.wrapping_add(1)
                        || self.registers.read_register8(Z80Register8::B) != original_b
                        || decremented_b != original_b.wrapping_sub(1)
                        || self.architectural_state.f != previous_flags
                        || self.registers.r != refresh_after_m1
                        || m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                        || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                    {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    self.registers
                        .write_register8(Z80Register8::B, decremented_b);
                    self.registers.pc = self.registers.pc.wrapping_add(1);
                }
                read.phase = MemoryReadPhase::T2;
            }
            MemoryReadPhase::T2 | MemoryReadPhase::Wait => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(read.transaction_id),
                    observation,
                    read.phase == MemoryReadPhase::Wait,
                )?;
                let wait_asserted = observation.asserted();
                if read.phase == MemoryReadPhase::T2 {
                    read.phase = if wait_asserted {
                        MemoryReadPhase::Wait
                    } else {
                        MemoryReadPhase::T3
                    };
                } else {
                    if !wait_asserted {
                        read.phase = MemoryReadPhase::T3;
                    }
                }
            }
            MemoryReadPhase::T4 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                match read.purpose {
                    MemoryReadPurpose::IndexedCbEffectivePending {
                        context,
                        subopcode,
                        sampled_value,
                        result,
                        flags,
                        write_transaction_id,
                    } => {
                        let expected = indexed_cb_result_and_flags(
                            subopcode,
                            sampled_value,
                            context.previous_flags,
                        )
                        .ok_or(Z80Error::InvalidSnapshot)?;
                        let transaction_sequence_valid = match write_transaction_id {
                            Some(write_id) => {
                                read.transaction_id.checked_add(1) == Some(write_id)
                                    && write_id.checked_add(1) == Some(self.next_transaction_id)
                                    && expected.2
                            }
                            None => {
                                read.transaction_id.checked_add(1) == Some(self.next_transaction_id)
                                    && !expected.2
                            }
                        };
                        if context.opcode != 0xCB
                            || !indexed_memory_context_valid(
                                context,
                                self.registers,
                                self.architectural_state,
                            )
                            || read.address != context.effective_address
                            || read.transaction_id
                                != context.displacement_transaction_id.wrapping_add(2)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(2)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                            || read.phase != MemoryReadPhase::T4
                            || expected != (result, flags, write_transaction_id.is_some())
                            || !transaction_sequence_valid
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.architectural_state.f = flags;
                        if let Some(write_transaction_id) = write_transaction_id {
                            self.execution = Execution::MemoryWrite(MemoryWriteState {
                                transaction_id: write_transaction_id,
                                address: context.effective_address,
                                data: result,
                                phase: MemoryWritePhase::T1,
                                purpose: MemoryWritePurpose::IndexedCb {
                                    context,
                                    subopcode,
                                    sampled_value,
                                    result,
                                    flags,
                                },
                            });
                        } else {
                            self.execution = Execution::IndexedCbInstructionBoundary {
                                prefix: context.prefix,
                                opcode: subopcode,
                            };
                        }
                    }
                    MemoryReadPurpose::CbBitPending {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        sampled_value,
                        flags,
                    } => {
                        let (_, expected_flags) = apply_cb_bit_res_set(
                            CbBitResSetOperation::Bit((subopcode >> 3) & 0x07),
                            sampled_value,
                            previous_flags,
                        );
                        if read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2)
                                != Some(self.next_transaction_id)
                            || subopcode & 0xC7 != 0x46
                            || flags != expected_flags
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.architectural_state.f = flags;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Cb,
                            opcode: subopcode,
                        };
                    }
                    MemoryReadPurpose::CbMemoryPending {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        write_transaction_id,
                        sampled_value,
                        result,
                        flags,
                    } => {
                        let (expected_result, expected_flags) =
                            cb_memory_result_and_flags(subopcode, sampled_value, previous_flags)
                                .ok_or(Z80Error::InvalidSnapshot)?;
                        if read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2) != Some(write_transaction_id)
                            || second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                            || subopcode & 0x07 != 0x06
                            || subopcode & 0xC0 == 0x40
                            || result != expected_result
                            || flags != expected_flags
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.architectural_state.f = flags;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: original_hl,
                            data: result,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::CbMemory {
                                instruction_address,
                                subopcode,
                                original_hl,
                                previous_flags,
                                second_m1_transaction_id,
                                refresh_after_m1,
                                sampled_value,
                                result,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::IncDecIndirectHlPendingWrite {
                        is_increment,
                        original_data,
                        previous_flags,
                        result,
                        flags,
                    } => {
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.architectural_state.f = flags;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: read.address,
                            data: result,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::IncDecIndirectHl {
                                is_increment,
                                original_data,
                                previous_flags,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::IndexedIncDecPendingWrite {
                        context,
                        is_increment,
                        original_data,
                        previous_flags,
                        result,
                        flags,
                    } => {
                        let expected = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        let expected_read_transaction_id = context
                            .displacement_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || !is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
                            || is_increment != (context.opcode == 0x34)
                            || previous_flags != context.previous_flags
                            || read.phase != MemoryReadPhase::T4
                            || read.address != context.effective_address
                            || read.transaction_id != expected_read_transaction_id
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                            || expected != (result, flags)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.architectural_state.f = flags;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: context.effective_address,
                            data: result,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::IndexedIncDec {
                                context,
                                is_increment,
                                original_data,
                                previous_flags,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::ExSpHlHighPending {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        low_byte,
                        high_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if !stack_pair_prefix_matches(prefix, pair)
                            || read.address != original_sp.wrapping_add(1)
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || self.registers.sp != original_sp
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let memory_word = u16::from_le_bytes([low_byte, high_byte]);
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: original_sp,
                            data: original_hl as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::ExSpHlLow {
                                instruction_address,
                                original_sp,
                                prefix,
                                pair,
                                original_hl,
                                memory_word,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryReadPurpose::CallAddressHighPending {
                        opcode,
                        condition_taken,
                        instruction_address,
                        original_sp,
                        low_byte,
                        high_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let return_pc = instruction_address.wrapping_add(3);
                        if read.address != instruction_address.wrapping_add(2)
                            || self.registers.pc != return_pc
                            || self.registers.sp != original_sp
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        if !condition_taken {
                            self.execution = Execution::InstructionBoundary { opcode };
                            return Ok(());
                        }
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        let stack_address = original_sp.wrapping_sub(1);
                        self.registers.sp = stack_address;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: stack_address,
                            data: (return_pc >> 8) as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::CallReturnHigh {
                                opcode,
                                instruction_address,
                                original_sp,
                                return_pc,
                                target_low: low_byte,
                                target_high: high_byte,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    _ => return Err(Z80Error::InvalidSnapshot),
                }
                return Ok(());
            }
            MemoryReadPhase::T3 => {
                if input.wait_observation.is_some()
                    || input.opcode_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let sample = input.memory_sample.ok_or(Z80Error::MissingMemorySample)?;
                let expected_key = self.transaction_key(read.transaction_id);
                if sample.key() != expected_key {
                    return Err(Z80Error::WrongTransactionKey {
                        expected: expected_key,
                        received: sample.key(),
                    });
                }
                if sample.marker_id() != 0
                    || sample.boundary() != BusBoundary::MemoryReadT3
                    || sample.value() > u8::MAX as u64
                {
                    return Err(Z80Error::InvalidBusSample);
                }
                match read.purpose {
                    MemoryReadPurpose::IndexedCbEffective { context, subopcode } => {
                        if context.opcode != 0xCB
                            || !indexed_memory_context_valid(
                                context,
                                self.registers,
                                self.architectural_state,
                            )
                            || read.address != context.effective_address
                            || read.transaction_id
                                != context.displacement_transaction_id.wrapping_add(2)
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(2)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let (result, flags, writes_memory) = indexed_cb_result_and_flags(
                            subopcode,
                            sample.value() as u8,
                            context.previous_flags,
                        )
                        .ok_or(Z80Error::InvalidSnapshot)?;
                        let write_transaction_id = if writes_memory {
                            let transaction_id = self.next_transaction_id;
                            self.next_transaction_id = transaction_id
                                .checked_add(1)
                                .ok_or(Z80Error::RequestIdExhausted)?;
                            Some(transaction_id)
                        } else {
                            None
                        };
                        read.purpose = MemoryReadPurpose::IndexedCbEffectivePending {
                            context,
                            subopcode,
                            sampled_value: sample.value() as u8,
                            result,
                            flags,
                            write_transaction_id,
                        };
                        read.phase = MemoryReadPhase::T4;
                        self.execution = Execution::MemoryRead(read);
                    }
                    MemoryReadPurpose::IndexedCbDisplacement(mut context) => {
                        if context.opcode != 0xCB
                            || !indexed_memory_context_valid(
                                context,
                                self.registers,
                                self.architectural_state,
                            )
                            || read.address != context.pc_after_opcode
                            || read.transaction_id != context.displacement_transaction_id
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let displacement = sample.value() as u8 as i8;
                        context.effective_address = context
                            .index_base
                            .wrapping_add_signed(i16::from(displacement));
                        self.registers.pc = context.pc_after_opcode.wrapping_add(1);
                        self.architectural_state.wz = Some(context.effective_address);
                        let transaction_id = self.next_transaction_id;
                        self.next_transaction_id = transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id,
                            address: context.pc_after_opcode.wrapping_add(1),
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::IndexedCbOpcode(context),
                        });
                    }
                    MemoryReadPurpose::IndexedCbEffectivePending { .. } => {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    MemoryReadPurpose::IndexedCbOpcode(context) => {
                        if context.opcode != 0xCB
                            || !indexed_memory_context_valid(
                                context,
                                self.registers,
                                self.architectural_state,
                            )
                            || read.address != context.pc_after_opcode.wrapping_add(1)
                            || read.transaction_id
                                != context.displacement_transaction_id.wrapping_add(1)
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let displacement =
                            context.effective_address.wrapping_sub(context.index_base);
                        self.registers.pc = context.pc_after_opcode.wrapping_add(2);
                        self.execution = Execution::InternalTState(InternalTStateState {
                            transaction_id: read.transaction_id,
                            instruction_address: context.pc_after_opcode,
                            opcode: sample.value() as u8,
                            register_pair: Z80RegisterPair::HL,
                            index_target: Some(context.prefix),
                            source_is_index: true,
                            original_value: context.index_base,
                            source_value: Some(displacement),
                            result: context.effective_address,
                            previous_flags: context.previous_flags,
                            result_flags: context.previous_flags,
                            refresh_after_m1: context.refresh_after_m1,
                            phase: InternalTStatePhase::T12,
                        });
                    }
                    MemoryReadPurpose::IndexedDisplacement(mut context) => {
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || read.address != context.pc_after_opcode
                            || read.transaction_id != context.displacement_transaction_id
                            || context.displacement_transaction_id.checked_add(1)
                                != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let displacement = sample.value() as u8 as i8;
                        context.effective_address = context
                            .index_base
                            .wrapping_add_signed(i16::from(displacement));
                        self.registers.pc = context.pc_after_opcode.wrapping_add(1);
                        self.architectural_state.wz = Some(context.effective_address);
                        if context.opcode == 0x36 {
                            let transaction_id = self.next_transaction_id;
                            self.next_transaction_id = transaction_id
                                .checked_add(1)
                                .ok_or(Z80Error::RequestIdExhausted)?;
                            self.execution = Execution::MemoryRead(MemoryReadState {
                                transaction_id,
                                address: context.pc_after_opcode.wrapping_add(1),
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::IndexedImmediate(context),
                            });
                        } else {
                            self.execution = Execution::InternalTState(InternalTStateState {
                                transaction_id: read.transaction_id,
                                instruction_address: context.pc_after_opcode,
                                opcode: context.opcode,
                                register_pair: Z80RegisterPair::HL,
                                index_target: Some(context.prefix),
                                source_is_index: true,
                                original_value: context.index_base,
                                source_value: is_indexed_memory_alu_e4b_opcode(context.opcode)
                                    .then_some(u16::from(self.registers.a)),
                                result: context.effective_address,
                                previous_flags: context.previous_flags,
                                result_flags: context.previous_flags,
                                refresh_after_m1: context.refresh_after_m1,
                                phase: InternalTStatePhase::T12,
                            });
                        }
                    }
                    MemoryReadPurpose::IndexedImmediate(context) => {
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || read.address != context.pc_after_opcode.wrapping_add(1)
                            || read.transaction_id
                                != context.displacement_transaction_id.wrapping_add(1)
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.registers.pc = context.pc_after_opcode.wrapping_add(2);
                        self.execution = Execution::InternalTState(InternalTStateState {
                            transaction_id: read.transaction_id,
                            instruction_address: context.pc_after_opcode,
                            opcode: context.opcode,
                            register_pair: Z80RegisterPair::HL,
                            index_target: Some(context.prefix),
                            source_is_index: true,
                            original_value: context.index_base,
                            source_value: Some(sample.value() as u16),
                            result: context.effective_address,
                            previous_flags: context.previous_flags,
                            result_flags: context.previous_flags,
                            refresh_after_m1: context.refresh_after_m1,
                            phase: InternalTStatePhase::T15,
                        });
                    }
                    MemoryReadPurpose::IndexedLoad(context) => {
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || indexed_memory_load_register(context.opcode).is_none()
                            || read.address != context.effective_address
                            || read.transaction_id
                                != context.displacement_transaction_id.wrapping_add(1)
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let destination = indexed_memory_load_register(context.opcode)
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        self.registers
                            .write_register8(destination, sample.value() as u8);
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: context.prefix,
                            opcode: context.opcode,
                        };
                    }
                    MemoryReadPurpose::IndexedAlu {
                        context,
                        accumulator,
                    } => {
                        if self.registers.a != accumulator
                            || !indexed_memory_context_valid(
                                context,
                                self.registers,
                                self.architectural_state,
                            )
                            || alu8_indirect_hl_operation(context.opcode).is_none()
                            || read.address != context.effective_address
                            || read.transaction_id
                                != context.displacement_transaction_id.wrapping_add(1)
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let operation = alu8_indirect_hl_operation(context.opcode)
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        let result = apply_accumulator(
                            operation,
                            accumulator,
                            self.architectural_state.f,
                            sample.value() as u8,
                        );
                        if let Some(accumulator) = result.accumulator {
                            self.registers.a = accumulator;
                        }
                        self.architectural_state.f = result.flags;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: context.prefix,
                            opcode: context.opcode,
                        };
                    }

                    MemoryReadPurpose::EdBlockIoOutput(context) => {
                        let expected_bc =
                            (u16::from(((context.original_bc >> 8) as u8).wrapping_sub(1)) << 8)
                                | (context.original_bc & 0x00FF);
                        if !ed_block_io_context_valid(context, self.next_transaction_id)
                            || ed_block_io_is_input(context.opcode)
                            || read.address != context.original_hl
                            || read.transaction_id.checked_add(1)
                                != context.second_m1_transaction_id.checked_add(2)
                            || self.registers.pc != context.instruction_address.wrapping_add(2)
                            || self.registers.hl != context.original_hl
                            || self.registers.bc != expected_bc
                            || self.registers.a != context.original_a
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != context.previous_q
                            || self.architectural_state.wz != context.previous_wz
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let value = sample.value() as u8;
                        let Some(result) = ed_block_io_result(context, value) else {
                            return Err(Z80Error::InvalidSnapshot);
                        };
                        self.registers.hl = result.next_hl;
                        self.execution = Execution::IoWrite(IoWriteState {
                            transaction_id: context.second_m1_transaction_id + 2,
                            port_address: context.port_address,
                            data: value,
                            phase: IoCyclePhase::T1,
                            source: IoWriteSource::EdBlockIoOutput { context, value },
                        });
                    }
                    MemoryReadPurpose::EdBlockCompare {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_bc,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if !matches!(opcode, 0xA1 | 0xA9 | 0xB1 | 0xB9)
                            || read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.registers.bc != original_bc
                            || self.registers.a != original_a
                            || self.architectural_state.f != previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != previous_q
                            || self.architectural_state.wz != previous_wz
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let sampled_value = sample.value() as u8;
                        let Some((next_hl, next_bc, result_flags, repeat, result_wz)) =
                            ed_block_compare_result(EdBlockCompareOperands {
                                opcode,
                                instruction_address,
                                original_hl,
                                original_bc,
                                accumulator: original_a,
                                value: sampled_value,
                                previous_flags,
                                previous_wz,
                            })
                        else {
                            return Err(Z80Error::InvalidSnapshot);
                        };
                        self.execution =
                            Execution::EdBlockCompareInternal(EdBlockCompareInternalState {
                                transaction_id: second_m1_transaction_id,
                                instruction_address,
                                opcode,
                                original_hl,
                                original_bc,
                                original_a,
                                previous_flags,
                                previous_q,
                                previous_wz,
                                sampled_value,
                                next_hl,
                                next_bc,
                                result_flags,
                                result_wz,
                                repeat,
                                refresh_after_m1,
                                stage: EdBlockCompareInternalStage::CompareTail,
                                remaining_tstates: 5,
                            });
                    }
                    MemoryReadPurpose::EdBlockTransfer {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_de,
                        original_bc,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        second_m1_transaction_id,
                        write_transaction_id,
                        refresh_after_m1,
                    } => {
                        if !matches!(opcode, 0xA0 | 0xA8 | 0xB0 | 0xB8)
                            || read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.registers.de != original_de
                            || self.registers.bc != original_bc
                            || self.registers.a != original_a
                            || self.architectural_state.f != previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != previous_q
                            || self.architectural_state.wz != previous_wz
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2) != Some(write_transaction_id)
                            || second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let sampled_value = sample.value() as u8;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: original_de,
                            data: sampled_value,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::EdBlockTransfer {
                                instruction_address,
                                opcode,
                                original_hl,
                                original_de,
                                original_bc,
                                original_a,
                                previous_flags,
                                previous_q,
                                previous_wz,
                                sampled_value,
                                second_m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryReadPurpose::EdNibbleRotate {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if !matches!(opcode, 0x67 | 0x6F)
                            || read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.registers.a != original_a
                            || self.architectural_state.f != previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != previous_q
                            || self.architectural_state.wz != previous_wz
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let sampled_value = sample.value() as u8;
                        let (result_a, result_memory, result_flags) = ed_nibble_rotate_result(
                            opcode,
                            original_a,
                            sampled_value,
                            previous_flags,
                        )
                        .ok_or(Z80Error::InvalidSnapshot)?;
                        self.execution = Execution::EdNibbleRotate(EdNibbleRotateState {
                            transaction_id: second_m1_transaction_id,
                            instruction_address,
                            opcode,
                            original_hl,
                            original_a,
                            previous_flags,
                            previous_q,
                            previous_wz,
                            sampled_value,
                            result_a,
                            result_memory,
                            result_flags,
                            refresh_after_m1,
                            remaining_tstates: 4,
                        });
                    }
                    MemoryReadPurpose::CbBitPending { .. }
                    | MemoryReadPurpose::CbMemoryPending { .. } => {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    MemoryReadPurpose::CbBit {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2)
                                != Some(self.next_transaction_id)
                            || subopcode & 0xC7 != 0x46
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let sampled_value = sample.value() as u8;
                        let (_, flags) = apply_cb_bit_res_set(
                            CbBitResSetOperation::Bit((subopcode >> 3) & 0x07),
                            sampled_value,
                            previous_flags,
                        );
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read.transaction_id,
                            address: read.address,
                            phase: MemoryReadPhase::T4,
                            purpose: MemoryReadPurpose::CbBitPending {
                                instruction_address,
                                subopcode,
                                original_hl,
                                previous_flags,
                                second_m1_transaction_id,
                                refresh_after_m1,
                                sampled_value,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::CbMemory {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        write_transaction_id,
                    } => {
                        if read.address != original_hl
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || second_m1_transaction_id.checked_add(2) != Some(write_transaction_id)
                            || second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                            || subopcode & 0x07 != 0x06
                            || subopcode & 0xC0 == 0x40
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let sampled_value = sample.value() as u8;
                        let (result, flags) =
                            cb_memory_result_and_flags(subopcode, sampled_value, previous_flags)
                                .ok_or(Z80Error::InvalidSnapshot)?;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read.transaction_id,
                            address: read.address,
                            phase: MemoryReadPhase::T4,
                            purpose: MemoryReadPurpose::CbMemoryPending {
                                instruction_address,
                                subopcode,
                                original_hl,
                                previous_flags,
                                second_m1_transaction_id,
                                refresh_after_m1,
                                write_transaction_id,
                                sampled_value,
                                result,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::LoadRegisterImmediate(register) => {
                        self.registers
                            .write_register8(register, sample.value() as u8);
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::InstructionBoundary {
                            opcode: register.immediate_load_opcode(),
                        };
                    }
                    MemoryReadPurpose::LoadIndexHalfImmediate { prefix, field } => {
                        write_indexed_half_register(
                            field,
                            sample.value() as u8,
                            prefix,
                            &mut self.registers,
                            &mut self.architectural_state,
                        );
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix,
                            opcode: if field == 4 { 0x26 } else { 0x2E },
                        };
                    }

                    MemoryReadPurpose::Alu8Immediate { opcode } => {
                        let operation =
                            alu8_immediate_operation(opcode).ok_or(Z80Error::InvalidSnapshot)?;
                        let result = apply_accumulator(
                            operation,
                            self.registers.a,
                            self.architectural_state.f,
                            sample.value() as u8,
                        );
                        if let Some(accumulator) = result.accumulator {
                            self.registers.a = accumulator;
                        }
                        self.architectural_state.f = result.flags;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::InstructionBoundary { opcode };
                    }
                    MemoryReadPurpose::Alu8IndirectHl { opcode } => {
                        let operation =
                            alu8_indirect_hl_operation(opcode).ok_or(Z80Error::InvalidSnapshot)?;
                        let result = apply_accumulator(
                            operation,
                            self.registers.a,
                            self.architectural_state.f,
                            sample.value() as u8,
                        );
                        if let Some(accumulator) = result.accumulator {
                            self.registers.a = accumulator;
                        }
                        self.architectural_state.f = result.flags;
                        self.execution = Execution::InstructionBoundary { opcode };
                    }
                    MemoryReadPurpose::IncDecIndirectHl { is_increment } => {
                        let original_data = sample.value() as u8;
                        let previous_flags = self.architectural_state.f;
                        let (result, flags) = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read.transaction_id,
                            address: read.address,
                            phase: MemoryReadPhase::T4,
                            purpose: MemoryReadPurpose::IncDecIndirectHlPendingWrite {
                                is_increment,
                                original_data,
                                previous_flags,
                                result,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::IndexedIncDec {
                        context,
                        is_increment,
                    } => {
                        let expected_read_transaction_id = context
                            .displacement_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || !is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
                            || is_increment != (context.opcode == 0x34)
                            || read.address != context.effective_address
                            || read.transaction_id != expected_read_transaction_id
                            || read.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let original_data = sample.value() as u8;
                        let previous_flags = self.architectural_state.f;
                        let (result, flags) = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read.transaction_id,
                            address: read.address,
                            phase: MemoryReadPhase::T4,
                            purpose: MemoryReadPurpose::IndexedIncDecPendingWrite {
                                context,
                                is_increment,
                                original_data,
                                previous_flags,
                                result,
                                flags,
                            },
                        });
                    }
                    MemoryReadPurpose::IncDecIndirectHlPendingWrite { .. }
                    | MemoryReadPurpose::IndexedIncDecPendingWrite { .. } => {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    MemoryReadPurpose::LoadRegisterPairImmediateLow(register) => {
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadRegisterPairImmediateHigh {
                                register,
                                low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::LoadRegisterPairImmediateHigh { register, low_byte } => {
                        let value = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        self.registers.write_register_pair(register, value);
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::InstructionBoundary {
                            opcode: register.immediate_load_opcode(),
                        };
                    }
                    MemoryReadPurpose::LoadIndexPairImmediateLow {
                        prefix,
                        instruction_address,
                        original_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let current_index = match prefix {
                            M1Prefix::IndexIx => self.architectural_state.ix,
                            M1Prefix::IndexIy => self.architectural_state.iy,
                            _ => return Err(Z80Error::InvalidSnapshot),
                        };
                        if read.address != instruction_address.wrapping_add(2)
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || current_index != original_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadIndexPairImmediateHigh {
                                prefix,
                                instruction_address,
                                original_value,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                                low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::LoadIndexPairImmediateHigh {
                        prefix,
                        instruction_address,
                        original_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        low_byte,
                    } => {
                        let current_index = match prefix {
                            M1Prefix::IndexIx => self.architectural_state.ix,
                            M1Prefix::IndexIy => self.architectural_state.iy,
                            _ => return Err(Z80Error::InvalidSnapshot),
                        };
                        if read.address != instruction_address.wrapping_add(3)
                            || self.registers.pc != instruction_address.wrapping_add(3)
                            || current_index != original_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let value = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        match prefix {
                            M1Prefix::IndexIx => self.architectural_state.ix = value,
                            M1Prefix::IndexIy => self.architectural_state.iy = value,
                            _ => return Err(Z80Error::InvalidSnapshot),
                        }
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix,
                            opcode: 0x21,
                        };
                    }
                    MemoryReadPurpose::JumpImmediateLow {
                        instruction_address,
                        opcode,
                        condition_taken,
                    } => {
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::JumpImmediateHigh {
                                instruction_address,
                                opcode,
                                condition_taken,
                                low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::JumpImmediateHigh {
                        opcode,
                        condition_taken,
                        low_byte,
                        ..
                    } => {
                        let target = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        if condition_taken {
                            self.registers.pc = target;
                        } else {
                            self.registers.pc = self.registers.pc.wrapping_add(1);
                        }
                        self.execution = Execution::InstructionBoundary { opcode };
                    }
                    MemoryReadPurpose::CallAddressLow {
                        opcode,
                        condition_taken,
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != instruction_address.wrapping_add(1)
                            || self.registers.pc != instruction_address.wrapping_add(1)
                            || self.registers.sp != original_sp
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::CallAddressHigh {
                                opcode,
                                condition_taken,
                                instruction_address,
                                original_sp,
                                low_byte: sample.value() as u8,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryReadPurpose::CallAddressHigh {
                        opcode,
                        condition_taken,
                        instruction_address,
                        original_sp,
                        low_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != instruction_address.wrapping_add(2)
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.sp != original_sp
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_byte = sample.value() as u8;
                        self.registers.pc = instruction_address.wrapping_add(3);
                        read.phase = MemoryReadPhase::T4;
                        read.purpose = MemoryReadPurpose::CallAddressHighPending {
                            opcode,
                            condition_taken,
                            instruction_address,
                            original_sp,
                            low_byte,
                            high_byte,
                            previous_flags,
                            m1_transaction_id,
                            refresh_after_m1,
                        };
                        self.execution = Execution::MemoryRead(read);
                    }
                    MemoryReadPurpose::ReturnLow {
                        opcode,
                        prefix,
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != original_sp
                            || self.registers.pc != instruction_address.wrapping_add(1)
                            || self.registers.sp != original_sp
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let low_byte = sample.value() as u8;
                        self.registers.sp = self.registers.sp.wrapping_add(1);
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.sp,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::ReturnHigh {
                                opcode,
                                prefix,
                                instruction_address,
                                original_sp,
                                low_byte,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryReadPurpose::ReturnHigh {
                        opcode,
                        prefix,
                        instruction_address,
                        original_sp,
                        low_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != original_sp.wrapping_add(1)
                            || self.registers.pc != instruction_address.wrapping_add(1)
                            || self.registers.sp != original_sp.wrapping_add(1)
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        if prefix == M1Prefix::Ed && opcode & 0xC7 != 0x45 {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_byte = sample.value() as u8;
                        self.registers.sp = self.registers.sp.wrapping_add(1);
                        self.registers.pc = u16::from_le_bytes([low_byte, high_byte]);
                        if prefix == M1Prefix::Ed {
                            // RETN and RETI encodings share the IFF1 <- IFF2
                            // restore; daisy-chain notification is a peripheral concern.
                            self.architectural_state.iff1 = self.architectural_state.iff2;
                            self.execution =
                                Execution::PrefixedInstructionBoundary { prefix, opcode };
                        } else {
                            self.execution = Execution::InstructionBoundary { opcode };
                        }
                    }
                    MemoryReadPurpose::PopLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if !stack_pair_prefix_valid(prefix, pair, pair.pop_opcode(), false)
                            || read.address != original_sp
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || self.registers.sp != original_sp
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_pair_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let low_byte = sample.value() as u8;
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.sp = original_sp.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.sp,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::PopHigh {
                                instruction_address,
                                original_sp,
                                prefix,
                                pair,
                                original_pair_value,
                                low_byte,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryReadPurpose::PopHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_pair_value,
                        low_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if !stack_pair_prefix_valid(prefix, pair, pair.pop_opcode(), false)
                            || read.address != original_sp.wrapping_add(1)
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || self.registers.sp != original_sp.wrapping_add(1)
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_pair_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_byte = sample.value() as u8;
                        self.registers.sp = original_sp.wrapping_add(2);
                        write_stack_pair(
                            &mut self.registers,
                            &mut self.architectural_state,
                            pair,
                            u16::from_le_bytes([low_byte, high_byte]),
                        );
                        self.execution = match prefix {
                            None => Execution::InstructionBoundary {
                                opcode: pair.pop_opcode(),
                            },
                            Some(prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy)) => {
                                Execution::PrefixedInstructionBoundary {
                                    prefix,
                                    opcode: pair.pop_opcode(),
                                }
                            }
                            Some(_) => return Err(Z80Error::InvalidSnapshot),
                        };
                    }
                    MemoryReadPurpose::CallAddressHighPending { .. } => {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    MemoryReadPurpose::DjnzDisplacement {
                        instruction_address,
                        original_b,
                        decremented_b,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.registers.read_register8(Z80Register8::B) != decremented_b
                            || decremented_b != original_b.wrapping_sub(1)
                            || self.architectural_state.f != previous_flags
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let displacement = sample.value() as u8 as i8;
                        let sequential_pc = self.registers.pc;
                        let target_pc = sequential_pc.wrapping_add(displacement as i16 as u16);
                        if decremented_b == 0 {
                            self.execution = Execution::InstructionBoundary { opcode: 0x10 };
                        } else {
                            self.execution = Execution::DjnzTaken(DjnzTakenState {
                                transaction_id: m1_transaction_id,
                                instruction_address,
                                displacement,
                                target_pc,
                                decremented_b,
                                previous_flags,
                                refresh_after_m1,
                                phase: InternalTStatePhase::T9,
                            });
                        }
                    }
                    MemoryReadPurpose::RelativeJumpDisplacement {
                        instruction_address,
                        opcode,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.architectural_state.f != previous_flags {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let displacement = sample.value() as u8 as i8;
                        let sequential_pc = self.registers.pc.wrapping_add(1);
                        let target_pc = sequential_pc.wrapping_add(displacement as i16 as u16);
                        let condition_taken = opcode == 0x18
                            || relative_jump_condition(opcode, previous_flags) == Some(true);
                        self.registers.pc = sequential_pc;
                        if condition_taken {
                            self.execution = Execution::RelativeJump(RelativeJumpState {
                                transaction_id: m1_transaction_id,
                                instruction_address,
                                opcode,
                                displacement,
                                target_pc,
                                previous_flags: self.architectural_state.f,
                                refresh_after_m1,
                                phase: InternalTStatePhase::T8,
                            });
                        } else {
                            self.execution = Execution::InstructionBoundary { opcode };
                        }
                    }
                    MemoryReadPurpose::LoadAAbsoluteAddressLow => {
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadAAbsoluteAddressHigh {
                                low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::LoadAAbsoluteAddressHigh { low_byte } => {
                        let address = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        let data_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = data_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: data_read_transaction_id,
                            address,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadAAbsolute { address },
                        });
                    }
                    MemoryReadPurpose::LoadAAbsolute { .. } => {
                        self.registers.a = sample.value() as u8;
                        self.execution = Execution::InstructionBoundary { opcode: 0x3A };
                    }
                    MemoryReadPurpose::LoadHlAbsoluteAddressLow => {
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadHlAbsoluteAddressHigh {
                                low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::LoadHlAbsoluteAddressHigh { low_byte } => {
                        let address = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        let data_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = data_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: data_read_transaction_id,
                            address,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadHlAbsoluteLow { address },
                        });
                    }
                    MemoryReadPurpose::LoadHlAbsoluteLow { address } => {
                        let high_data_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_data_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_data_transaction_id,
                            address: address.wrapping_add(1),
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::LoadHlAbsoluteHigh {
                                address,
                                low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::LoadHlAbsoluteHigh { low_byte, .. } => {
                        self.registers.hl = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        self.execution = Execution::InstructionBoundary { opcode: 0x2A };
                    }
                    MemoryReadPurpose::StoreHlAbsoluteAddressLow { data } => {
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::StoreHlAbsoluteAddressHigh {
                                low_byte: sample.value() as u8,
                                data,
                            },
                        });
                    }
                    MemoryReadPurpose::StoreHlAbsoluteAddressHigh { low_byte, data } => {
                        let address = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address,
                            data: data as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::StoreHlAbsoluteLow {
                                address,
                                high_byte: (data >> 8) as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::AbsolutePairAddressLow(transfer) => {
                        if !absolute_pair_transfer_valid(transfer)
                            || read.address != transfer.instruction_address.wrapping_add(2)
                            || self.registers.pc != transfer.instruction_address.wrapping_add(2)
                            || read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                transfer.pair,
                            ) != transfer.pair_value
                            || self.architectural_state.f != transfer.previous_flags
                            || self.registers.r != transfer.refresh_after_m1
                            || transfer.second_m1_transaction_id.checked_add(1)
                                != Some(read.transaction_id)
                            || transfer.second_m1_transaction_id.checked_add(2)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::AbsolutePairAddressHigh {
                                transfer,
                                low_address_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::AbsolutePairAddressHigh {
                        transfer,
                        low_address_byte,
                    } => {
                        if !absolute_pair_transfer_valid(transfer)
                            || read.address != transfer.instruction_address.wrapping_add(3)
                            || self.registers.pc != transfer.instruction_address.wrapping_add(3)
                            || read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                transfer.pair,
                            ) != transfer.pair_value
                            || self.architectural_state.f != transfer.previous_flags
                            || self.registers.r != transfer.refresh_after_m1
                            || transfer.second_m1_transaction_id.checked_add(2)
                                != Some(read.transaction_id)
                            || transfer.second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let address = u16::from_le_bytes([low_address_byte, sample.value() as u8]);
                        let next_transaction_id = self.next_transaction_id;
                        let following_transaction_id = next_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = following_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = match transfer.direction {
                            AbsolutePairDirection::Load => Execution::MemoryRead(MemoryReadState {
                                transaction_id: next_transaction_id,
                                address,
                                phase: MemoryReadPhase::T1,
                                purpose: MemoryReadPurpose::AbsolutePairLoadLow {
                                    transfer,
                                    address,
                                },
                            }),
                            AbsolutePairDirection::Store => {
                                Execution::MemoryWrite(MemoryWriteState {
                                    transaction_id: next_transaction_id,
                                    address,
                                    data: transfer.pair_value as u8,
                                    phase: MemoryWritePhase::T1,
                                    purpose: MemoryWritePurpose::AbsolutePairStoreLow {
                                        transfer,
                                        address,
                                        high_byte: (transfer.pair_value >> 8) as u8,
                                    },
                                })
                            }
                        };
                    }
                    MemoryReadPurpose::AbsolutePairLoadLow { transfer, address } => {
                        if !absolute_pair_transfer_valid(transfer)
                            || transfer.direction != AbsolutePairDirection::Load
                            || read.address != address
                            || self.registers.pc != transfer.instruction_address.wrapping_add(4)
                            || read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                transfer.pair,
                            ) != transfer.pair_value
                            || self.architectural_state.f != transfer.previous_flags
                            || self.registers.r != transfer.refresh_after_m1
                            || transfer.second_m1_transaction_id.checked_add(3)
                                != Some(read.transaction_id)
                            || transfer.second_m1_transaction_id.checked_add(4)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_data_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_data_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_data_transaction_id,
                            address: address.wrapping_add(1),
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::AbsolutePairLoadHigh {
                                transfer,
                                address,
                                low_data_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::AbsolutePairLoadHigh {
                        transfer,
                        address,
                        low_data_byte,
                    } => {
                        if !absolute_pair_transfer_valid(transfer)
                            || transfer.direction != AbsolutePairDirection::Load
                            || read.address != address.wrapping_add(1)
                            || self.registers.pc != transfer.instruction_address.wrapping_add(4)
                            || read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                transfer.pair,
                            ) != transfer.pair_value
                            || self.architectural_state.f != transfer.previous_flags
                            || self.registers.r != transfer.refresh_after_m1
                            || transfer.second_m1_transaction_id.checked_add(4)
                                != Some(read.transaction_id)
                            || transfer.second_m1_transaction_id.checked_add(5)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        write_absolute_register_pair(
                            &mut self.registers,
                            &mut self.architectural_state,
                            transfer.pair,
                            u16::from_le_bytes([low_data_byte, sample.value() as u8]),
                        );
                        if matches!(transfer.prefix, M1Prefix::IndexIx | M1Prefix::IndexIy) {
                            // OBSERVATION: V1 records WZ/MEMPTR as address+1 for DD/FD
                            // absolute index-pair transfers; ZiLOG does not specify this latch.
                            self.architectural_state.wz = Some(address.wrapping_add(1));
                        }
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: transfer.prefix,
                            opcode: transfer.opcode,
                        };
                    }
                    MemoryReadPurpose::StoreAAbsoluteAddressLow => {
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: self.registers.pc,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::StoreAAbsoluteAddressHigh {
                                low_byte: sample.value() as u8,
                                data: self.registers.a,
                            },
                        });
                    }
                    MemoryReadPurpose::StoreAAbsoluteAddressHigh { low_byte, data } => {
                        let address = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address,
                            data,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::StoreAAbsolute,
                        });
                    }
                    MemoryReadPurpose::StoreImmediateIndirectHl => {
                        let write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: write_transaction_id,
                            address: self.registers.hl,
                            data: sample.value() as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::StoreImmediateIndirectHl,
                        });
                    }
                    MemoryReadPurpose::LoadRegisterIndirectHl(register) => {
                        self.registers
                            .write_register8(register, sample.value() as u8);
                        self.execution = Execution::InstructionBoundary {
                            opcode: register.indirect_hl_load_opcode(),
                        };
                    }
                    MemoryReadPurpose::LoadAIndirectBc => {
                        self.registers.a = sample.value() as u8;
                        self.execution = Execution::InstructionBoundary { opcode: 0x0A };
                    }
                    MemoryReadPurpose::LoadAIndirectDe => {
                        self.registers.a = sample.value() as u8;
                        self.execution = Execution::InstructionBoundary { opcode: 0x1A };
                    }
                    MemoryReadPurpose::LoadAIndirectHl => {
                        self.registers.a = sample.value() as u8;
                        self.execution = Execution::InstructionBoundary { opcode: 0x7E };
                    }
                    MemoryReadPurpose::ExSpHlLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.registers.pc
                            != instruction_address.wrapping_add(if prefix.is_some() {
                                2
                            } else {
                                1
                            })
                            || self.registers.sp != original_sp
                            || !stack_pair_prefix_matches(prefix, pair)
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_read_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_read_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_read_transaction_id,
                            address: original_sp.wrapping_add(1),
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::ExSpHlHigh {
                                instruction_address,
                                original_sp,
                                prefix,
                                pair,
                                original_hl,
                                low_byte: sample.value() as u8,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryReadPurpose::ExSpHlHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        low_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.registers.pc
                            != instruction_address.wrapping_add(if prefix.is_some() {
                                2
                            } else {
                                1
                            })
                            || self.registers.sp != original_sp
                            || !stack_pair_prefix_matches(prefix, pair)
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(read.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        // The read M-cycle lasts four T-states. Keep its
                        // transaction open through the non-sampling T4 tail.
                        read.purpose = MemoryReadPurpose::ExSpHlHighPending {
                            instruction_address,
                            original_sp,
                            prefix,
                            pair,
                            original_hl,
                            low_byte,
                            high_byte: sample.value() as u8,
                            previous_flags,
                            m1_transaction_id,
                            refresh_after_m1,
                        };
                        read.phase = MemoryReadPhase::T4;
                        self.execution = Execution::MemoryRead(read);
                    }
                    MemoryReadPurpose::ExSpHlHighPending { .. } => {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    MemoryReadPurpose::InterruptMode2VectorLow { context } => {
                        let expected_sp = context.original_registers.sp.wrapping_sub(2);
                        if !interrupt_mode2_context_valid(context, self.registers, self.architectural_state, expected_sp)
                            || read.address != context.vector_table_address
                            || read.transaction_id != context.m1_transaction_id.wrapping_add(3)
                            || self.next_transaction_id != context.m1_transaction_id.wrapping_add(4)
                            || sample.value() > u8::MAX as u64
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_transaction_id = self.next_transaction_id;
                        let following_transaction_id = high_transaction_id.checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = following_transaction_id;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: high_transaction_id,
                            address: context.vector_table_address.wrapping_add(1),
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::InterruptMode2VectorHigh {
                                context, low_byte: sample.value() as u8,
                            },
                        });
                    }
                    MemoryReadPurpose::InterruptMode2VectorHigh { context, low_byte } => {
                        let expected_sp = context.original_registers.sp.wrapping_sub(2);
                        if !interrupt_mode2_context_valid(context, self.registers, self.architectural_state, expected_sp)
                            || read.address != context.vector_table_address.wrapping_add(1)
                            || read.transaction_id != context.m1_transaction_id.wrapping_add(4)
                            || self.next_transaction_id != context.m1_transaction_id.wrapping_add(5)
                            || sample.value() > u8::MAX as u64
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.registers.pc = u16::from_le_bytes([low_byte, sample.value() as u8]);
                        self.execution = Execution::InstructionBoundary { opcode: 0xFF };
                    }
                    MemoryReadPurpose::IoPortImmediate {
                        direction,
                        high_address,
                        output_data,
                    } => {
                        let low_address = sample.value() as u8;
                        let port_address = (u16::from(high_address) << 8) | u16::from(low_address);
                        let io_transaction_id = self.next_transaction_id;
                        let next_transaction_id = io_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = match (direction, output_data) {
                            (IoPortDirection::InputAccumulator, None) => {
                                Execution::IoRead(IoReadState {
                                    transaction_id: io_transaction_id,
                                    port_address,
                                    phase: IoCyclePhase::T1,
                                    source: IoReadSource::ImmediateAccumulator,
                                    previous_flags: self.architectural_state.f,
                                })
                            }
                            (IoPortDirection::OutputAccumulator, Some(data)) => {
                                Execution::IoWrite(IoWriteState {
                                    transaction_id: io_transaction_id,
                                    port_address,
                                    data,
                                    phase: IoCyclePhase::T1,
                                    source: IoWriteSource::ImmediateAccumulator,
                                })
                            }
                            _ => return Err(Z80Error::InvalidSnapshot),
                        };
                    }
                }
                return Ok(());
            }
        }

        self.execution = Execution::MemoryRead(read);
        Ok(())
    }

    /// Complete one I/O-read T-state.
    ///
    /// The I/O M-cycle always contains T1, T2, one automatic TW, and T3.
    /// External WAIT sampled at T2 or any TW can add further TwExternal states.
    /// The input byte is sampled only at T3 using the approved R1 inference.
    pub fn complete_io_read_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        let Execution::IoRead(mut read) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };

        match read.phase {
            IoCyclePhase::T1 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                read.phase = IoCyclePhase::T2;
            }
            IoCyclePhase::T2 => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(read.transaction_id),
                    observation,
                    false,
                )?;
                read.phase = IoCyclePhase::TwAutomatic;
            }
            IoCyclePhase::TwAutomatic => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(read.transaction_id),
                    observation,
                    true,
                )?;
                read.phase = if observation.asserted() {
                    IoCyclePhase::TwExternal
                } else {
                    IoCyclePhase::T3
                };
            }
            IoCyclePhase::TwExternal => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(read.transaction_id),
                    observation,
                    true,
                )?;
                if !observation.asserted() {
                    read.phase = IoCyclePhase::T3;
                }
            }
            IoCyclePhase::T3 => {
                if input.wait_observation.is_some()
                    || input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let sample = input.io_sample.ok_or(Z80Error::MissingIoSample)?;
                let expected_key = self.transaction_key(read.transaction_id);
                if sample.key() != expected_key {
                    return Err(Z80Error::WrongTransactionKey {
                        expected: expected_key,
                        received: sample.key(),
                    });
                }
                if sample.marker_id() != 0
                    || sample.boundary() != BusBoundary::IoReadT3Inference
                    || sample.value() > u8::MAX as u64
                {
                    return Err(Z80Error::InvalidBusSample);
                }
                let value = sample.value() as u8;
                match read.source {
                    IoReadSource::EdBlockIoInput(context) => {
                        let expected_bc =
                            (u16::from(((context.original_bc >> 8) as u8).wrapping_sub(1)) << 8)
                                | (context.original_bc & 0x00FF);
                        if !ed_block_io_context_valid(context, self.next_transaction_id)
                            || !ed_block_io_is_input(context.opcode)
                            || read.port_address != context.port_address
                            || read.transaction_id.checked_add(1)
                                != context.second_m1_transaction_id.checked_add(2)
                            || self.registers.pc != context.instruction_address.wrapping_add(2)
                            || self.registers.hl != context.original_hl
                            || self.registers.bc != expected_bc
                            || self.registers.a != context.original_a
                            || self.registers.r != context.refresh_after_m1
                            || read.previous_flags != context.previous_flags
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != context.previous_q
                            || self.architectural_state.wz != context.previous_wz
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: context.second_m1_transaction_id + 2,
                            address: context.original_hl,
                            data: value,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::EdBlockIoInput { context, value },
                        });
                    }
                    IoReadSource::ImmediateAccumulator => {
                        self.registers.a = value;
                        self.execution = Execution::InstructionBoundary { opcode: 0xDB };
                    }
                    IoReadSource::Register(register) => {
                        self.registers.write_register8(register, value);
                        self.architectural_state.f = ed_in_flags(value, read.previous_flags);
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode: read.source.instruction_opcode(),
                        };
                    }
                    IoReadSource::EdDiscard(context) => {
                        if read.port_address != self.registers.bc
                            || read.transaction_id
                                != context.second_m1_transaction_id.wrapping_add(1)
                            || self.registers.pc != context.instruction_address.wrapping_add(2)
                            || self.registers.r != context.refresh_after_m1
                            || read.previous_flags != context.previous_flags
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.q != context.previous_q
                            || self.architectural_state.q_previous != context.previous_q_previous
                            || self.architectural_state.wz != context.previous_wz
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let flags = ed_in_flags(value, read.previous_flags);
                        self.architectural_state.f = flags;
                        self.architectural_state.q_previous = context.previous_q;
                        self.architectural_state.q = Some(flags);
                        self.architectural_state.wz = Some(read.port_address.wrapping_add(1));
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode: 0x70,
                        };
                    }
                }
                return Ok(());
            }
        }

        self.execution = Execution::IoRead(read);
        Ok(())
    }

    /// Complete one I/O-write T-state using the operation-local completion receipt.
    ///
    /// The receipt boundary is a CPU/bridge rendezvous, not a physical device
    /// edge, T3 latch, or WR-deassertion claim. The adapter/ledger validates the
    /// opaque authorization and exact transaction descriptor before issuing it.
    pub fn complete_io_write_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        let Execution::IoWrite(mut write) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };

        match write.phase {
            IoCyclePhase::T1 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                write.phase = IoCyclePhase::T2;
            }
            IoCyclePhase::T2 => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(write.transaction_id),
                    observation,
                    false,
                )?;
                write.phase = IoCyclePhase::TwAutomatic;
            }
            IoCyclePhase::TwAutomatic => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(write.transaction_id),
                    observation,
                    true,
                )?;
                write.phase = if observation.asserted() {
                    IoCyclePhase::TwExternal
                } else {
                    IoCyclePhase::T3
                };
            }
            IoCyclePhase::TwExternal => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(write.transaction_id),
                    observation,
                    true,
                )?;
                if !observation.asserted() {
                    write.phase = IoCyclePhase::T3;
                }
            }
            IoCyclePhase::T3 => {
                if input.wait_observation.is_some()
                    || input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let receipt = input.io_commit.ok_or(Z80Error::MissingIoCommit)?;
                let expected_key = self.transaction_key(write.transaction_id);
                if receipt.key() != expected_key {
                    return Err(Z80Error::WrongTransactionKey {
                        expected: expected_key,
                        received: receipt.key(),
                    });
                }
                if receipt.marker_id() != 0
                    || receipt.boundary() != BusBoundary::IoWriteOperationCompletion
                {
                    return Err(Z80Error::InvalidIoCommit);
                }
                if let IoWriteSource::EdZero(context) = write.source {
                    if write.port_address != self.registers.bc
                        || write.transaction_id != context.second_m1_transaction_id.wrapping_add(1)
                        || self.registers.pc != context.instruction_address.wrapping_add(2)
                        || self.registers.r != context.refresh_after_m1
                        || write.data != 0
                        || self.architectural_state.f != context.previous_flags
                        || self.architectural_state.q != context.previous_q
                        || self.architectural_state.q_previous != context.previous_q_previous
                        || self.architectural_state.wz != context.previous_wz
                    {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    self.architectural_state.wz = Some(write.port_address.wrapping_add(1));
                    self.execution = Execution::PrefixedInstructionBoundary {
                        prefix: M1Prefix::Ed,
                        opcode: 0x71,
                    };
                } else if let IoWriteSource::EdBlockIoOutput { context, value } = write.source {
                    let Some(result) = ed_block_io_result(context, value) else {
                        return Err(Z80Error::InvalidSnapshot);
                    };
                    if !ed_block_io_context_valid(context, self.next_transaction_id)
                        || ed_block_io_is_input(context.opcode)
                        || write.port_address != context.port_address
                        || write.data != value
                        || write.transaction_id != context.second_m1_transaction_id.wrapping_add(2)
                        || self.registers.pc != context.instruction_address.wrapping_add(2)
                        || self.registers.hl != result.next_hl
                        || self.registers.bc != result.next_bc
                        || self.registers.a != context.original_a
                        || self.registers.r != context.refresh_after_m1
                        || self.architectural_state.f != context.previous_flags
                        || self.architectural_state.q != Some(0)
                        || self.architectural_state.q_previous != context.previous_q
                        || self.architectural_state.wz != context.previous_wz
                    {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    self.architectural_state.f = result.flags;
                    self.architectural_state.q = Some(result.flags);
                    self.architectural_state.wz = Some(result.wz);
                    if result.repeat {
                        self.registers.pc = context.instruction_address;
                        self.execution =
                            Execution::EdBlockIoRepeatInternal(EdBlockIoRepeatInternalState {
                                transaction_id: context.second_m1_transaction_id,
                                context,
                                value,
                                next_hl: result.next_hl,
                                next_bc: result.next_bc,
                                result_flags: result.flags,
                                result_wz: result.wz,
                                remaining_tstates: 5,
                            });
                    } else {
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode: context.opcode,
                        };
                    }
                } else {
                    self.execution = Execution::InstructionBoundary {
                        opcode: write.source.instruction_opcode(),
                    };
                }
                return Ok(());
            }
        }

        self.execution = Execution::IoWrite(write);
        Ok(())
    }

    /// Complete a memory-write T-state; the device effect must already have been
    /// committed by the bus ledger at the WR deactivation boundary in T3.
    pub fn complete_memory_write_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        let Execution::MemoryWrite(mut write) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };

        match write.phase {
            MemoryWritePhase::T1 => {
                if input != Z80TStateInput::default() {
                    return Err(Z80Error::UnexpectedInput);
                }
                write.phase = MemoryWritePhase::T2;
            }
            MemoryWritePhase::T2 | MemoryWritePhase::Wait => {
                if input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.memory_commit.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let observation = input
                    .wait_observation
                    .ok_or(Z80Error::MissingWaitObservation)?;
                validate_wait_observation(
                    self.transaction_key(write.transaction_id),
                    observation,
                    write.phase == MemoryWritePhase::Wait,
                )?;
                if write.phase == MemoryWritePhase::T2 {
                    write.phase = if observation.asserted() {
                        MemoryWritePhase::Wait
                    } else {
                        MemoryWritePhase::T3
                    };
                } else if !observation.asserted() {
                    write.phase = MemoryWritePhase::T3;
                }
            }
            MemoryWritePhase::T3 => {
                if input.wait_observation.is_some()
                    || input.opcode_sample.is_some()
                    || input.memory_sample.is_some()
                    || input.io_sample.is_some()
                    || input.io_commit.is_some()
                {
                    return Err(Z80Error::UnexpectedInput);
                }
                let receipt = input.memory_commit.ok_or(Z80Error::MissingMemoryCommit)?;
                if receipt.key() != self.transaction_key(write.transaction_id) {
                    return Err(Z80Error::WrongTransactionKey {
                        expected: self.transaction_key(write.transaction_id),
                        received: receipt.key(),
                    });
                }
                if receipt.marker_id() != 0
                    || receipt.boundary() != BusBoundary::MemoryWriteWrDeassert
                {
                    return Err(Z80Error::InvalidMemoryCommit);
                }
                match write.purpose {
                    MemoryWritePurpose::IndexedCb {
                        context,
                        subopcode,
                        sampled_value,
                        result,
                        flags,
                    } => {
                        let expected = indexed_cb_result_and_flags(
                            subopcode,
                            sampled_value,
                            context.previous_flags,
                        )
                        .ok_or(Z80Error::InvalidSnapshot)?;
                        if context.opcode != 0xCB
                            || !indexed_memory_context_valid(
                                context,
                                self.registers,
                                self.architectural_state,
                            )
                            || !expected.2
                            || expected.0 != result
                            || expected.1 != flags
                            || write.address != context.effective_address
                            || write.data != result
                            || write.transaction_id
                                != context.displacement_transaction_id.wrapping_add(3)
                            || write.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(2)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        if let Some(destination) = indexed_cb_destination(subopcode) {
                            self.registers.write_register8(destination, result);
                        }
                        self.execution = Execution::IndexedCbInstructionBoundary {
                            prefix: context.prefix,
                            opcode: subopcode,
                        };
                    }
                    MemoryWritePurpose::IndexedStore {
                        context,
                        value,
                        immediate,
                    } => {
                        let expected_tx = context
                            .displacement_transaction_id
                            .checked_add(if immediate { 2 } else { 1 })
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        let expected_pc =
                            context
                                .pc_after_opcode
                                .wrapping_add(if immediate { 2 } else { 1 });
                        let source_valid = if immediate {
                            context.opcode == 0x36
                        } else {
                            indexed_memory_store_register(context.opcode).is_some_and(|register| {
                                self.registers.read_register8(register) == value
                            })
                        };
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || immediate != (context.opcode == 0x36)
                            || !source_valid
                            || write.address != context.effective_address
                            || write.data != value
                            || write.transaction_id != expected_tx
                            || write.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != expected_pc
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: context.prefix,
                            opcode: context.opcode,
                        };
                    }
                    MemoryWritePurpose::IndexedIncDec {
                        context,
                        is_increment,
                        original_data,
                        previous_flags,
                        flags,
                    } => {
                        let (expected_data, expected_flags) = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        let expected_tx = context
                            .displacement_transaction_id
                            .checked_add(2)
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        if !indexed_memory_context_valid(
                            context,
                            self.registers,
                            self.architectural_state,
                        ) || !is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
                            || is_increment != (context.opcode == 0x34)
                            || previous_flags != context.previous_flags
                            || expected_data != write.data
                            || expected_flags != flags
                            || write.address != context.effective_address
                            || write.transaction_id != expected_tx
                            || write.transaction_id.checked_add(1) != Some(self.next_transaction_id)
                            || self.registers.pc != context.pc_after_opcode.wrapping_add(1)
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != flags
                            || self.architectural_state.wz != Some(context.effective_address)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: context.prefix,
                            opcode: context.opcode,
                        };
                    }

                    MemoryWritePurpose::EdBlockIoInput { context, value } => {
                        let Some(result) = ed_block_io_result(context, value) else {
                            return Err(Z80Error::InvalidSnapshot);
                        };
                        let expected_bc = result.next_bc;
                        if !ed_block_io_context_valid(context, self.next_transaction_id)
                            || !ed_block_io_is_input(context.opcode)
                            || write.address != context.original_hl
                            || write.data != value
                            || write.transaction_id
                                != context.second_m1_transaction_id.wrapping_add(2)
                            || self.registers.pc != context.instruction_address.wrapping_add(2)
                            || self.registers.hl != context.original_hl
                            || self.registers.bc != expected_bc
                            || self.registers.a != context.original_a
                            || self.registers.r != context.refresh_after_m1
                            || self.architectural_state.f != context.previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != context.previous_q
                            || self.architectural_state.wz != context.previous_wz
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.registers.hl = result.next_hl;
                        self.architectural_state.f = result.flags;
                        self.architectural_state.q = Some(result.flags);
                        self.architectural_state.wz = Some(result.wz);
                        if result.repeat {
                            self.registers.pc = context.instruction_address;
                            self.execution =
                                Execution::EdBlockIoRepeatInternal(EdBlockIoRepeatInternalState {
                                    transaction_id: context.second_m1_transaction_id,
                                    context,
                                    value,
                                    next_hl: result.next_hl,
                                    next_bc: result.next_bc,
                                    result_flags: result.flags,
                                    result_wz: result.wz,
                                    remaining_tstates: 5,
                                });
                        } else {
                            self.execution = Execution::PrefixedInstructionBoundary {
                                prefix: M1Prefix::Ed,
                                opcode: context.opcode,
                            };
                        }
                    }
                    MemoryWritePurpose::EdBlockTransfer {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_de,
                        original_bc,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        sampled_value,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let Some((next_hl, next_de, next_bc, result_flags, repeat, result_wz)) =
                            ed_block_transfer_result(EdBlockTransferOperands {
                                opcode,
                                instruction_address,
                                original_hl,
                                original_de,
                                original_bc,
                                accumulator: original_a,
                                value: sampled_value,
                                previous_flags,
                                previous_wz,
                            })
                        else {
                            return Err(Z80Error::InvalidSnapshot);
                        };
                        if write.address != original_de
                            || write.data != sampled_value
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.registers.de != original_de
                            || self.registers.bc != original_bc
                            || self.registers.a != original_a
                            || self.architectural_state.f != previous_flags
                            || self.architectural_state.q != Some(0)
                            || self.architectural_state.q_previous != previous_q
                            || self.architectural_state.wz != previous_wz
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(2) != Some(write.transaction_id)
                            || second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution =
                            Execution::EdBlockTransferInternal(EdBlockTransferInternalState {
                                transaction_id: second_m1_transaction_id,
                                instruction_address,
                                opcode,
                                original_hl,
                                original_de,
                                original_bc,
                                original_a,
                                previous_flags,
                                previous_q,
                                previous_wz,
                                sampled_value,
                                next_hl,
                                next_de,
                                next_bc,
                                result_flags,
                                result_wz,
                                repeat,
                                refresh_after_m1,
                                stage: EdBlockTransferInternalStage::WriteTail,
                                remaining_tstates: 2,
                            });
                    }
                    MemoryWritePurpose::EdNibbleRotate {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_a,
                        previous_flags,
                        previous_q,
                        sampled_value,
                        result_a,
                        result_memory,
                        flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected = ed_nibble_rotate_result(
                            opcode,
                            original_a,
                            sampled_value,
                            previous_flags,
                        );
                        if expected != Some((result_a, result_memory, flags))
                            || write.address != original_hl
                            || write.data != result_memory
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.registers.a != result_a
                            || self.architectural_state.f != flags
                            || self.architectural_state.q != Some(flags)
                            || self.architectural_state.q_previous != previous_q
                            || self.architectural_state.wz != Some(original_hl.wrapping_add(1))
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(2) != Some(write.transaction_id)
                            || second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode,
                        };
                    }
                    MemoryWritePurpose::StoreHlAbsoluteLow { address, high_byte } => {
                        let next_transaction_id = self.next_transaction_id;
                        let following_transaction_id = next_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = following_transaction_id;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: next_transaction_id,
                            address: address.wrapping_add(1),
                            data: high_byte,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::StoreHlAbsoluteHigh {
                                address,
                                low_byte: write.data,
                            },
                        });
                    }
                    MemoryWritePurpose::AbsolutePairStoreLow {
                        transfer,
                        address,
                        high_byte,
                    } => {
                        if !absolute_pair_transfer_valid(transfer)
                            || transfer.direction != AbsolutePairDirection::Store
                            || write.address != address
                            || write.data != transfer.pair_value as u8
                            || high_byte != (transfer.pair_value >> 8) as u8
                            || self.registers.pc != transfer.instruction_address.wrapping_add(4)
                            || read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                transfer.pair,
                            ) != transfer.pair_value
                            || self.architectural_state.f != transfer.previous_flags
                            || self.registers.r != transfer.refresh_after_m1
                            || transfer.second_m1_transaction_id.checked_add(3)
                                != Some(write.transaction_id)
                            || transfer.second_m1_transaction_id.checked_add(4)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: high_write_transaction_id,
                            address: address.wrapping_add(1),
                            data: high_byte,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::AbsolutePairStoreHigh {
                                transfer,
                                address,
                                low_byte: write.data,
                            },
                        });
                    }
                    MemoryWritePurpose::AbsolutePairStoreHigh {
                        transfer,
                        address,
                        low_byte,
                    } => {
                        if !absolute_pair_transfer_valid(transfer)
                            || transfer.direction != AbsolutePairDirection::Store
                            || write.address != address.wrapping_add(1)
                            || write.data != (transfer.pair_value >> 8) as u8
                            || low_byte != transfer.pair_value as u8
                            || self.registers.pc != transfer.instruction_address.wrapping_add(4)
                            || read_absolute_register_pair(
                                &self.registers,
                                &self.architectural_state,
                                transfer.pair,
                            ) != transfer.pair_value
                            || self.architectural_state.f != transfer.previous_flags
                            || self.registers.r != transfer.refresh_after_m1
                            || transfer.second_m1_transaction_id.checked_add(4)
                                != Some(write.transaction_id)
                            || transfer.second_m1_transaction_id.checked_add(5)
                                != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        if matches!(transfer.prefix, M1Prefix::IndexIx | M1Prefix::IndexIy) {
                            // OBSERVATION: V1 records WZ/MEMPTR as address+1 for DD/FD
                            // absolute index-pair transfers; ZiLOG does not specify this latch.
                            self.architectural_state.wz = Some(address.wrapping_add(1));
                        }
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: transfer.prefix,
                            opcode: transfer.opcode,
                        };
                    }
                    MemoryWritePurpose::ExSpHlLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        memory_word,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.registers.sp != original_sp
                            || write.address != original_sp
                            || write.data != original_hl as u8
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || !stack_pair_prefix_matches(prefix, pair)
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(3) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(4) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = high_write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: high_write_transaction_id,
                            address: original_sp.wrapping_add(1),
                            data: (original_hl >> 8) as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::ExSpHlHigh {
                                instruction_address,
                                original_sp,
                                prefix,
                                pair,
                                original_hl,
                                memory_word,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryWritePurpose::ExSpHlHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        memory_word,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.registers.sp != original_sp
                            || write.address != original_sp.wrapping_add(1)
                            || write.data != (original_hl >> 8) as u8
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || !stack_pair_prefix_matches(prefix, pair)
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != original_hl
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(4) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(5) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::ExSpHl(ExSpHlState {
                            transaction_id: m1_transaction_id,
                            instruction_address,
                            original_sp,
                            prefix,
                            pair,
                            original_hl,
                            memory_word,
                            previous_flags,
                            refresh_after_m1,
                            phase: InternalTStatePhase::T12,
                        });
                    }
                    MemoryWritePurpose::CallReturnHigh {
                        opcode,
                        instruction_address,
                        original_sp,
                        return_pc,
                        target_low,
                        target_high,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if self.registers.sp != original_sp.wrapping_sub(1)
                            || write.address != self.registers.sp
                            || write.data != (return_pc >> 8) as u8
                            || return_pc != instruction_address.wrapping_add(3)
                            || self.registers.pc != return_pc
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(3) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(4) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let next_stack_pointer = self.registers.sp.wrapping_sub(1);
                        let next_transaction_id = self.next_transaction_id;
                        let following_transaction_id = next_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = following_transaction_id;
                        self.registers.sp = next_stack_pointer;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: next_transaction_id,
                            address: next_stack_pointer,
                            data: return_pc as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::CallReturnLow {
                                opcode,
                                instruction_address,
                                original_sp,
                                return_pc,
                                target_low,
                                target_high,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryWritePurpose::InterruptMode2ReturnHigh { context } => {
                        let original_sp = context.original_registers.sp;
                        let expected_address = original_sp.wrapping_sub(1);
                        if !interrupt_mode2_context_valid(context, self.registers, self.architectural_state, expected_address)
                            || write.address != expected_address
                            || write.data != (context.original_registers.pc >> 8) as u8
                            || write.transaction_id != context.m1_transaction_id.wrapping_add(1)
                            || self.next_transaction_id != context.m1_transaction_id.wrapping_add(2)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let low_transaction_id = self.next_transaction_id;
                        let following_transaction_id = low_transaction_id.checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        let low_address = original_sp.wrapping_sub(2);
                        self.next_transaction_id = following_transaction_id;
                        self.registers.sp = low_address;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: low_transaction_id,
                            address: low_address,
                            data: context.original_registers.pc as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::InterruptMode2ReturnLow { context },
                        });
                    }
                    MemoryWritePurpose::InterruptMode2ReturnLow { context } => {
                        let original_sp = context.original_registers.sp;
                        let expected_address = original_sp.wrapping_sub(2);
                        if !interrupt_mode2_context_valid(context, self.registers, self.architectural_state, expected_address)
                            || write.address != expected_address
                            || write.data != context.original_registers.pc as u8
                            || write.transaction_id != context.m1_transaction_id.wrapping_add(2)
                            || self.next_transaction_id != context.m1_transaction_id.wrapping_add(3)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let read_transaction_id = self.next_transaction_id;
                        let following_transaction_id = read_transaction_id.checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = following_transaction_id;
                        self.execution = Execution::MemoryRead(MemoryReadState {
                            transaction_id: read_transaction_id,
                            address: context.vector_table_address,
                            phase: MemoryReadPhase::T1,
                            purpose: MemoryReadPurpose::InterruptMode2VectorLow { context },
                        });
                    }
                    MemoryWritePurpose::RstReturnHigh {
                        opcode,
                        instruction_address,
                        original_sp,
                        return_pc,
                        target_pc,
                        is_nmi,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_return_pc = if is_nmi {
                            instruction_address
                        } else {
                            instruction_address.wrapping_add(1)
                        };
                        let expected_target_pc = if is_nmi {
                            0x0066
                        } else {
                            u16::from(opcode & 0x38)
                        };
                        let opcode_valid = if is_nmi {
                            opcode == 0xFF
                        } else {
                            opcode & 0xC7 == 0xC7
                        };
                        if self.registers.sp != original_sp.wrapping_sub(1)
                            || write.address != self.registers.sp
                            || write.data != (return_pc >> 8) as u8
                            || !opcode_valid
                            || return_pc != expected_return_pc
                            || target_pc != expected_target_pc
                            || self.registers.pc != return_pc
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                            || (is_nmi && self.architectural_state.iff1)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let next_stack_pointer = self.registers.sp.wrapping_sub(1);
                        let next_transaction_id = self.next_transaction_id;
                        let following_transaction_id = next_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = following_transaction_id;
                        self.registers.sp = next_stack_pointer;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: next_transaction_id,
                            address: next_stack_pointer,
                            data: return_pc as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::RstReturnLow {
                                opcode,
                                instruction_address,
                                original_sp,
                                return_pc,
                                target_pc,
                                is_nmi,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryWritePurpose::RstReturnLow {
                        opcode,
                        instruction_address,
                        original_sp,
                        return_pc,
                        target_pc,
                        is_nmi,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_return_pc = if is_nmi {
                            instruction_address
                        } else {
                            instruction_address.wrapping_add(1)
                        };
                        let expected_target_pc = if is_nmi {
                            0x0066
                        } else {
                            u16::from(opcode & 0x38)
                        };
                        let opcode_valid = if is_nmi {
                            opcode == 0xFF
                        } else {
                            opcode & 0xC7 == 0xC7
                        };
                        if self.registers.sp != original_sp.wrapping_sub(2)
                            || write.address != self.registers.sp
                            || write.data != return_pc as u8
                            || !opcode_valid
                            || return_pc != expected_return_pc
                            || target_pc != expected_target_pc
                            || self.registers.pc != return_pc
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                            || (is_nmi && self.architectural_state.iff1)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.registers.pc = target_pc;
                        self.execution = if is_nmi {
                            Execution::Ready
                        } else {
                            Execution::InstructionBoundary { opcode }
                        };
                    }
                    MemoryWritePurpose::PushHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_address = original_sp.wrapping_sub(1);
                        if !stack_pair_prefix_valid(prefix, pair, pair.push_opcode(), true)
                            || self.registers.sp != expected_address
                            || write.address != expected_address
                            || write.data != (pair_value >> 8) as u8
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != pair_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(1) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(2) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let low_write_transaction_id = self.next_transaction_id;
                        let next_transaction_id = low_write_transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::RequestIdExhausted)?;
                        self.next_transaction_id = next_transaction_id;
                        let stack_address = expected_address.wrapping_sub(1);
                        self.registers.sp = stack_address;
                        self.execution = Execution::MemoryWrite(MemoryWriteState {
                            transaction_id: low_write_transaction_id,
                            address: stack_address,
                            data: pair_value as u8,
                            phase: MemoryWritePhase::T1,
                            purpose: MemoryWritePurpose::PushLow {
                                instruction_address,
                                original_sp,
                                prefix,
                                pair,
                                pair_value,
                                previous_flags,
                                m1_transaction_id,
                                refresh_after_m1,
                            },
                        });
                    }
                    MemoryWritePurpose::PushLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_address = original_sp.wrapping_sub(2);
                        if !stack_pair_prefix_valid(prefix, pair, pair.push_opcode(), true)
                            || self.registers.sp != expected_address
                            || write.address != expected_address
                            || write.data != pair_value as u8
                            || self.registers.pc
                                != instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != pair_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = match prefix {
                            None => Execution::InstructionBoundary {
                                opcode: pair.push_opcode(),
                            },
                            Some(prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy)) => {
                                Execution::PrefixedInstructionBoundary {
                                    prefix,
                                    opcode: pair.push_opcode(),
                                }
                            }
                            Some(_) => return Err(Z80Error::InvalidSnapshot),
                        };
                    }
                    MemoryWritePurpose::CallReturnLow {
                        opcode,
                        instruction_address,
                        original_sp,
                        return_pc,
                        target_low,
                        target_high,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let target_pc = u16::from_le_bytes([target_low, target_high]);
                        if self.registers.sp != original_sp.wrapping_sub(2)
                            || write.address != self.registers.sp
                            || write.data != return_pc as u8
                            || return_pc != instruction_address.wrapping_add(3)
                            || self.registers.pc != return_pc
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(4) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(5) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.registers.pc = target_pc;
                        self.execution = Execution::InstructionBoundary { opcode };
                    }
                    MemoryWritePurpose::CbMemory {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        sampled_value,
                        result,
                        flags,
                    } => {
                        let expected =
                            cb_memory_result_and_flags(subopcode, sampled_value, previous_flags)
                                .ok_or(Z80Error::InvalidSnapshot)?;
                        if write.address != original_hl
                            || write.data != result
                            || expected != (result, flags)
                            || self.registers.pc != instruction_address.wrapping_add(2)
                            || self.registers.hl != original_hl
                            || self.architectural_state.f != flags
                            || self.registers.r != refresh_after_m1
                            || second_m1_transaction_id.checked_add(2) != Some(write.transaction_id)
                            || second_m1_transaction_id.checked_add(3)
                                != Some(self.next_transaction_id)
                            || subopcode & 0x07 != 0x06
                            || subopcode & 0xC0 == 0x40
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Cb,
                            opcode: subopcode,
                        };
                    }
                    _ => {
                        self.execution = Execution::InstructionBoundary {
                            opcode: write.purpose.opcode(),
                        };
                    }
                }
                return Ok(());
            }
        }

        self.execution = Execution::MemoryWrite(write);
        Ok(())
    }

    /// Complete one CPU-local internal T-state. No bus token, WAIT sample, or
    /// device transaction is accepted for this obligation.
    pub fn complete_internal_tstate(&mut self, input: Z80TStateInput) -> Result<(), Z80Error> {
        if let Execution::EdBlockIoInitialInternal(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if !ed_block_io_initial_state_valid(
                state.into(),
                self.registers,
                self.architectural_state,
                self.next_transaction_id,
            ) {
                return Err(Z80Error::InvalidSnapshot);
            }
            let context = state.context;
            self.registers.bc = (u16::from(((context.original_bc >> 8) as u8).wrapping_sub(1))
                << 8)
                | (context.original_bc & 0x00FF);
            if ed_block_io_is_input(context.opcode) {
                self.execution = Execution::IoRead(IoReadState {
                    transaction_id: context.second_m1_transaction_id + 1,
                    port_address: context.port_address,
                    phase: IoCyclePhase::T1,
                    source: IoReadSource::EdBlockIoInput(context),
                    previous_flags: context.previous_flags,
                });
            } else {
                self.execution = Execution::MemoryRead(MemoryReadState {
                    transaction_id: context.second_m1_transaction_id + 1,
                    address: context.original_hl,
                    phase: MemoryReadPhase::T1,
                    purpose: MemoryReadPurpose::EdBlockIoOutput(context),
                });
            }
            return Ok(());
        }

        if let Execution::EdBlockIoRepeatInternal(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if !ed_block_io_repeat_state_valid(
                state.into(),
                self.registers,
                self.architectural_state,
                self.next_transaction_id,
            ) {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.remaining_tstates > 1 {
                state.remaining_tstates -= 1;
                self.execution = Execution::EdBlockIoRepeatInternal(state);
            } else {
                self.execution = Execution::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode: state.context.opcode,
                };
            }
            return Ok(());
        }

        if let Execution::EdBlockCompareInternal(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if !ed_block_compare_internal_state_valid(
                state.into(),
                self.registers,
                self.architectural_state,
                self.next_transaction_id,
            ) {
                return Err(Z80Error::InvalidSnapshot);
            }
            match state.stage {
                EdBlockCompareInternalStage::CompareTail => {
                    if state.remaining_tstates > 1 {
                        state.remaining_tstates -= 1;
                        self.execution = Execution::EdBlockCompareInternal(state);
                    } else {
                        self.registers.hl = state.next_hl;
                        self.registers.bc = state.next_bc;
                        self.architectural_state.f = state.result_flags;
                        self.architectural_state.q = Some(state.result_flags);
                        self.architectural_state.wz = state.result_wz;
                        if state.repeat {
                            self.registers.pc = state.instruction_address;
                            state.stage = EdBlockCompareInternalStage::RepeatInternal;
                            state.remaining_tstates = 5;
                            self.execution = Execution::EdBlockCompareInternal(state);
                        } else {
                            self.execution = Execution::PrefixedInstructionBoundary {
                                prefix: M1Prefix::Ed,
                                opcode: state.opcode,
                            };
                        }
                    }
                }
                EdBlockCompareInternalStage::RepeatInternal => {
                    if state.remaining_tstates > 1 {
                        state.remaining_tstates -= 1;
                        self.execution = Execution::EdBlockCompareInternal(state);
                    } else {
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode: state.opcode,
                        };
                    }
                }
            }
            return Ok(());
        }

        if let Execution::EdBlockTransferInternal(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if !ed_block_transfer_internal_state_valid(
                state.into(),
                self.registers,
                self.architectural_state,
                self.next_transaction_id,
            ) {
                return Err(Z80Error::InvalidSnapshot);
            }
            match state.stage {
                EdBlockTransferInternalStage::WriteTail => {
                    if state.remaining_tstates > 1 {
                        state.remaining_tstates -= 1;
                        self.execution = Execution::EdBlockTransferInternal(state);
                    } else {
                        self.registers.hl = state.next_hl;
                        self.registers.de = state.next_de;
                        self.registers.bc = state.next_bc;
                        self.architectural_state.f = state.result_flags;
                        self.architectural_state.q = Some(state.result_flags);
                        self.architectural_state.wz = state.result_wz;
                        if state.repeat {
                            self.registers.pc = state.instruction_address;
                            state.stage = EdBlockTransferInternalStage::RepeatInternal;
                            state.remaining_tstates = 5;
                            self.execution = Execution::EdBlockTransferInternal(state);
                        } else {
                            self.execution = Execution::PrefixedInstructionBoundary {
                                prefix: M1Prefix::Ed,
                                opcode: state.opcode,
                            };
                        }
                    }
                }
                EdBlockTransferInternalStage::RepeatInternal => {
                    if state.remaining_tstates > 1 {
                        state.remaining_tstates -= 1;
                        self.execution = Execution::EdBlockTransferInternal(state);
                    } else {
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode: state.opcode,
                        };
                    }
                }
            }
            return Ok(());
        }

        if let Execution::EdNibbleRotate(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            let expected = ed_nibble_rotate_result(
                state.opcode,
                state.original_a,
                state.sampled_value,
                state.previous_flags,
            );
            if self.architectural_state.halted
                || expected != Some((state.result_a, state.result_memory, state.result_flags))
                || !matches!(state.opcode, 0x67 | 0x6F)
                || self.registers.pc != state.instruction_address.wrapping_add(2)
                || self.registers.hl != state.original_hl
                || self.registers.a != state.original_a
                || self.architectural_state.f != state.previous_flags
                || self.architectural_state.q != Some(0)
                || self.architectural_state.q_previous != state.previous_q
                || self.architectural_state.wz != state.previous_wz
                || self.registers.r != state.refresh_after_m1
                || state.remaining_tstates == 0
                || state.remaining_tstates > 4
                || ed_nibble_rotate_phase(state.remaining_tstates).is_none()
                || state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.remaining_tstates > 1 {
                state.remaining_tstates -= 1;
                self.execution = Execution::EdNibbleRotate(state);
            } else {
                let write_transaction_id = self.next_transaction_id;
                let next_transaction_id = write_transaction_id
                    .checked_add(1)
                    .ok_or(Z80Error::RequestIdExhausted)?;
                self.next_transaction_id = next_transaction_id;
                self.registers.a = state.result_a;
                self.architectural_state.f = state.result_flags;
                self.architectural_state.q = Some(state.result_flags);
                // OBSERVATION: V1 and its RRD/RLD MEMPTR probes set WZ to HL+1.
                // ZiLOG documents the instruction but not this internal latch.
                self.architectural_state.wz = Some(state.original_hl.wrapping_add(1));
                self.execution = Execution::MemoryWrite(MemoryWriteState {
                    transaction_id: write_transaction_id,
                    address: state.original_hl,
                    data: state.result_memory,
                    phase: MemoryWritePhase::T1,
                    purpose: MemoryWritePurpose::EdNibbleRotate {
                        instruction_address: state.instruction_address,
                        opcode: state.opcode,
                        original_hl: state.original_hl,
                        original_a: state.original_a,
                        previous_flags: state.previous_flags,
                        previous_q: state.previous_q,
                        sampled_value: state.sampled_value,
                        result_a: state.result_a,
                        result_memory: state.result_memory,
                        flags: state.result_flags,
                        second_m1_transaction_id: state.transaction_id,
                        refresh_after_m1: state.refresh_after_m1,
                    },
                });
            }
            return Ok(());
        }

        if let Execution::EdLoadSpecialRegister(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            let target_value =
                match state.target {
                    EdLoadSpecialRegisterTarget::I
                    | EdLoadSpecialRegisterTarget::AccumulatorFromI => self.registers.i,
                    EdLoadSpecialRegisterTarget::R
                    | EdLoadSpecialRegisterTarget::AccumulatorFromR => self.registers.r,
                };
            if self.architectural_state.halted
                || ed_load_special_register_target(state.opcode) != Some(state.target)
                || state.phase != InternalTStatePhase::T5
                || self.registers.pc != state.instruction_address.wrapping_add(2)
                || self.registers.a != state.source_a
                || target_value != state.original_target_value
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || state.transaction_id.checked_add(1) != Some(self.next_transaction_id)
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            match state.target {
                EdLoadSpecialRegisterTarget::I => self.registers.i = state.source_a,
                EdLoadSpecialRegisterTarget::R => self.registers.r = state.source_a,
                EdLoadSpecialRegisterTarget::AccumulatorFromI
                | EdLoadSpecialRegisterTarget::AccumulatorFromR => {
                    let value = state.original_target_value;
                    self.registers.a = value;
                    let mut flags = (state.previous_flags & 0x01) | (value & 0xA8);
                    if value == 0 {
                        flags |= 0x40;
                    }
                    if self.architectural_state.iff2 {
                        flags |= 0x04;
                    }
                    self.architectural_state.f = flags;
                }
            }
            self.execution = Execution::PrefixedInstructionBoundary {
                prefix: M1Prefix::Ed,
                opcode: state.opcode,
            };
            return Ok(());
        }

        if let Execution::ExSpHl(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if self.registers.pc
                != state
                    .instruction_address
                    .wrapping_add(if state.prefix.is_some() { 2 } else { 1 })
                || self.registers.sp != state.original_sp
                || !stack_pair_prefix_matches(state.prefix, state.pair)
                || read_stack_pair(&self.registers, &self.architectural_state, state.pair)
                    != state.original_hl
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            match state.phase {
                InternalTStatePhase::T12 => {
                    if state.transaction_id.checked_add(5) != Some(self.next_transaction_id) {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    state.phase = InternalTStatePhase::T13;
                    self.execution = Execution::ExSpHl(state);
                }
                InternalTStatePhase::T13 => {
                    if state.transaction_id.checked_add(5) != Some(self.next_transaction_id) {
                        return Err(Z80Error::InvalidSnapshot);
                    }
                    write_stack_pair(
                        &mut self.registers,
                        &mut self.architectural_state,
                        state.pair,
                        state.memory_word,
                    );
                    // OBSERVATION: the isolated V1 Z80 sets WZ/MEMPTR to the
                    // exchanged word. ZiLOG does not specify this internal latch.
                    self.architectural_state.wz = Some(state.memory_word);
                    self.execution = match state.prefix {
                        None => Execution::InstructionBoundary { opcode: 0xE3 },
                        Some(prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy)) => {
                            Execution::PrefixedInstructionBoundary {
                                prefix,
                                opcode: 0xE3,
                            }
                        }
                        Some(_) => return Err(Z80Error::InvalidSnapshot),
                    };
                }
                _ => return Err(Z80Error::InvalidSnapshot),
            }
            return Ok(());
        }

        if let Execution::InterruptMode2PreWrite(state) = self.execution {
            let context = state.context;
            let original_sp = context.original_registers.sp;
            if input != Z80TStateInput::default()
                || state.transaction_id != context.m1_transaction_id
                || !interrupt_mode2_context_valid(context, self.registers, self.architectural_state, original_sp)
                || state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || state.transaction_id.checked_add(5).is_none()
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            let address = original_sp.wrapping_sub(1);
            self.registers.sp = address;
            self.execution = Execution::MemoryWrite(MemoryWriteState {
                transaction_id: state.transaction_id.wrapping_add(1),
                address,
                data: (context.original_registers.pc >> 8) as u8,
                phase: MemoryWritePhase::T1,
                purpose: MemoryWritePurpose::InterruptMode2ReturnHigh { context },
            });
            return Ok(());
        }

        if let Execution::RstPreWrite(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            let write_transaction_id = state
                .transaction_id
                .checked_add(1)
                .ok_or(Z80Error::RequestIdExhausted)?;
            let expected_return_pc = if state.is_nmi {
                state.instruction_address
            } else {
                state.instruction_address.wrapping_add(1)
            };
            let expected_target_pc = if state.is_nmi {
                0x0066
            } else {
                u16::from(state.opcode & 0x38)
            };
            let opcode_valid = if state.is_nmi {
                state.opcode == 0xFF
            } else {
                state.opcode & 0xC7 == 0xC7
            };
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || write_transaction_id.checked_add(1) != Some(self.next_transaction_id)
                || !opcode_valid
                || state.return_pc != expected_return_pc
                || state.target_pc != expected_target_pc
                || self.registers.pc != state.return_pc
                || self.registers.sp != state.original_sp
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || (state.is_nmi && self.architectural_state.iff1)
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            let return_pc = state.return_pc;
            let target_pc = state.target_pc;
            let stack_address = state.original_sp.wrapping_sub(1);
            self.registers.sp = stack_address;
            self.execution = Execution::MemoryWrite(MemoryWriteState {
                transaction_id: write_transaction_id,
                address: stack_address,
                data: (return_pc >> 8) as u8,
                phase: MemoryWritePhase::T1,
                purpose: MemoryWritePurpose::RstReturnHigh {
                    opcode: state.opcode,
                    instruction_address: state.instruction_address,
                    original_sp: state.original_sp,
                    return_pc,
                    target_pc,
                    is_nmi: state.is_nmi,
                    previous_flags: state.previous_flags,
                    m1_transaction_id: state.transaction_id,
                    refresh_after_m1: state.refresh_after_m1,
                },
            });
            return Ok(());
        }

        if let Execution::PushPreWrite(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            let write_transaction_id = state
                .transaction_id
                .checked_add(1)
                .ok_or(Z80Error::RequestIdExhausted)?;
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || write_transaction_id.checked_add(1) != Some(self.next_transaction_id)
                || !stack_pair_prefix_valid(state.prefix, state.pair, state.opcode, true)
                || self.registers.pc
                    != state
                        .instruction_address
                        .wrapping_add(if state.prefix.is_some() { 2 } else { 1 })
                || self.registers.sp != state.original_sp
                || read_stack_pair(&self.registers, &self.architectural_state, state.pair)
                    != state.pair_value
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            let stack_address = state.original_sp.wrapping_sub(1);
            self.registers.sp = stack_address;
            self.execution = Execution::MemoryWrite(MemoryWriteState {
                transaction_id: write_transaction_id,
                address: stack_address,
                data: (state.pair_value >> 8) as u8,
                phase: MemoryWritePhase::T1,
                purpose: MemoryWritePurpose::PushHigh {
                    instruction_address: state.instruction_address,
                    original_sp: state.original_sp,
                    prefix: state.prefix,
                    pair: state.pair,
                    pair_value: state.pair_value,
                    previous_flags: state.previous_flags,
                    m1_transaction_id: state.transaction_id,
                    refresh_after_m1: state.refresh_after_m1,
                },
            });
            return Ok(());
        }

        if let Execution::DjnzPreRead(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || self.registers.pc != state.instruction_address.wrapping_add(1)
                || self.registers.read_register8(Z80Register8::B) != state.original_b
                || state.decremented_b != state.original_b.wrapping_sub(1)
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            self.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: state.transaction_id + 1,
                address: self.registers.pc,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::DjnzDisplacement {
                    instruction_address: state.instruction_address,
                    original_b: state.original_b,
                    decremented_b: state.decremented_b,
                    previous_flags: state.previous_flags,
                    m1_transaction_id: state.transaction_id,
                    refresh_after_m1: state.refresh_after_m1,
                },
            });
            return Ok(());
        }

        if let Execution::LdSpHl(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            let index_form = matches!(state.prefix, M1Prefix::IndexIx | M1Prefix::IndexIy);
            let source_value = match state.prefix {
                M1Prefix::Base => self.registers.hl,
                M1Prefix::IndexIx => self.architectural_state.ix,
                M1Prefix::IndexIy => self.architectural_state.iy,
                M1Prefix::Ed | M1Prefix::Cb => return Err(Z80Error::InvalidSnapshot),
            };
            let expected_pc =
                state
                    .instruction_address
                    .wrapping_add(if index_form { 2 } else { 1 });
            let (first_phase, final_phase) = if index_form {
                (InternalTStatePhase::T9, InternalTStatePhase::T10)
            } else {
                (InternalTStatePhase::T5, InternalTStatePhase::T6)
            };
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || state.opcode != 0xF9
                || self.registers.pc != expected_pc
                || source_value != state.original_hl
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || (state.phase != first_phase && state.phase != final_phase)
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.phase == first_phase {
                state.phase = final_phase;
                self.execution = Execution::LdSpHl(state);
            } else {
                self.registers.sp = state.original_hl;
                self.execution = if index_form {
                    Execution::PrefixedInstructionBoundary {
                        prefix: state.prefix,
                        opcode: state.opcode,
                    }
                } else {
                    Execution::InstructionBoundary {
                        opcode: state.opcode,
                    }
                };
            }
            return Ok(());
        }

        if let Execution::RetCcTakenPreRead(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || self.registers.pc != state.instruction_address.wrapping_add(1)
                || self.registers.sp != state.original_sp
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || state.opcode & 0xC7 != 0xC0
                || jump_condition(state.opcode, state.previous_flags) != Some(true)
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            self.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: state.transaction_id + 1,
                address: state.original_sp,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::ReturnLow {
                    opcode: state.opcode,
                    prefix: M1Prefix::Base,
                    instruction_address: state.instruction_address,
                    original_sp: state.original_sp,
                    previous_flags: state.previous_flags,
                    m1_transaction_id: state.transaction_id,
                    refresh_after_m1: state.refresh_after_m1,
                },
            });
            return Ok(());
        }

        if let Execution::RetCcNotTaken(state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || self.registers.pc != state.instruction_address.wrapping_add(1)
                || self.registers.sp != state.original_sp
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || state.opcode & 0xC7 != 0xC0
                || jump_condition(state.opcode, state.previous_flags) != Some(false)
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            self.execution = Execution::InstructionBoundary {
                opcode: state.opcode,
            };
            return Ok(());
        }

        if let Execution::DjnzTaken(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || self.registers.pc != state.instruction_address.wrapping_add(2)
                || state.target_pc
                    != self
                        .registers
                        .pc
                        .wrapping_add(state.displacement as i16 as u16)
                || self.registers.read_register8(Z80Register8::B) != state.decremented_b
                || state.decremented_b == 0
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || !matches!(
                    state.phase,
                    InternalTStatePhase::T9
                        | InternalTStatePhase::T10
                        | InternalTStatePhase::T11
                        | InternalTStatePhase::T12
                        | InternalTStatePhase::T13
                )
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.phase == InternalTStatePhase::T13 {
                self.registers.pc = state.target_pc;
                self.execution = Execution::InstructionBoundary { opcode: 0x10 };
            } else {
                state.phase =
                    next_internal_tstate_phase(state.phase).ok_or(Z80Error::InvalidSnapshot)?;
                self.execution = Execution::DjnzTaken(state);
            }
            return Ok(());
        }

        if let Execution::RelativeJump(mut state) = self.execution {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            let sequential_pc = state.instruction_address.wrapping_add(2);
            let expected_target = sequential_pc.wrapping_add(state.displacement as i16 as u16);
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || self.registers.pc != sequential_pc
                || state.target_pc != expected_target
                || !(state.opcode == 0x18
                    || relative_jump_condition(state.opcode, state.previous_flags) == Some(true))
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || !matches!(
                    state.phase,
                    InternalTStatePhase::T8
                        | InternalTStatePhase::T9
                        | InternalTStatePhase::T10
                        | InternalTStatePhase::T11
                        | InternalTStatePhase::T12
                )
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.phase == InternalTStatePhase::T12 {
                self.registers.pc = state.target_pc;
                self.execution = Execution::InstructionBoundary {
                    opcode: state.opcode,
                };
            } else {
                state.phase =
                    next_internal_tstate_phase(state.phase).ok_or(Z80Error::InvalidSnapshot)?;
                self.execution = Execution::RelativeJump(state);
            }
            return Ok(());
        }

        if let Execution::InternalTState(mut state) = self.execution
            && indexed_cb_internal_state_valid(
                state,
                self.registers,
                self.architectural_state,
                self.next_transaction_id,
            )
        {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if state.phase == InternalTStatePhase::T12 {
                state.phase = InternalTStatePhase::T13;
                self.execution = Execution::InternalTState(state);
            } else {
                let context =
                    indexed_cb_internal_context(state).ok_or(Z80Error::InvalidSnapshot)?;
                let transaction_id = self.next_transaction_id;
                self.next_transaction_id = transaction_id
                    .checked_add(1)
                    .ok_or(Z80Error::RequestIdExhausted)?;
                self.execution = Execution::MemoryRead(MemoryReadState {
                    transaction_id,
                    address: context.effective_address,
                    phase: MemoryReadPhase::T1,
                    purpose: MemoryReadPurpose::IndexedCbEffective {
                        context,
                        subopcode: state.opcode,
                    },
                });
            }
            return Ok(());
        }

        if let Execution::InternalTState(mut state) = self.execution
            && indexed_memory_internal_state_valid(
                state,
                self.registers,
                self.architectural_state,
                self.next_transaction_id,
            )
        {
            if input != Z80TStateInput::default() {
                return Err(Z80Error::UnexpectedInput);
            }
            if state.phase != InternalTStatePhase::T16 {
                state.phase = match state.phase {
                    InternalTStatePhase::T12 => InternalTStatePhase::T13,
                    InternalTStatePhase::T13 => InternalTStatePhase::T14,
                    InternalTStatePhase::T14 => InternalTStatePhase::T15,
                    InternalTStatePhase::T15 => InternalTStatePhase::T16,
                    _ => return Err(Z80Error::InvalidSnapshot),
                };
                self.execution = Execution::InternalTState(state);
                return Ok(());
            }
            let context =
                indexed_memory_context_from_internal(state).ok_or(Z80Error::InvalidSnapshot)?;
            let transaction_id = self.next_transaction_id;
            self.next_transaction_id = transaction_id
                .checked_add(1)
                .ok_or(Z80Error::RequestIdExhausted)?;
            if context.opcode == 0x36 {
                let value = state.source_value.ok_or(Z80Error::InvalidSnapshot)? as u8;
                self.execution = Execution::MemoryWrite(MemoryWriteState {
                    transaction_id,
                    address: context.effective_address,
                    data: value,
                    phase: MemoryWritePhase::T1,
                    purpose: MemoryWritePurpose::IndexedStore {
                        context,
                        value,
                        immediate: true,
                    },
                });
            } else if let Some(register) = indexed_memory_store_register(context.opcode) {
                let value = self.registers.read_register8(register);
                self.execution = Execution::MemoryWrite(MemoryWriteState {
                    transaction_id,
                    address: context.effective_address,
                    data: value,
                    phase: MemoryWritePhase::T1,
                    purpose: MemoryWritePurpose::IndexedStore {
                        context,
                        value,
                        immediate: false,
                    },
                });
            } else if indexed_memory_load_register(context.opcode).is_some() {
                self.execution = Execution::MemoryRead(MemoryReadState {
                    transaction_id,
                    address: context.effective_address,
                    phase: MemoryReadPhase::T1,
                    purpose: MemoryReadPurpose::IndexedLoad(context),
                });
            } else if is_indexed_memory_alu_e4b_opcode(context.opcode) {
                self.execution = Execution::MemoryRead(MemoryReadState {
                    transaction_id,
                    address: context.effective_address,
                    phase: MemoryReadPhase::T1,
                    purpose: MemoryReadPurpose::IndexedAlu {
                        context,
                        accumulator: state.source_value.ok_or(Z80Error::InvalidSnapshot)? as u8,
                    },
                });
            } else if is_indexed_memory_inc_dec_e4c_opcode(context.opcode) {
                self.execution = Execution::MemoryRead(MemoryReadState {
                    transaction_id,
                    address: context.effective_address,
                    phase: MemoryReadPhase::T1,
                    purpose: MemoryReadPurpose::IndexedIncDec {
                        context,
                        is_increment: context.opcode == 0x34,
                    },
                });
            } else {
                return Err(Z80Error::InvalidSnapshot);
            }
            return Ok(());
        }

        let Execution::InternalTState(mut state) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };
        if input != Z80TStateInput::default() {
            return Err(Z80Error::UnexpectedInput);
        }
        let final_phase = match (state.index_target, state.source_value.is_some()) {
            (Some(_), true) => InternalTStatePhase::T15,
            (Some(_), false) => InternalTStatePhase::T10,
            (None, true) => InternalTStatePhase::T11,
            (None, false) => InternalTStatePhase::T6,
        };
        if state.phase == final_phase {
            let destination_value = match state.index_target {
                Some(M1Prefix::IndexIx) => self.architectural_state.ix,
                Some(M1Prefix::IndexIy) => self.architectural_state.iy,
                Some(M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb) => {
                    return Err(Z80Error::InvalidSnapshot);
                }
                None if state.source_value.is_some() => self.registers.hl,
                None => self.registers.read_register_pair(state.register_pair),
            };
            let source_unchanged = state.source_value.is_none_or(|source| {
                if state.source_is_index {
                    match state.index_target {
                        Some(M1Prefix::IndexIx) => self.architectural_state.ix == source,
                        Some(M1Prefix::IndexIy) => self.architectural_state.iy == source,
                        _ => false,
                    }
                } else {
                    self.registers.read_register_pair(state.register_pair) == source
                }
            });
            if destination_value != state.original_value
                || self.architectural_state.f != state.previous_flags
                || !source_unchanged
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            match state.index_target {
                Some(M1Prefix::IndexIx) => self.architectural_state.ix = state.result,
                Some(M1Prefix::IndexIy) => self.architectural_state.iy = state.result,
                Some(M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb) => {
                    return Err(Z80Error::InvalidSnapshot);
                }
                None if state.source_value.is_some() => self.registers.hl = state.result,
                None => self
                    .registers
                    .write_register_pair(state.register_pair, state.result),
            }
            self.architectural_state.f = state.result_flags;
            self.execution = if let Some(prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy)) =
                state.index_target
            {
                Execution::PrefixedInstructionBoundary {
                    prefix,
                    opcode: state.opcode,
                }
            } else {
                Execution::InstructionBoundary {
                    opcode: state.opcode,
                }
            };
        } else {
            state.phase =
                next_internal_tstate_phase(state.phase).ok_or(Z80Error::InvalidSnapshot)?;
            self.execution = Execution::InternalTState(state);
        }
        Ok(())
    }

    /// Consume an instruction boundary after CHRONOS has committed all causal
    /// inputs visible at the documented end-of-instruction sampling point.
    ///
    /// EI inhibits INT through the following complete instruction. Once that
    /// instruction's boundary is consumed, the inhibition expires before INT
    /// acceptance is evaluated. NMI has priority and remains a separately
    /// latched edge; the externally owned INT level is never converted to a pulse.
    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, Z80Error> {
        let opcode = match self.execution {
            Execution::InstructionBoundary { opcode }
            | Execution::PrefixedInstructionBoundary { opcode, .. }
            | Execution::IndexedCbInstructionBoundary { opcode, .. } => opcode,
            _ => return Err(Z80Error::NoInstructionBoundary),
        };

        let is_ei = matches!(
            self.execution,
            Execution::InstructionBoundary { opcode: 0xFB }
        );
        if self.architectural_state.ei_delay && !is_ei {
            self.architectural_state.ei_delay = false;
        }

        // NMI is accepted by its existing edge-latched path and has priority
        // over a simultaneously asserted maskable INT.
        let interrupts_allow_int = !self.architectural_state.interrupt_lines.nmi_edge_pending;
        if interrupts_allow_int
            && self.architectural_state.interrupt_lines.int_level
            && self.architectural_state.iff1
            && !self.architectural_state.ei_delay
        {
            self.architectural_state.int_accept_pending = true;
            self.architectural_state.iff1 = false;
            self.architectural_state.iff2 = false;
            self.architectural_state.halted = false;
        }

        self.execution = Execution::Ready;
        Ok(opcode)
    }

    pub fn snapshot(&self) -> Z80Snapshot {
        let execution = match self.execution {
            Execution::Ready => Z80ExecutionSnapshot::Ready,
            Execution::M1(m1) => Z80ExecutionSnapshot::M1(m1.into()),
            Execution::InterruptAcknowledge(state) => {
                Z80ExecutionSnapshot::InterruptAcknowledge(InterruptAcknowledgeSnapshot {
                    transaction_id: state.transaction_id,
                    address: state.address,
                    refresh_address: state.refresh_address,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                    interrupt_mode: state.interrupt_mode,
                    vector: state.vector,
                    wait_sample_count: state.wait_sample_count,
                    wait_source: state.wait_source,
                    last_wait_asserted: state.last_wait_asserted,
                })
            }
            Execution::InterruptAcknowledgeComplete {
                transaction_id,
                interrupt_mode,
                vector,
            } => Z80ExecutionSnapshot::InterruptAcknowledgeComplete {
                transaction_id,
                interrupt_mode,
                vector,
            },
            Execution::MemoryRead(read) => Z80ExecutionSnapshot::MemoryRead(read.into()),
            Execution::MemoryWrite(write) => Z80ExecutionSnapshot::MemoryWrite(write.into()),
            Execution::IoRead(read) => Z80ExecutionSnapshot::IoRead(read.into()),
            Execution::IoWrite(write) => Z80ExecutionSnapshot::IoWrite(write.into()),
            Execution::InternalTState(state) => {
                Z80ExecutionSnapshot::InternalTState(InternalTStateSnapshot {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    register_pair: state.register_pair,
                    index_target: state.index_target,
                    source_is_index: state.source_is_index,
                    original_value: state.original_value,
                    source_value: state.source_value,
                    result: state.result,
                    previous_flags: state.previous_flags,
                    result_flags: state.result_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Execution::EdLoadSpecialRegister(state) => {
                Z80ExecutionSnapshot::EdLoadSpecialRegister(state.into())
            }
            Execution::EdNibbleRotate(state) => Z80ExecutionSnapshot::EdNibbleRotate(state.into()),
            Execution::EdBlockTransferInternal(state) => {
                Z80ExecutionSnapshot::EdBlockTransferInternal(state.into())
            }
            Execution::EdBlockCompareInternal(state) => {
                Z80ExecutionSnapshot::EdBlockCompareInternal(state.into())
            }
            Execution::EdBlockIoInitialInternal(state) => {
                Z80ExecutionSnapshot::EdBlockIoInitialInternal(state.into())
            }
            Execution::EdBlockIoRepeatInternal(state) => {
                Z80ExecutionSnapshot::EdBlockIoRepeatInternal(state.into())
            }
            Execution::RelativeJump(state) => Z80ExecutionSnapshot::RelativeJump(state.into()),
            Execution::DjnzPreRead(state) => Z80ExecutionSnapshot::DjnzPreRead(state.into()),
            Execution::PushPreWrite(state) => Z80ExecutionSnapshot::PushPreWrite(state.into()),
            Execution::InterruptMode2PreWrite(state) => {
                Z80ExecutionSnapshot::InterruptMode2PreWrite(state.into())
            },
            Execution::RstPreWrite(state) => Z80ExecutionSnapshot::RstPreWrite(state.into()),
            Execution::DjnzTaken(state) => Z80ExecutionSnapshot::DjnzTaken(state.into()),
            Execution::RetCcNotTaken(state) => Z80ExecutionSnapshot::RetCcNotTaken(state.into()),
            Execution::RetCcTakenPreRead(state) => {
                Z80ExecutionSnapshot::RetCcTakenPreRead(state.into())
            }
            Execution::LdSpHl(state) => Z80ExecutionSnapshot::LdSpHl(state.into()),
            Execution::ExSpHl(state) => Z80ExecutionSnapshot::ExSpHl(state.into()),
            Execution::InstructionBoundary { opcode } => {
                Z80ExecutionSnapshot::InstructionBoundary { opcode }
            }
            Execution::PrefixedInstructionBoundary { prefix, opcode } => {
                Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix, opcode }
            }
            Execution::IndexedCbInstructionBoundary { prefix, opcode } => {
                Z80ExecutionSnapshot::IndexedCbInstructionBoundary { prefix, opcode }
            }
            Execution::Fault { opcode, address } => Z80ExecutionSnapshot::Fault { opcode, address },
        };
        Z80Snapshot {
            version: Z80_SNAPSHOT_VERSION,
            registers: self.registers,
            architectural_state: self.architectural_state,
            owner: self.owner,
            generation: self.generation,
            next_transaction_id: self.next_transaction_id,
            execution,
        }
    }

    pub fn restore(snapshot: Z80Snapshot) -> Result<Self, Z80Error> {
        if snapshot.version != Z80_SNAPSHOT_VERSION {
            return Err(Z80Error::InvalidSnapshot);
        }

        let accepted_int_state_valid = !snapshot.architectural_state.int_accept_pending
            || (!snapshot.architectural_state.iff1
                && !snapshot.architectural_state.iff2
                && !snapshot.architectural_state.halted
                && matches!(snapshot.execution, Z80ExecutionSnapshot::Ready));
        if !accepted_int_state_valid {
            return Err(Z80Error::InvalidSnapshot);
        }

        let halt_state_valid = !snapshot.architectural_state.halted
            || matches!(
                snapshot.execution,
                Z80ExecutionSnapshot::Ready
                    | Z80ExecutionSnapshot::M1(M1Snapshot {
                        purpose: M1Purpose::HaltFetch,
                        ..
                    })
                    | Z80ExecutionSnapshot::InstructionBoundary {
                        opcode: 0x00 | 0x76
                    }
            );
        if !halt_state_valid {
            return Err(Z80Error::InvalidSnapshot);
        }

        let execution = match snapshot.execution {
            Z80ExecutionSnapshot::Ready => Execution::Ready,
            Z80ExecutionSnapshot::InterruptAcknowledge(state) => {
                if !interrupt_acknowledge_snapshot_valid(
                    state,
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                ) {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::InterruptAcknowledge(InterruptAcknowledgeState {
                    transaction_id: state.transaction_id,
                    address: state.address,
                    refresh_address: state.refresh_address,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                    interrupt_mode: state.interrupt_mode,
                    vector: state.vector,
                    wait_sample_count: state.wait_sample_count,
                    wait_source: state.wait_source,
                    last_wait_asserted: state.last_wait_asserted,
                })
            }
            Z80ExecutionSnapshot::InterruptAcknowledgeComplete {
                transaction_id,
                interrupt_mode,
                vector,
            } => {
                let vector_valid = match interrupt_mode {
                    // Mode1 is consumed directly into RST 38h service and must
                    // never be restored as an unserviced acknowledge completion.
                    Z80InterruptMode::Mode0 | Z80InterruptMode::Mode1 | Z80InterruptMode::Mode2 => false,
                };
                if transaction_id.checked_add(1) != Some(snapshot.next_transaction_id)
                    || transaction_id >= snapshot.next_transaction_id
                    || interrupt_mode != snapshot.architectural_state.interrupt_mode
                    || snapshot.architectural_state.iff1
                    || snapshot.architectural_state.iff2
                    || snapshot.architectural_state.halted
                    || snapshot.architectural_state.int_accept_pending
                    || !vector_valid
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::InterruptAcknowledgeComplete {
                    transaction_id,
                    interrupt_mode,
                    vector,
                }
            }
            Z80ExecutionSnapshot::M1(state) => {
                let expected_r =
                    (snapshot.registers.r & 0x80) | (snapshot.registers.r.wrapping_add(1) & 0x7F);
                let expected_refresh = u16::from_be_bytes([snapshot.registers.i, expected_r]);
                let phase_valid = match state.phase {
                    M1Phase::T1 | M1Phase::T2 | M1Phase::Wait | M1Phase::T3 => {
                        state.opcode.is_none()
                    }
                    M1Phase::T4 => state.opcode.is_some(),
                };
                let purpose_valid = match state.purpose {
                    M1Purpose::OpcodeFetch => !snapshot.architectural_state.halted,
                    M1Purpose::HaltFetch => {
                        state.prefix == M1Prefix::Base && snapshot.architectural_state.halted
                    }
                    M1Purpose::NmiAcknowledge => {
                        state.prefix == M1Prefix::Base
                            && !snapshot.architectural_state.iff1
                            && !snapshot.architectural_state.halted
                    }
                };
                let expected_next_transaction_id = state
                    .operand_transaction_id
                    .checked_add(1)
                    .ok_or(Z80Error::InvalidSnapshot)?;
                if state.transaction_id >= snapshot.next_transaction_id
                    || state.operand_transaction_id
                        != state
                            .transaction_id
                            .checked_add(1)
                            .ok_or(Z80Error::InvalidSnapshot)?
                    || expected_next_transaction_id != snapshot.next_transaction_id
                    || state.address != snapshot.registers.pc
                    || state.refresh_after_m1 != expected_r
                    || state.refresh_address != expected_refresh
                    || !phase_valid
                    || !purpose_valid
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::M1(M1State {
                    transaction_id: state.transaction_id,
                    operand_transaction_id: state.operand_transaction_id,
                    address: state.address,
                    refresh_address: state.refresh_address,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                    opcode: state.opcode,
                    prefix: state.prefix,
                    purpose: state.purpose,
                })
            }
            Z80ExecutionSnapshot::MemoryRead(state) => {
                let purpose_valid = match state.purpose {
                    MemoryReadPurpose::IndexedCbDisplacement(context) => {
                        context.opcode == 0xCB
                            && indexed_memory_context_valid(
                                context,
                                snapshot.registers,
                                snapshot.architectural_state,
                            )
                            && state.address == context.pc_after_opcode
                            && snapshot.registers.pc == context.pc_after_opcode
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && state.transaction_id == context.displacement_transaction_id
                            && context.displacement_transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IndexedCbOpcode(context) => {
                        context.opcode == 0xCB
                            && indexed_memory_context_valid(
                                context,
                                snapshot.registers,
                                snapshot.architectural_state,
                            )
                            && state.address == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(1)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IndexedCbEffective {
                        context,
                        subopcode: _,
                    } => {
                        context.opcode == 0xCB
                            && indexed_memory_context_valid(
                                context,
                                snapshot.registers,
                                snapshot.architectural_state,
                            )
                            && state.address == context.effective_address
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(2)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(2)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IndexedCbEffectivePending {
                        context,
                        subopcode,
                        sampled_value,
                        result,
                        flags,
                        write_transaction_id,
                    } => {
                        let expected = indexed_cb_result_and_flags(
                            subopcode,
                            sampled_value,
                            context.previous_flags,
                        );
                        let transaction_valid = match write_transaction_id {
                            Some(write_id) => {
                                state.transaction_id.checked_add(1) == Some(write_id)
                                    && write_id.checked_add(1) == Some(snapshot.next_transaction_id)
                                    && expected.is_some_and(|(_, _, writes)| writes)
                            }
                            None => {
                                state.transaction_id.checked_add(1)
                                    == Some(snapshot.next_transaction_id)
                                    && expected.is_some_and(|(_, _, writes)| !writes)
                            }
                        };
                        context.opcode == 0xCB
                            && indexed_memory_context_valid(
                                context,
                                snapshot.registers,
                                snapshot.architectural_state,
                            )
                            && state.address == context.effective_address
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(2)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(2)
                            && state.phase == MemoryReadPhase::T4
                            && expected == Some((result, flags, write_transaction_id.is_some()))
                            && transaction_valid
                    }
                    MemoryReadPurpose::IndexedDisplacement(context) => {
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && state.address == context.pc_after_opcode
                            && snapshot.registers.pc == context.pc_after_opcode
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && state.transaction_id == context.displacement_transaction_id
                            && context.displacement_transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IndexedImmediate(context) => {
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && state.address == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(1)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IndexedLoad(context) => {
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && indexed_memory_load_register(context.opcode).is_some()
                            && state.address == context.effective_address
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(1)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IndexedAlu {
                        context,
                        accumulator,
                    } => {
                        snapshot.registers.a == accumulator
                            && indexed_memory_context_valid(
                                context,
                                snapshot.registers,
                                snapshot.architectural_state,
                            )
                            && is_indexed_memory_alu_e4b_opcode(context.opcode)
                            && state.address == context.effective_address
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(1)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::LoadRegisterImmediate(_) => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::LoadIndexHalfImmediate { prefix, field } => {
                        state.address == snapshot.registers.pc
                            && matches!(field, 4 | 5)
                            && matches!(prefix, M1Prefix::IndexIx | M1Prefix::IndexIy)
                    }

                    MemoryReadPurpose::CbBit {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == original_hl
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                            && subopcode & 0xC7 == 0x46
                    }
                    MemoryReadPurpose::CbBitPending {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        sampled_value,
                        flags,
                    } => {
                        let (_, expected_flags) = apply_cb_bit_res_set(
                            CbBitResSetOperation::Bit((subopcode >> 3) & 0x07),
                            sampled_value,
                            previous_flags,
                        );
                        state.address == original_hl
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && state.phase == MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                            && subopcode & 0xC7 == 0x46
                            && flags == expected_flags
                    }
                    MemoryReadPurpose::CbMemory {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        write_transaction_id,
                    } => {
                        state.address == original_hl
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2) == Some(write_transaction_id)
                            && second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                            && subopcode & 0x07 == 0x06
                            && subopcode & 0xC0 != 0x40
                            && cb_memory_result_and_flags(subopcode, 0, previous_flags).is_some()
                    }
                    MemoryReadPurpose::CbMemoryPending {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        write_transaction_id,
                        sampled_value,
                        result,
                        flags,
                    } => {
                        cb_memory_result_and_flags(subopcode, sampled_value, previous_flags)
                            == Some((result, flags))
                            && state.address == original_hl
                            && state.phase == MemoryReadPhase::T4
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2) == Some(write_transaction_id)
                            && second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                            && subopcode & 0x07 == 0x06
                            && subopcode & 0xC0 != 0x40
                    }
                    MemoryReadPurpose::Alu8Immediate { opcode } => {
                        state.address == snapshot.registers.pc
                            && alu8_immediate_operation(opcode).is_some()
                    }
                    MemoryReadPurpose::LoadRegisterPairImmediateLow(_)
                    | MemoryReadPurpose::LoadRegisterPairImmediateHigh { .. } => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::LoadIndexPairImmediateLow {
                        prefix,
                        instruction_address,
                        original_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let index_matches = match prefix {
                            M1Prefix::IndexIx => snapshot.architectural_state.ix == original_value,
                            M1Prefix::IndexIy => snapshot.architectural_state.iy == original_value,
                            _ => false,
                        };
                        index_matches
                            && state.address == instruction_address.wrapping_add(2)
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && state.phase != MemoryReadPhase::T4
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::LoadIndexPairImmediateHigh {
                        prefix,
                        instruction_address,
                        original_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        let index_matches = match prefix {
                            M1Prefix::IndexIx => snapshot.architectural_state.ix == original_value,
                            M1Prefix::IndexIy => snapshot.architectural_state.iy == original_value,
                            _ => false,
                        };
                        index_matches
                            && state.address == instruction_address.wrapping_add(3)
                            && snapshot.registers.pc == instruction_address.wrapping_add(3)
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && state.phase != MemoryReadPhase::T4
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::JumpImmediateLow {
                        instruction_address,
                        opcode,
                        condition_taken,
                    } => {
                        state.address == snapshot.registers.pc
                            && state.address == instruction_address.wrapping_add(1)
                            && state.phase != MemoryReadPhase::T4
                            && jump_condition_matches(
                                opcode,
                                snapshot.architectural_state.f,
                                condition_taken,
                            )
                    }
                    MemoryReadPurpose::JumpImmediateHigh {
                        instruction_address,
                        opcode,
                        condition_taken,
                        ..
                    } => {
                        state.address == snapshot.registers.pc
                            && state.address == instruction_address.wrapping_add(2)
                            && state.phase != MemoryReadPhase::T4
                            && jump_condition_matches(
                                opcode,
                                snapshot.architectural_state.f,
                                condition_taken,
                            )
                    }
                    MemoryReadPurpose::CallAddressLow {
                        opcode: _opcode,
                        condition_taken: _taken,
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == instruction_address.wrapping_add(1)
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
                            && snapshot.registers.sp == original_sp
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::CallAddressHigh {
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.address == instruction_address.wrapping_add(2)
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.sp == original_sp
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::CallAddressHighPending {
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.address == instruction_address.wrapping_add(2)
                            && snapshot.registers.pc == instruction_address.wrapping_add(3)
                            && snapshot.registers.sp == original_sp
                            && state.phase == MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::ReturnLow {
                        opcode,
                        prefix,
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == original_sp
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
                            && snapshot.registers.sp == original_sp
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                            && match prefix {
                                M1Prefix::Base => opcode == 0xC9 || opcode & 0xC7 == 0xC0,
                                M1Prefix::Ed => opcode & 0xC7 == 0x45,
                                M1Prefix::Cb | M1Prefix::IndexIx | M1Prefix::IndexIy => false,
                            }
                    }
                    MemoryReadPurpose::ReturnHigh {
                        opcode,
                        prefix,
                        instruction_address,
                        original_sp,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.address == original_sp.wrapping_add(1)
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
                            && snapshot.registers.sp == original_sp.wrapping_add(1)
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                            && match prefix {
                                M1Prefix::Base => opcode == 0xC9 || opcode & 0xC7 == 0xC0,
                                M1Prefix::Ed => opcode & 0xC7 == 0x45,
                                M1Prefix::Cb | M1Prefix::IndexIx | M1Prefix::IndexIy => false,
                            }
                    }
                    MemoryReadPurpose::PopLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        stack_pair_prefix_valid(prefix, pair, pair.pop_opcode(), false)
                            && state.address == original_sp
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_pair_value
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::PopHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        stack_pair_prefix_valid(prefix, pair, pair.pop_opcode(), false)
                            && state.address == original_sp.wrapping_add(1)
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp.wrapping_add(1)
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_pair_value
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::DjnzDisplacement {
                        instruction_address,
                        original_b,
                        decremented_b,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == instruction_address.wrapping_add(1)
                            && decremented_b == original_b.wrapping_sub(1)
                            && match state.phase {
                                MemoryReadPhase::T1 => {
                                    snapshot.registers.pc == instruction_address.wrapping_add(1)
                                        && snapshot.registers.read_register8(Z80Register8::B)
                                            == original_b
                                }
                                MemoryReadPhase::T2
                                | MemoryReadPhase::Wait
                                | MemoryReadPhase::T3 => {
                                    snapshot.registers.pc == instruction_address.wrapping_add(2)
                                        && snapshot.registers.read_register8(Z80Register8::B)
                                            == decremented_b
                                }
                                MemoryReadPhase::T4 => false,
                            }
                            && snapshot.architectural_state.f == previous_flags
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                            && snapshot.registers.r == refresh_after_m1
                    }
                    MemoryReadPurpose::RelativeJumpDisplacement {
                        instruction_address,
                        opcode,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == snapshot.registers.pc
                            && state.address == instruction_address.wrapping_add(1)
                            && state.phase != MemoryReadPhase::T4
                            && (opcode == 0x18
                                || relative_jump_condition(opcode, previous_flags).is_some())
                            && snapshot.architectural_state.f == previous_flags
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                            && snapshot.registers.r == refresh_after_m1
                    }
                    MemoryReadPurpose::StoreImmediateIndirectHl => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::LoadRegisterIndirectHl(_) => {
                        state.address == snapshot.registers.hl
                    }
                    MemoryReadPurpose::Alu8IndirectHl { opcode } => {
                        state.address == snapshot.registers.hl
                            && alu8_indirect_hl_operation(opcode).is_some()
                    }
                    MemoryReadPurpose::EdBlockIoOutput(context) => {
                        let expected_bc =
                            (u16::from(((context.original_bc >> 8) as u8).wrapping_sub(1)) << 8)
                                | (context.original_bc & 0x00FF);
                        ed_block_io_context_valid(context, snapshot.next_transaction_id)
                            && !ed_block_io_is_input(context.opcode)
                            && state.address == context.original_hl
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == context.instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == context.original_hl
                            && snapshot.registers.bc == expected_bc
                            && snapshot.registers.a == context.original_a
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == context.previous_q
                            && snapshot.architectural_state.wz == context.previous_wz
                            && snapshot.registers.r == context.refresh_after_m1
                            && context.second_m1_transaction_id.checked_add(1)
                                == Some(state.transaction_id)
                    }
                    MemoryReadPurpose::EdBlockCompare {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_bc,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == original_hl
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.registers.bc == original_bc
                            && snapshot.registers.a == original_a
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == previous_q
                            && snapshot.architectural_state.wz == previous_wz
                            && snapshot.registers.r == refresh_after_m1
                            && matches!(opcode, 0xA1 | 0xA9 | 0xB1 | 0xB9)
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::EdBlockTransfer {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_de,
                        original_bc,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        second_m1_transaction_id,
                        write_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == original_hl
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.registers.de == original_de
                            && snapshot.registers.bc == original_bc
                            && snapshot.registers.a == original_a
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == previous_q
                            && snapshot.architectural_state.wz == previous_wz
                            && snapshot.registers.r == refresh_after_m1
                            && matches!(opcode, 0xA0 | 0xA8 | 0xB0 | 0xB8)
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2) == Some(write_transaction_id)
                            && second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::EdNibbleRotate {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.address == original_hl
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.registers.a == original_a
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == previous_q
                            && snapshot.architectural_state.wz == previous_wz
                            && snapshot.registers.r == refresh_after_m1
                            && matches!(opcode, 0x67 | 0x6F)
                            && second_m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::IncDecIndirectHl { .. } => {
                        state.address == snapshot.registers.hl && state.phase != MemoryReadPhase::T4
                    }
                    MemoryReadPurpose::IncDecIndirectHlPendingWrite {
                        is_increment,
                        original_data,
                        previous_flags,
                        result,
                        flags,
                    } => {
                        let expected = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        state.address == snapshot.registers.hl
                            && state.phase == MemoryReadPhase::T4
                            && snapshot.architectural_state.f == previous_flags
                            && expected == (result, flags)
                    }
                    MemoryReadPurpose::IndexedIncDec {
                        context,
                        is_increment,
                    } => {
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
                            && is_increment == (context.opcode == 0x34)
                            && state.address == context.effective_address
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && context.displacement_transaction_id.checked_add(1)
                                == Some(state.transaction_id)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::IndexedIncDecPendingWrite {
                        context,
                        is_increment,
                        original_data,
                        previous_flags,
                        result,
                        flags,
                    } => {
                        let expected = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
                            && is_increment == (context.opcode == 0x34)
                            && previous_flags == context.previous_flags
                            && state.address == context.effective_address
                            && state.phase == MemoryReadPhase::T4
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                            && context.displacement_transaction_id.checked_add(1)
                                == Some(state.transaction_id)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && expected == (result, flags)
                    }
                    MemoryReadPurpose::LoadAIndirectBc => state.address == snapshot.registers.bc,
                    MemoryReadPurpose::LoadAIndirectDe => state.address == snapshot.registers.de,
                    MemoryReadPurpose::LoadAIndirectHl => state.address == snapshot.registers.hl,
                    MemoryReadPurpose::LoadAAbsoluteAddressLow
                    | MemoryReadPurpose::LoadAAbsoluteAddressHigh { .. } => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::StoreAAbsoluteAddressLow => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::StoreAAbsoluteAddressHigh { data, .. } => {
                        state.address == snapshot.registers.pc && data == snapshot.registers.a
                    }
                    MemoryReadPurpose::StoreHlAbsoluteAddressLow { data }
                    | MemoryReadPurpose::StoreHlAbsoluteAddressHigh { data, .. } => {
                        state.address == snapshot.registers.pc && data == snapshot.registers.hl
                    }
                    MemoryReadPurpose::LoadAAbsolute { address } => state.address == address,
                    MemoryReadPurpose::LoadHlAbsoluteAddressLow
                    | MemoryReadPurpose::LoadHlAbsoluteAddressHigh { .. } => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::LoadHlAbsoluteLow { address } => state.address == address,
                    MemoryReadPurpose::LoadHlAbsoluteHigh { address, .. } => {
                        state.address == address.wrapping_add(1)
                    }
                    MemoryReadPurpose::ExSpHlLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        stack_pair_prefix_matches(prefix, pair)
                            && state.address == original_sp
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::ExSpHlHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        stack_pair_prefix_matches(prefix, pair)
                            && state.address == original_sp.wrapping_add(1)
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::ExSpHlHighPending {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        stack_pair_prefix_matches(prefix, pair)
                            && state.address == original_sp.wrapping_add(1)
                            && state.phase == MemoryReadPhase::T4
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::AbsolutePairAddressLow(transfer) => {
                        absolute_pair_transfer_valid(transfer)
                            && state.address == transfer.instruction_address.wrapping_add(2)
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == transfer.instruction_address.wrapping_add(2)
                            && read_absolute_register_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                transfer.pair,
                            ) == transfer.pair_value
                            && snapshot.architectural_state.f == transfer.previous_flags
                            && snapshot.registers.r == transfer.refresh_after_m1
                            && transfer.second_m1_transaction_id.checked_add(1)
                                == Some(state.transaction_id)
                            && transfer.second_m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::AbsolutePairAddressHigh { transfer, .. } => {
                        absolute_pair_transfer_valid(transfer)
                            && state.address == transfer.instruction_address.wrapping_add(3)
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == transfer.instruction_address.wrapping_add(3)
                            && read_absolute_register_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                transfer.pair,
                            ) == transfer.pair_value
                            && snapshot.architectural_state.f == transfer.previous_flags
                            && snapshot.registers.r == transfer.refresh_after_m1
                            && transfer.second_m1_transaction_id.checked_add(2)
                                == Some(state.transaction_id)
                            && transfer.second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::AbsolutePairLoadLow { transfer, address } => {
                        absolute_pair_transfer_valid(transfer)
                            && transfer.direction == AbsolutePairDirection::Load
                            && state.address == address
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == transfer.instruction_address.wrapping_add(4)
                            && read_absolute_register_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                transfer.pair,
                            ) == transfer.pair_value
                            && snapshot.architectural_state.f == transfer.previous_flags
                            && snapshot.registers.r == transfer.refresh_after_m1
                            && transfer.second_m1_transaction_id.checked_add(3)
                                == Some(state.transaction_id)
                            && transfer.second_m1_transaction_id.checked_add(4)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::AbsolutePairLoadHigh {
                        transfer, address, ..
                    } => {
                        absolute_pair_transfer_valid(transfer)
                            && transfer.direction == AbsolutePairDirection::Load
                            && state.address == address.wrapping_add(1)
                            && state.phase != MemoryReadPhase::T4
                            && snapshot.registers.pc == transfer.instruction_address.wrapping_add(4)
                            && read_absolute_register_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                transfer.pair,
                            ) == transfer.pair_value
                            && snapshot.architectural_state.f == transfer.previous_flags
                            && snapshot.registers.r == transfer.refresh_after_m1
                            && transfer.second_m1_transaction_id.checked_add(4)
                                == Some(state.transaction_id)
                            && transfer.second_m1_transaction_id.checked_add(5)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::InterruptMode2VectorLow { context } => {
                        interrupt_mode2_context_valid(
                            context, snapshot.registers, snapshot.architectural_state,
                            context.original_registers.sp.wrapping_sub(2),
                        ) && state.address == context.vector_table_address
                            && state.phase != MemoryReadPhase::T4
                            && state.transaction_id == context.m1_transaction_id.wrapping_add(3)
                            && snapshot.next_transaction_id == context.m1_transaction_id.wrapping_add(4)
                    }
                    MemoryReadPurpose::InterruptMode2VectorHigh { context, .. } => {
                        interrupt_mode2_context_valid(
                            context, snapshot.registers, snapshot.architectural_state,
                            context.original_registers.sp.wrapping_sub(2),
                        ) && state.address == context.vector_table_address.wrapping_add(1)
                            && state.phase != MemoryReadPhase::T4
                            && state.transaction_id == context.m1_transaction_id.wrapping_add(4)
                            && snapshot.next_transaction_id == context.m1_transaction_id.wrapping_add(5)
                    }
                    MemoryReadPurpose::IoPortImmediate {
                        direction: IoPortDirection::InputAccumulator,
                        high_address,
                        output_data: None,
                    } => {
                        state.address == snapshot.registers.pc
                            && high_address == snapshot.registers.a
                    }
                    MemoryReadPurpose::IoPortImmediate {
                        direction: IoPortDirection::OutputAccumulator,
                        high_address,
                        output_data: Some(data),
                    } => {
                        state.address == snapshot.registers.pc
                            && high_address == snapshot.registers.a
                            && data == snapshot.registers.a
                    }
                    _ => false,
                };
                let transaction_sequence_valid = match state.purpose {
                    MemoryReadPurpose::CbMemory {
                        write_transaction_id,
                        ..
                    }
                    | MemoryReadPurpose::CbMemoryPending {
                        write_transaction_id,
                        ..
                    }
                    | MemoryReadPurpose::EdBlockTransfer {
                        write_transaction_id,
                        ..
                    } => {
                        state.transaction_id.checked_add(1) == Some(write_transaction_id)
                            && state.transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::IndexedCbEffectivePending {
                        write_transaction_id: Some(write_id),
                        ..
                    } => {
                        state.transaction_id.checked_add(1) == Some(write_id)
                            && state.transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryReadPurpose::EdBlockIoOutput(context) => {
                        state.transaction_id.checked_add(1)
                            == context.second_m1_transaction_id.checked_add(2)
                            && state.transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    _ => state.transaction_id.checked_add(1) == Some(snapshot.next_transaction_id),
                };
                if !transaction_sequence_valid || !purpose_valid {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::MemoryRead(MemoryReadState {
                    transaction_id: state.transaction_id,
                    address: state.address,
                    phase: state.phase,
                    purpose: state.purpose,
                })
            }
            Z80ExecutionSnapshot::MemoryWrite(state) => {
                let expected_address = match state.purpose {
                    MemoryWritePurpose::StoreAIndirectBc => snapshot.registers.bc,
                    MemoryWritePurpose::StoreAIndirectDe => snapshot.registers.de,
                    MemoryWritePurpose::StoreAIndirectHl
                    | MemoryWritePurpose::StoreRegisterIndirectHl(_)
                    | MemoryWritePurpose::StoreImmediateIndirectHl => snapshot.registers.hl,
                    MemoryWritePurpose::StoreHlAbsoluteLow { address, .. } => address,
                    MemoryWritePurpose::StoreHlAbsoluteHigh { address, .. } => {
                        address.wrapping_add(1)
                    }
                    MemoryWritePurpose::AbsolutePairStoreLow { address, .. } => address,
                    MemoryWritePurpose::AbsolutePairStoreHigh { address, .. } => {
                        address.wrapping_add(1)
                    }
                    MemoryWritePurpose::IncDecIndirectHl { .. } => snapshot.registers.hl,
                    MemoryWritePurpose::IndexedIncDec { context, .. }
                    | MemoryWritePurpose::IndexedCb { context, .. } => context.effective_address,
                    MemoryWritePurpose::EdNibbleRotate { original_hl, .. } => original_hl,
                    MemoryWritePurpose::EdBlockIoInput { context, .. } => context.original_hl,
                    MemoryWritePurpose::EdBlockTransfer { original_de, .. } => original_de,
                    MemoryWritePurpose::CbMemory { original_hl, .. } => original_hl,
                    MemoryWritePurpose::CallReturnHigh { original_sp, .. }
                    | MemoryWritePurpose::RstReturnHigh { original_sp, .. }
                    | MemoryWritePurpose::PushHigh { original_sp, .. } => {
                        original_sp.wrapping_sub(1)
                    }
                    MemoryWritePurpose::CallReturnLow { original_sp, .. }
                    | MemoryWritePurpose::RstReturnLow { original_sp, .. }
                    | MemoryWritePurpose::PushLow { original_sp, .. } => {
                        original_sp.wrapping_sub(2)
                    }
                    MemoryWritePurpose::ExSpHlLow { original_sp, .. } => original_sp,
                    MemoryWritePurpose::ExSpHlHigh { original_sp, .. } => {
                        original_sp.wrapping_add(1)
                    }
                    MemoryWritePurpose::IndexedStore { context, .. } => context.effective_address,
                    MemoryWritePurpose::InterruptMode2ReturnHigh { context } => context.original_registers.sp.wrapping_sub(1),
                    MemoryWritePurpose::InterruptMode2ReturnLow { context } => context.original_registers.sp.wrapping_sub(2),
                    MemoryWritePurpose::StoreAAbsolute => state.address,
                };
                let data_valid = match state.purpose {
                    MemoryWritePurpose::StoreAIndirectBc
                    | MemoryWritePurpose::StoreAIndirectDe
                    | MemoryWritePurpose::StoreAIndirectHl
                    | MemoryWritePurpose::StoreAAbsolute => state.data == snapshot.registers.a,
                    MemoryWritePurpose::StoreRegisterIndirectHl(register) => {
                        state.data == snapshot.registers.read_register8(register)
                    }
                    MemoryWritePurpose::StoreImmediateIndirectHl => true,
                    MemoryWritePurpose::IndexedStore {
                        context,
                        value,
                        immediate,
                    } => {
                        let expected_tx = context
                            .displacement_transaction_id
                            .checked_add(if immediate { 2 } else { 1 });
                        let expected_pc =
                            context
                                .pc_after_opcode
                                .wrapping_add(if immediate { 2 } else { 1 });
                        let source_valid = if immediate {
                            context.opcode == 0x36
                        } else {
                            indexed_memory_store_register(context.opcode).is_some_and(|register| {
                                snapshot.registers.read_register8(register) == value
                            })
                        };
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && immediate == (context.opcode == 0x36)
                            && source_valid
                            && state.data == value
                            && state.address == context.effective_address
                            && Some(state.transaction_id) == expected_tx
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && snapshot.registers.pc == expected_pc
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                    }
                    MemoryWritePurpose::EdBlockIoInput { context, value } => {
                        ed_block_io_context_valid(context, snapshot.next_transaction_id)
                            && ed_block_io_is_input(context.opcode)
                            && state.data == value
                            && state.address == context.original_hl
                            && state.transaction_id
                                == context.second_m1_transaction_id.wrapping_add(2)
                            && snapshot.registers.pc == context.instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == context.original_hl
                            && snapshot.registers.bc
                                == ((u16::from(((context.original_bc >> 8) as u8).wrapping_sub(1))
                                    << 8)
                                    | (context.original_bc & 0x00FF))
                            && snapshot.registers.a == context.original_a
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == context.previous_q
                            && snapshot.architectural_state.wz == context.previous_wz
                            && snapshot.registers.r == context.refresh_after_m1
                    }
                    MemoryWritePurpose::IncDecIndirectHl {
                        is_increment,
                        original_data,
                        previous_flags,
                        flags,
                    } => {
                        let (expected_data, expected_flags) = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        state.data == expected_data
                            && flags == expected_flags
                            && snapshot.architectural_state.f == flags
                    }
                    MemoryWritePurpose::IndexedCb {
                        context,
                        subopcode,
                        sampled_value,
                        result,
                        flags,
                    } => {
                        let expected = indexed_cb_result_and_flags(
                            subopcode,
                            sampled_value,
                            context.previous_flags,
                        );
                        context.opcode == 0xCB
                            && indexed_memory_context_valid(
                                context,
                                snapshot.registers,
                                snapshot.architectural_state,
                            )
                            && expected == Some((result, flags, true))
                            && state.address == context.effective_address
                            && state.data == result
                            && state.transaction_id
                                == context.displacement_transaction_id.wrapping_add(3)
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(2)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                    }
                    MemoryWritePurpose::IndexedIncDec {
                        context,
                        is_increment,
                        original_data,
                        previous_flags,
                        flags,
                    } => {
                        let (expected_data, expected_flags) = if is_increment {
                            increment(original_data, previous_flags)
                        } else {
                            decrement(original_data, previous_flags)
                        };
                        let expected_tx = context.displacement_transaction_id.checked_add(2);
                        indexed_memory_context_valid(
                            context,
                            snapshot.registers,
                            snapshot.architectural_state,
                        ) && is_indexed_memory_inc_dec_e4c_opcode(context.opcode)
                            && is_increment == (context.opcode == 0x34)
                            && previous_flags == context.previous_flags
                            && state.address == context.effective_address
                            && state.data == expected_data
                            && flags == expected_flags
                            && Some(state.transaction_id) == expected_tx
                            && state.transaction_id.checked_add(1)
                                == Some(snapshot.next_transaction_id)
                            && snapshot.registers.pc == context.pc_after_opcode.wrapping_add(1)
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == flags
                            && snapshot.architectural_state.wz == Some(context.effective_address)
                    }
                    MemoryWritePurpose::StoreHlAbsoluteLow { high_byte, .. } => {
                        state.data == snapshot.registers.hl as u8
                            && high_byte == (snapshot.registers.hl >> 8) as u8
                    }
                    MemoryWritePurpose::StoreHlAbsoluteHigh { low_byte, .. } => {
                        state.data == (snapshot.registers.hl >> 8) as u8
                            && low_byte == snapshot.registers.hl as u8
                    }
                    MemoryWritePurpose::AbsolutePairStoreLow {
                        transfer,
                        address,
                        high_byte,
                    } => {
                        absolute_pair_transfer_valid(transfer)
                            && transfer.direction == AbsolutePairDirection::Store
                            && state.address == address
                            && state.data == transfer.pair_value as u8
                            && high_byte == (transfer.pair_value >> 8) as u8
                            && snapshot.registers.pc == transfer.instruction_address.wrapping_add(4)
                            && read_absolute_register_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                transfer.pair,
                            ) == transfer.pair_value
                            && snapshot.architectural_state.f == transfer.previous_flags
                            && snapshot.registers.r == transfer.refresh_after_m1
                            && transfer.second_m1_transaction_id.checked_add(3)
                                == Some(state.transaction_id)
                            && transfer.second_m1_transaction_id.checked_add(4)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::AbsolutePairStoreHigh {
                        transfer,
                        address,
                        low_byte,
                    } => {
                        absolute_pair_transfer_valid(transfer)
                            && transfer.direction == AbsolutePairDirection::Store
                            && state.address == address.wrapping_add(1)
                            && state.data == (transfer.pair_value >> 8) as u8
                            && low_byte == transfer.pair_value as u8
                            && snapshot.registers.pc == transfer.instruction_address.wrapping_add(4)
                            && read_absolute_register_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                transfer.pair,
                            ) == transfer.pair_value
                            && snapshot.architectural_state.f == transfer.previous_flags
                            && snapshot.registers.r == transfer.refresh_after_m1
                            && transfer.second_m1_transaction_id.checked_add(4)
                                == Some(state.transaction_id)
                            && transfer.second_m1_transaction_id.checked_add(5)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::EdBlockTransfer {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_de,
                        original_bc,
                        original_a,
                        previous_flags,
                        previous_q,
                        previous_wz,
                        sampled_value,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        ed_block_transfer_result(EdBlockTransferOperands {
                            opcode,
                            instruction_address,
                            original_hl,
                            original_de,
                            original_bc,
                            accumulator: original_a,
                            value: sampled_value,
                            previous_flags,
                            previous_wz,
                        })
                        .is_some()
                            && state.data == sampled_value
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.registers.de == original_de
                            && snapshot.registers.bc == original_bc
                            && snapshot.registers.a == original_a
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == previous_q
                            && snapshot.architectural_state.wz == previous_wz
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::EdNibbleRotate {
                        instruction_address,
                        opcode,
                        original_hl,
                        original_a,
                        previous_flags,
                        previous_q,
                        sampled_value,
                        result_a,
                        result_memory,
                        flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        ed_nibble_rotate_result(opcode, original_a, sampled_value, previous_flags)
                            == Some((result_a, result_memory, flags))
                            && state.data == result_memory
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.registers.a == result_a
                            && snapshot.architectural_state.f == flags
                            && snapshot.architectural_state.q == Some(flags)
                            && snapshot.architectural_state.q_previous == previous_q
                            && snapshot.architectural_state.wz == Some(original_hl.wrapping_add(1))
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::CbMemory {
                        instruction_address,
                        subopcode,
                        original_hl,
                        previous_flags,
                        second_m1_transaction_id,
                        refresh_after_m1,
                        sampled_value,
                        result,
                        flags,
                    } => {
                        cb_memory_result_and_flags(subopcode, sampled_value, previous_flags)
                            == Some((result, flags))
                            && state.data == result
                            && snapshot.registers.pc == instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == original_hl
                            && snapshot.architectural_state.f == flags
                            && snapshot.registers.r == refresh_after_m1
                            && second_m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && second_m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                            && subopcode & 0x07 == 0x06
                            && subopcode & 0xC0 != 0x40
                    }
                    MemoryWritePurpose::ExSpHlLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        stack_pair_prefix_matches(prefix, pair)
                            && state.data == original_hl as u8
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(3) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(4)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::ExSpHlHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        original_hl,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        stack_pair_prefix_matches(prefix, pair)
                            && state.data == (original_hl >> 8) as u8
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == original_hl
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(4) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(5)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::CallReturnHigh {
                        instruction_address,
                        original_sp,
                        return_pc,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.data == (return_pc >> 8) as u8
                            && return_pc == instruction_address.wrapping_add(3)
                            && snapshot.registers.pc == return_pc
                            && snapshot.registers.sp == original_sp.wrapping_sub(1)
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(3) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(4)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::CallReturnLow {
                        instruction_address,
                        original_sp,
                        return_pc,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.data == return_pc as u8
                            && return_pc == instruction_address.wrapping_add(3)
                            && snapshot.registers.pc == return_pc
                            && snapshot.registers.sp == original_sp.wrapping_sub(2)
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(4) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(5)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::InterruptMode2ReturnHigh { context } => {
                        interrupt_mode2_context_valid(
                            context, snapshot.registers, snapshot.architectural_state,
                            context.original_registers.sp.wrapping_sub(1),
                        ) && state.data == (context.original_registers.pc >> 8) as u8
                            && state.transaction_id == context.m1_transaction_id.wrapping_add(1)
                            && snapshot.next_transaction_id == context.m1_transaction_id.wrapping_add(2)
                    }
                    MemoryWritePurpose::InterruptMode2ReturnLow { context } => {
                        interrupt_mode2_context_valid(
                            context, snapshot.registers, snapshot.architectural_state,
                            context.original_registers.sp.wrapping_sub(2),
                        ) && state.data == context.original_registers.pc as u8
                            && state.transaction_id == context.m1_transaction_id.wrapping_add(2)
                            && snapshot.next_transaction_id == context.m1_transaction_id.wrapping_add(3)
                    }
                    MemoryWritePurpose::RstReturnHigh {
                        opcode,
                        instruction_address,
                        original_sp,
                        return_pc,
                        target_pc,
                        is_nmi,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_return_pc = if is_nmi {
                            instruction_address
                        } else {
                            instruction_address.wrapping_add(1)
                        };
                        let expected_target_pc = if is_nmi {
                            0x0066
                        } else {
                            u16::from(opcode & 0x38)
                        };
                        let opcode_valid = if is_nmi {
                            opcode == 0xFF
                        } else {
                            opcode & 0xC7 == 0xC7
                        };
                        state.data == (return_pc >> 8) as u8
                            && opcode_valid
                            && return_pc == expected_return_pc
                            && target_pc == expected_target_pc
                            && snapshot.registers.pc == return_pc
                            && snapshot.registers.sp == original_sp.wrapping_sub(1)
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && (!is_nmi || !snapshot.architectural_state.iff1)
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::RstReturnLow {
                        opcode,
                        instruction_address,
                        original_sp,
                        return_pc,
                        target_pc,
                        is_nmi,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_return_pc = if is_nmi {
                            instruction_address
                        } else {
                            instruction_address.wrapping_add(1)
                        };
                        let expected_target_pc = if is_nmi {
                            0x0066
                        } else {
                            u16::from(opcode & 0x38)
                        };
                        let opcode_valid = if is_nmi {
                            opcode == 0xFF
                        } else {
                            opcode & 0xC7 == 0xC7
                        };
                        state.data == return_pc as u8
                            && opcode_valid
                            && return_pc == expected_return_pc
                            && target_pc == expected_target_pc
                            && snapshot.registers.pc == return_pc
                            && snapshot.registers.sp == original_sp.wrapping_sub(2)
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && (!is_nmi || !snapshot.architectural_state.iff1)
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::PushHigh {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        stack_pair_prefix_valid(prefix, pair, pair.push_opcode(), true)
                            && state.data == (pair_value >> 8) as u8
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp.wrapping_sub(1)
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == pair_value
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(1) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::PushLow {
                        instruction_address,
                        original_sp,
                        prefix,
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        stack_pair_prefix_valid(prefix, pair, pair.push_opcode(), true)
                            && state.data == pair_value as u8
                            && snapshot.registers.pc
                                == instruction_address.wrapping_add(if prefix.is_some() {
                                    2
                                } else {
                                    1
                                })
                            && snapshot.registers.sp == original_sp.wrapping_sub(2)
                            && read_stack_pair(
                                &snapshot.registers,
                                &snapshot.architectural_state,
                                pair,
                            ) == pair_value
                            && snapshot.architectural_state.f == previous_flags
                            && snapshot.registers.r == refresh_after_m1
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                };
                if state.transaction_id.checked_add(1) != Some(snapshot.next_transaction_id)
                    || state.address != expected_address
                    || !data_valid
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::MemoryWrite(MemoryWriteState {
                    transaction_id: state.transaction_id,
                    address: state.address,
                    data: state.data,
                    phase: state.phase,
                    purpose: state.purpose,
                })
            }
            Z80ExecutionSnapshot::IoRead(state) => {
                let source_valid = match state.source {
                    IoReadSource::EdBlockIoInput(context) => {
                        ed_block_io_context_valid(context, snapshot.next_transaction_id)
                            && ed_block_io_is_input(context.opcode)
                            && state.port_address == context.port_address
                            && state.previous_flags == context.previous_flags
                            && state.transaction_id
                                == context.second_m1_transaction_id.wrapping_add(1)
                            && snapshot.registers.pc == context.instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == context.original_hl
                            && snapshot.registers.bc
                                == ((u16::from(((context.original_bc >> 8) as u8).wrapping_sub(1))
                                    << 8)
                                    | (context.original_bc & 0x00FF))
                            && snapshot.registers.a == context.original_a
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == context.previous_q
                            && snapshot.architectural_state.wz == context.previous_wz
                    }
                    IoReadSource::ImmediateAccumulator => {
                        (state.port_address >> 8) as u8 == snapshot.registers.a
                    }
                    IoReadSource::EdDiscard(context) => {
                        state.port_address == snapshot.registers.bc
                            && state.transaction_id
                                == context.second_m1_transaction_id.wrapping_add(1)
                            && snapshot.registers.pc == context.instruction_address.wrapping_add(2)
                            && snapshot.registers.r == context.refresh_after_m1
                            && state.previous_flags == context.previous_flags
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.q == context.previous_q
                            && snapshot.architectural_state.q_previous
                                == context.previous_q_previous
                            && snapshot.architectural_state.wz == context.previous_wz
                    }
                    IoReadSource::Register(register) => {
                        state.port_address == snapshot.registers.bc
                            && ed_in_register(state.source.instruction_opcode()) == Some(register)
                    }
                };
                let transaction_sequence_valid = match state.source {
                    IoReadSource::EdBlockIoInput(context) => {
                        state.transaction_id.checked_add(1)
                            == context.second_m1_transaction_id.checked_add(2)
                            && state.transaction_id.checked_add(2)
                                == Some(snapshot.next_transaction_id)
                    }
                    _ => state.transaction_id.checked_add(1) == Some(snapshot.next_transaction_id),
                };
                if !transaction_sequence_valid
                    || state.previous_flags != snapshot.architectural_state.f
                    || !source_valid
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::IoRead(IoReadState {
                    transaction_id: state.transaction_id,
                    port_address: state.port_address,
                    phase: state.phase,
                    source: state.source,
                    previous_flags: state.previous_flags,
                })
            }
            Z80ExecutionSnapshot::IoWrite(state) => {
                let source_valid = match state.source {
                    IoWriteSource::EdBlockIoOutput { context, value } => {
                        let Some(result) = ed_block_io_result(context, value) else {
                            return Err(Z80Error::InvalidSnapshot);
                        };
                        ed_block_io_context_valid(context, snapshot.next_transaction_id)
                            && !ed_block_io_is_input(context.opcode)
                            && state.port_address == context.port_address
                            && state.data == value
                            && state.transaction_id
                                == context.second_m1_transaction_id.wrapping_add(2)
                            && snapshot.registers.pc == context.instruction_address.wrapping_add(2)
                            && snapshot.registers.hl == result.next_hl
                            && snapshot.registers.bc == result.next_bc
                            && snapshot.registers.a == context.original_a
                            && snapshot.registers.r == context.refresh_after_m1
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.q == Some(0)
                            && snapshot.architectural_state.q_previous == context.previous_q
                            && snapshot.architectural_state.wz == context.previous_wz
                    }
                    IoWriteSource::EdZero(context) => {
                        state.port_address == snapshot.registers.bc
                            && state.transaction_id
                                == context.second_m1_transaction_id.wrapping_add(1)
                            && snapshot.registers.pc == context.instruction_address.wrapping_add(2)
                            && snapshot.registers.r == context.refresh_after_m1
                            && state.data == 0
                            && snapshot.architectural_state.f == context.previous_flags
                            && snapshot.architectural_state.q == context.previous_q
                            && snapshot.architectural_state.q_previous
                                == context.previous_q_previous
                            && snapshot.architectural_state.wz == context.previous_wz
                    }
                    IoWriteSource::ImmediateAccumulator => {
                        (state.port_address >> 8) as u8 == snapshot.registers.a
                            && state.data == snapshot.registers.a
                    }
                    IoWriteSource::Register(register) => {
                        state.port_address == snapshot.registers.bc
                            && state.data == snapshot.registers.read_register8(register)
                    }
                };
                if state.transaction_id.checked_add(1) != Some(snapshot.next_transaction_id)
                    || !source_valid
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::IoWrite(IoWriteState {
                    transaction_id: state.transaction_id,
                    port_address: state.port_address,
                    data: state.data,
                    phase: state.phase,
                    source: state.source,
                })
            }
            Z80ExecutionSnapshot::InternalTState(state) => {
                let indexed_memory_valid = indexed_memory_internal_state_valid(
                    InternalTStateState {
                        transaction_id: state.transaction_id,
                        instruction_address: state.instruction_address,
                        opcode: state.opcode,
                        register_pair: state.register_pair,
                        index_target: state.index_target,
                        source_is_index: state.source_is_index,
                        original_value: state.original_value,
                        source_value: state.source_value,
                        result: state.result,
                        previous_flags: state.previous_flags,
                        result_flags: state.result_flags,
                        refresh_after_m1: state.refresh_after_m1,
                        phase: state.phase,
                    },
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                );
                let indexed_cb_valid = indexed_cb_internal_state_valid(
                    InternalTStateState {
                        transaction_id: state.transaction_id,
                        instruction_address: state.instruction_address,
                        opcode: state.opcode,
                        register_pair: state.register_pair,
                        index_target: state.index_target,
                        source_is_index: state.source_is_index,
                        original_value: state.original_value,
                        source_value: state.source_value,
                        result: state.result,
                        previous_flags: state.previous_flags,
                        result_flags: state.result_flags,
                        refresh_after_m1: state.refresh_after_m1,
                        phase: state.phase,
                    },
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                );
                let inc_dec_valid = if state.index_target.is_none()
                    && !state.source_is_index
                    && let Some((expected_pair, is_increment)) =
                        inc_dec_register_pair_operation(state.opcode)
                {
                    let expected_result = if is_increment {
                        state.original_value.wrapping_add(1)
                    } else {
                        state.original_value.wrapping_sub(1)
                    };
                    state.source_value.is_none()
                        && matches!(
                            state.phase,
                            InternalTStatePhase::T5 | InternalTStatePhase::T6
                        )
                        && state.register_pair == expected_pair
                        && snapshot.registers.read_register_pair(state.register_pair)
                            == state.original_value
                        && state.result == expected_result
                        && state.result_flags == state.previous_flags
                } else {
                    false
                };
                let add_hl_valid = if state.index_target.is_none()
                    && !state.source_is_index
                    && let Some(expected_pair) = add_hl_register_pair_operation(state.opcode)
                {
                    if let Some(source_value) = state.source_value {
                        matches!(
                            state.phase,
                            InternalTStatePhase::T5
                                | InternalTStatePhase::T6
                                | InternalTStatePhase::T7
                                | InternalTStatePhase::T8
                                | InternalTStatePhase::T9
                                | InternalTStatePhase::T10
                                | InternalTStatePhase::T11
                        ) && state.register_pair == expected_pair
                            && snapshot.registers.hl == state.original_value
                            && snapshot.registers.read_register_pair(expected_pair) == source_value
                            && state.result == state.original_value.wrapping_add(source_value)
                            && state.result_flags
                                == add_hl_flags(
                                    state.previous_flags,
                                    state.original_value,
                                    source_value,
                                )
                    } else {
                        false
                    }
                } else {
                    false
                };
                let index_inc_dec_valid = match state.index_target {
                    Some(prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy))
                        if matches!(state.opcode, 0x23 | 0x2B) =>
                    {
                        let original = match prefix {
                            M1Prefix::IndexIx => snapshot.architectural_state.ix,
                            M1Prefix::IndexIy => snapshot.architectural_state.iy,
                            _ => unreachable!(),
                        };
                        let expected_result = if state.opcode == 0x23 {
                            original.wrapping_add(1)
                        } else {
                            original.wrapping_sub(1)
                        };
                        state.register_pair == Z80RegisterPair::HL
                            && state.source_value.is_none()
                            && !state.source_is_index
                            && matches!(
                                state.phase,
                                InternalTStatePhase::T9 | InternalTStatePhase::T10
                            )
                            && original == state.original_value
                            && state.result == expected_result
                            && state.result_flags == state.previous_flags
                    }
                    _ => false,
                };
                let index_add_valid = match state.index_target {
                    Some(prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy))
                        if index_add_register_pair_operation(state.opcode).is_some() =>
                    {
                        let expected_pair = index_add_register_pair_operation(state.opcode)
                            .ok_or(Z80Error::InvalidSnapshot)?;
                        let original = match prefix {
                            M1Prefix::IndexIx => snapshot.architectural_state.ix,
                            M1Prefix::IndexIy => snapshot.architectural_state.iy,
                            _ => unreachable!(),
                        };
                        if let Some(source_value) = state.source_value {
                            let source_valid = if state.opcode == 0x29 {
                                state.source_is_index && source_value == original
                            } else {
                                !state.source_is_index
                                    && snapshot.registers.read_register_pair(expected_pair)
                                        == source_value
                            };
                            matches!(
                                state.phase,
                                InternalTStatePhase::T9
                                    | InternalTStatePhase::T10
                                    | InternalTStatePhase::T11
                                    | InternalTStatePhase::T12
                                    | InternalTStatePhase::T13
                                    | InternalTStatePhase::T14
                                    | InternalTStatePhase::T15
                            ) && state.register_pair == expected_pair
                                && original == state.original_value
                                && source_valid
                                && state.result == original.wrapping_add(source_value)
                                && state.result_flags
                                    == add_hl_flags(state.previous_flags, original, source_value)
                        } else {
                            false
                        }
                    }
                    _ => false,
                };
                let ed_adc_sbc_hl_valid = if state.index_target.is_none()
                    && !state.source_is_index
                    && ed_adc_sbc_hl_operation(state.opcode).is_some()
                {
                    let (expected_pair, _) =
                        ed_adc_sbc_hl_operation(state.opcode).ok_or(Z80Error::InvalidSnapshot)?;
                    if let Some(source_value) = state.source_value {
                        matches!(
                            state.phase,
                            InternalTStatePhase::T5
                                | InternalTStatePhase::T6
                                | InternalTStatePhase::T7
                                | InternalTStatePhase::T8
                                | InternalTStatePhase::T9
                                | InternalTStatePhase::T10
                                | InternalTStatePhase::T11
                        ) && state.register_pair == expected_pair
                            && snapshot.registers.hl == state.original_value
                            && snapshot.registers.read_register_pair(expected_pair) == source_value
                            && ed_adc_sbc_hl_result(
                                state.opcode,
                                state.original_value,
                                source_value,
                                state.previous_flags,
                            ) == Some((state.result, state.result_flags))
                    } else {
                        false
                    }
                } else {
                    false
                };
                let expected_pc = if indexed_memory_valid || indexed_cb_valid {
                    state.instruction_address.wrapping_add(
                        if indexed_cb_valid || state.opcode == 0x36 {
                            2
                        } else {
                            1
                        },
                    )
                } else {
                    state
                        .instruction_address
                        .wrapping_add(if state.index_target.is_some() { 2 } else { 1 })
                };
                let transaction_sequence_valid = if indexed_memory_valid || indexed_cb_valid {
                    state.transaction_id.checked_add(1) == Some(snapshot.next_transaction_id)
                } else {
                    state.transaction_id.checked_add(2) == Some(snapshot.next_transaction_id)
                };
                if !transaction_sequence_valid
                    || expected_pc != snapshot.registers.pc
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || (!inc_dec_valid
                        && !add_hl_valid
                        && !ed_adc_sbc_hl_valid
                        && !index_inc_dec_valid
                        && !index_add_valid
                        && !indexed_memory_valid
                        && !indexed_cb_valid)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::InternalTState(InternalTStateState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    register_pair: state.register_pair,
                    index_target: state.index_target,
                    source_is_index: state.source_is_index,
                    original_value: state.original_value,
                    source_value: state.source_value,
                    result: state.result,
                    previous_flags: state.previous_flags,
                    result_flags: state.result_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Z80ExecutionSnapshot::InterruptMode2PreWrite(state) => {
                let context = state.context;
                if state.transaction_id != context.m1_transaction_id
                    || !interrupt_mode2_context_valid(
                        context, snapshot.registers, snapshot.architectural_state,
                        context.original_registers.sp,
                    )
                    || state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || state.transaction_id.checked_add(5).is_none()
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::InterruptMode2PreWrite(InterruptMode2PreWriteState {
                    transaction_id: state.transaction_id,
                    context,
                })
            }
            Z80ExecutionSnapshot::RstPreWrite(state) => {
                let expected_return_pc = if state.is_nmi {
                    state.instruction_address
                } else {
                    state.instruction_address.wrapping_add(1)
                };
                let expected_target_pc = if state.is_nmi {
                    0x0066
                } else {
                    u16::from(state.opcode & 0x38)
                };
                let opcode_valid = if state.is_nmi {
                    state.opcode == 0xFF
                } else {
                    state.opcode & 0xC7 == 0xC7
                };
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || !opcode_valid
                    || state.return_pc != expected_return_pc
                    || state.target_pc != expected_target_pc
                    || snapshot.registers.pc != state.return_pc
                    || snapshot.registers.sp != state.original_sp
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || (state.is_nmi && snapshot.architectural_state.iff1)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::RstPreWrite(RstPreWriteState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    return_pc: state.return_pc,
                    target_pc: state.target_pc,
                    is_nmi: state.is_nmi,
                    original_sp: state.original_sp,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                })
            }
            Z80ExecutionSnapshot::PushPreWrite(state) => {
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || !stack_pair_prefix_valid(state.prefix, state.pair, state.opcode, true)
                    || snapshot.registers.pc
                        != state
                            .instruction_address
                            .wrapping_add(if state.prefix.is_some() { 2 } else { 1 })
                    || snapshot.registers.sp != state.original_sp
                    || read_stack_pair(
                        &snapshot.registers,
                        &snapshot.architectural_state,
                        state.pair,
                    ) != state.pair_value
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::PushPreWrite(PushPreWriteState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    prefix: state.prefix,
                    pair: state.pair,
                    original_sp: state.original_sp,
                    pair_value: state.pair_value,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                })
            }
            Z80ExecutionSnapshot::DjnzPreRead(state) => {
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || snapshot.registers.pc != state.instruction_address.wrapping_add(1)
                    || snapshot.registers.read_register8(Z80Register8::B) != state.original_b
                    || state.decremented_b != state.original_b.wrapping_sub(1)
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::DjnzPreRead(DjnzPreReadState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    original_b: state.original_b,
                    decremented_b: state.decremented_b,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                })
            }
            Z80ExecutionSnapshot::DjnzTaken(state) => {
                let sequential_pc = state.instruction_address.wrapping_add(2);
                let expected_target = sequential_pc.wrapping_add(state.displacement as i16 as u16);
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || snapshot.registers.pc != sequential_pc
                    || state.target_pc != expected_target
                    || state.decremented_b == 0
                    || snapshot.registers.read_register8(Z80Register8::B) != state.decremented_b
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || !matches!(
                        state.phase,
                        InternalTStatePhase::T9
                            | InternalTStatePhase::T10
                            | InternalTStatePhase::T11
                            | InternalTStatePhase::T12
                            | InternalTStatePhase::T13
                    )
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::DjnzTaken(DjnzTakenState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    displacement: state.displacement,
                    target_pc: state.target_pc,
                    decremented_b: state.decremented_b,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Z80ExecutionSnapshot::ExSpHl(state) => {
                let expected_next = match state.phase {
                    InternalTStatePhase::T12 | InternalTStatePhase::T13 => {
                        state.transaction_id.checked_add(5)
                    }
                    _ => None,
                };
                if expected_next != Some(snapshot.next_transaction_id)
                    || snapshot.registers.pc
                        != state
                            .instruction_address
                            .wrapping_add(if state.prefix.is_some() { 2 } else { 1 })
                    || snapshot.registers.sp != state.original_sp
                    || !stack_pair_prefix_matches(state.prefix, state.pair)
                    || read_stack_pair(
                        &snapshot.registers,
                        &snapshot.architectural_state,
                        state.pair,
                    ) != state.original_hl
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::ExSpHl(ExSpHlState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    original_sp: state.original_sp,
                    prefix: state.prefix,
                    pair: state.pair,
                    original_hl: state.original_hl,
                    memory_word: state.memory_word,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Z80ExecutionSnapshot::LdSpHl(state) => {
                let index_form = matches!(state.prefix, M1Prefix::IndexIx | M1Prefix::IndexIy);
                let source_value = match state.prefix {
                    M1Prefix::Base => snapshot.registers.hl,
                    M1Prefix::IndexIx => snapshot.architectural_state.ix,
                    M1Prefix::IndexIy => snapshot.architectural_state.iy,
                    M1Prefix::Ed | M1Prefix::Cb => return Err(Z80Error::InvalidSnapshot),
                };
                let expected_pc =
                    state
                        .instruction_address
                        .wrapping_add(if index_form { 2 } else { 1 });
                let valid_phase = if index_form {
                    matches!(
                        state.phase,
                        InternalTStatePhase::T9 | InternalTStatePhase::T10
                    )
                } else {
                    matches!(
                        state.phase,
                        InternalTStatePhase::T5 | InternalTStatePhase::T6
                    )
                };
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || state.opcode != 0xF9
                    || snapshot.registers.pc != expected_pc
                    || source_value != state.original_hl
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || !valid_phase
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::LdSpHl(LdSpHlState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    prefix: state.prefix,
                    original_hl: state.original_hl,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Z80ExecutionSnapshot::RetCcTakenPreRead(state) => {
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || snapshot.registers.pc != state.instruction_address.wrapping_add(1)
                    || snapshot.registers.sp != state.original_sp
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || state.opcode & 0xC7 != 0xC0
                    || jump_condition(state.opcode, state.previous_flags) != Some(true)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::RetCcTakenPreRead(RetCcTakenPreReadState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    original_sp: state.original_sp,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                })
            }
            Z80ExecutionSnapshot::RetCcNotTaken(state) => {
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || snapshot.registers.pc != state.instruction_address.wrapping_add(1)
                    || snapshot.registers.sp != state.original_sp
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || state.opcode & 0xC7 != 0xC0
                    || jump_condition(state.opcode, state.previous_flags) != Some(false)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::RetCcNotTaken(RetCcNotTakenState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    original_sp: state.original_sp,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                })
            }
            Z80ExecutionSnapshot::EdBlockIoInitialInternal(state) => {
                if !ed_block_io_initial_state_valid(
                    state,
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                ) {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::EdBlockIoInitialInternal(state.into())
            }
            Z80ExecutionSnapshot::EdBlockIoRepeatInternal(state) => {
                if !ed_block_io_repeat_state_valid(
                    state,
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                ) {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::EdBlockIoRepeatInternal(state.into())
            }
            Z80ExecutionSnapshot::EdBlockCompareInternal(state) => {
                if !ed_block_compare_internal_state_valid(
                    state,
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                ) {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::EdBlockCompareInternal(state.into())
            }
            Z80ExecutionSnapshot::EdBlockTransferInternal(state) => {
                if !ed_block_transfer_internal_state_valid(
                    state,
                    snapshot.registers,
                    snapshot.architectural_state,
                    snapshot.next_transaction_id,
                ) {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::EdBlockTransferInternal(state.into())
            }
            Z80ExecutionSnapshot::EdNibbleRotate(state) => {
                let expected = ed_nibble_rotate_result(
                    state.opcode,
                    state.original_a,
                    state.sampled_value,
                    state.previous_flags,
                );
                if snapshot.architectural_state.halted
                    || expected != Some((state.result_a, state.result_memory, state.result_flags))
                    || !matches!(state.opcode, 0x67 | 0x6F)
                    || state.instruction_address.wrapping_add(2) != snapshot.registers.pc
                    || snapshot.registers.hl != state.original_hl
                    || snapshot.registers.a != state.original_a
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.architectural_state.q != Some(0)
                    || snapshot.architectural_state.q_previous != state.previous_q
                    || snapshot.architectural_state.wz != state.previous_wz
                    || snapshot.registers.r != state.refresh_after_m1
                    || !(1..=4).contains(&state.remaining_tstates)
                    || ed_nibble_rotate_phase(state.remaining_tstates).is_none()
                    || state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::EdNibbleRotate(state.into())
            }
            Z80ExecutionSnapshot::EdLoadSpecialRegister(state) => {
                let original_target_value = match state.target {
                    EdLoadSpecialRegisterTarget::I
                    | EdLoadSpecialRegisterTarget::AccumulatorFromI => snapshot.registers.i,
                    EdLoadSpecialRegisterTarget::R
                    | EdLoadSpecialRegisterTarget::AccumulatorFromR => snapshot.registers.r,
                };
                if snapshot.architectural_state.halted
                    || ed_load_special_register_target(state.opcode) != Some(state.target)
                    || state.phase != InternalTStatePhase::T5
                    || state.instruction_address.wrapping_add(2) != snapshot.registers.pc
                    || state.source_a != snapshot.registers.a
                    || state.original_target_value != original_target_value
                    || state.previous_flags != snapshot.architectural_state.f
                    || state.refresh_after_m1 != snapshot.registers.r
                    || state.transaction_id.checked_add(1) != Some(snapshot.next_transaction_id)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::EdLoadSpecialRegister(state.into())
            }
            Z80ExecutionSnapshot::RelativeJump(state) => {
                let sequential_pc = state.instruction_address.wrapping_add(2);
                let expected_target = sequential_pc.wrapping_add(state.displacement as i16 as u16);
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || snapshot.registers.pc != sequential_pc
                    || state.target_pc != expected_target
                    || !(state.opcode == 0x18
                        || relative_jump_condition(state.opcode, state.previous_flags)
                            == Some(true))
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || !matches!(
                        state.phase,
                        InternalTStatePhase::T8
                            | InternalTStatePhase::T9
                            | InternalTStatePhase::T10
                            | InternalTStatePhase::T11
                            | InternalTStatePhase::T12
                    )
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::RelativeJump(RelativeJumpState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    displacement: state.displacement,
                    target_pc: state.target_pc,
                    previous_flags: state.previous_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Z80ExecutionSnapshot::InstructionBoundary { opcode }
                if opcode == 0x00
                    || opcode == 0xC9
                    || opcode == 0xCD
                    || opcode & 0xC7 == 0xC0
                    || opcode & 0xC7 == 0xC4
                    || opcode & 0xC7 == 0xC7
                    || matches!(
                        opcode,
                        0x07 | 0x08 | 0x0F | 0x17 | 0x1F | 0xD9 | 0xEB | 0xF9
                    )
                    || matches!(
                        opcode,
                        0xC1 | 0xD1 | 0xE1 | 0xF1 | 0xC5 | 0xD5 | 0xE5 | 0xF5
                    )
                    || opcode == 0x10
                    || opcode == 0x18
                    || relative_jump_condition(opcode, 0).is_some()
                    || opcode == 0x01
                    || opcode == 0x11
                    || opcode == 0x21
                    || opcode == 0x31
                    || opcode == 0x22
                    || opcode == 0x2A
                    || opcode == 0x3A
                    || opcode == 0xC3
                    || opcode == 0xE3
                    || (opcode == 0x76 && snapshot.architectural_state.halted)
                    || opcode == 0xE9
                    || (opcode & 0xC7) == 0xC2
                    || opcode == 0x32
                    || opcode == 0x3E
                    || opcode == 0x0A
                    || opcode == 0x1A
                    || opcode == 0x7E
                    || opcode == 0x02
                    || opcode == 0x12
                    || opcode == 0x70
                    || opcode == 0x71
                    || opcode == 0x72
                    || opcode == 0x73
                    || opcode == 0x74
                    || opcode == 0x75
                    || opcode == 0x77
                    || opcode == 0x36
                    || opcode == 0x46
                    || opcode == 0x4E
                    || opcode == 0x56
                    || opcode == 0x5E
                    || opcode == 0x66
                    || opcode == 0x6E
                    || opcode == 0xDB
                    || opcode == 0xD3
                    || register_transfer_fields(opcode).is_some()
                    || alu8_register_operation(opcode).is_some()
                    || inc_dec_register_operation(opcode).is_some()
                    || inc_dec_register_pair_operation(opcode).is_some()
                    || add_hl_register_pair_operation(opcode).is_some()
                    || alu8_immediate_operation(opcode).is_some()
                    || alu8_indirect_hl_operation(opcode).is_some() =>
            {
                Execution::InstructionBoundary { opcode }
            }
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: M1Prefix::Ed,
                opcode,
            } if ed_neg_alias(opcode)
                || ed_in_register(opcode).is_some()
                || ed_absolute_pair_transfer(opcode).is_some()
                || ed_load_special_register_target(opcode).is_some()
                || matches!(
                    opcode,
                    0x67 | 0x6F
                        | 0xA0
                        | 0xA1
                        | 0xA2
                        | 0xA3
                        | 0xA8
                        | 0xA9
                        | 0xAA
                        | 0xAB
                        | 0xB0
                        | 0xB1
                        | 0xB2
                        | 0xB3
                        | 0xB8
                        | 0xB9
                        | 0xBA
                        | 0xBB
                )
                || (opcode & 0xC7 == 0x45
                    && snapshot.architectural_state.iff1 == snapshot.architectural_state.iff2)
                || ed_interrupt_mode(opcode)
                    == Some(snapshot.architectural_state.interrupt_mode) =>
            {
                Execution::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode,
                }
            }
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy),
                opcode,
            } if matches!(
                opcode,
                0x21 | 0x22
                    | 0x2A
                    | 0xE1
                    | 0xE3
                    | 0xE5
                    | 0xE9
                    | 0x09
                    | 0x19
                    | 0x23
                    | 0x29
                    | 0x2B
                    | 0x39
                    | 0xF9
                    | 0x24
                    | 0x25
                    | 0x26
                    | 0x2C
                    | 0x2D
                    | 0x2E
                    | 0x36
                    | 0x46
                    | 0x4E
                    | 0x56
                    | 0x5E
                    | 0x66
                    | 0x6E
                    | 0x70
                    | 0x71
                    | 0x72
                    | 0x73
                    | 0x74
                    | 0x75
                    | 0x77
                    | 0x7E
            ) || is_indexed_memory_alu_e4b_opcode(opcode)
                || is_indexed_memory_inc_dec_e4c_opcode(opcode)
                || indexed_half_register_transfer_fields(opcode).is_some()
                || indexed_half_alu_operation(opcode).is_some() =>
            {
                Execution::PrefixedInstructionBoundary { prefix, opcode }
            }
            Z80ExecutionSnapshot::IndexedCbInstructionBoundary {
                prefix: prefix @ (M1Prefix::IndexIx | M1Prefix::IndexIy),
                opcode,
            } => Execution::IndexedCbInstructionBoundary { prefix, opcode },
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: M1Prefix::Cb,
                opcode,
            } if cb_rotate_shift_operation(opcode).is_some()
                || cb_bit_res_set_operation(opcode).is_some()
                || opcode & 0xC7 == 0x46
                || (opcode & 0x07 == 0x06 && opcode & 0xC0 != 0x40) =>
            {
                Execution::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Cb,
                    opcode,
                }
            }
            Z80ExecutionSnapshot::Fault { opcode, address } => Execution::Fault { opcode, address },
            _ => return Err(Z80Error::InvalidSnapshot),
        };
        Ok(Self {
            registers: snapshot.registers,
            architectural_state: snapshot.architectural_state,
            owner: snapshot.owner,
            generation: snapshot.generation,
            next_transaction_id: snapshot.next_transaction_id,
            execution,
        })
    }
}

fn indexed_half_alu_operation(opcode: u8) -> Option<(Alu8Operation, u8)> {
    if !(0x80..=0xBF).contains(&opcode) || !matches!(opcode & 0x07, 4 | 5) {
        return None;
    }
    let (operation, _) = alu8_register_operation(opcode)?;
    Some((operation, opcode & 0x07))
}

fn indexed_half_register_transfer_fields(opcode: u8) -> Option<(u8, u8)> {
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

fn read_indexed_half_register(
    field: u8,
    prefix: M1Prefix,
    registers: &Z80Registers,
    architectural_state: &Z80ArchitecturalState,
) -> u8 {
    match field {
        4 => {
            let index = match prefix {
                M1Prefix::IndexIx => architectural_state.ix,
                M1Prefix::IndexIy => architectural_state.iy,
                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => unreachable!(),
            };
            (index >> 8) as u8
        }
        5 => {
            let index = match prefix {
                M1Prefix::IndexIx => architectural_state.ix,
                M1Prefix::IndexIy => architectural_state.iy,
                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => unreachable!(),
            };
            index as u8
        }
        _ => registers.read_register8(
            Z80Register8::from_opcode_field(field).expect("non-memory register field"),
        ),
    }
}

fn write_indexed_half_register(
    field: u8,
    value: u8,
    prefix: M1Prefix,
    registers: &mut Z80Registers,
    architectural_state: &mut Z80ArchitecturalState,
) {
    match field {
        4 => {
            let index = match prefix {
                M1Prefix::IndexIx => &mut architectural_state.ix,
                M1Prefix::IndexIy => &mut architectural_state.iy,
                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => unreachable!(),
            };
            *index = (u16::from(value) << 8) | (*index & 0x00FF);
        }
        5 => {
            let index = match prefix {
                M1Prefix::IndexIx => &mut architectural_state.ix,
                M1Prefix::IndexIy => &mut architectural_state.iy,
                M1Prefix::Base | M1Prefix::Ed | M1Prefix::Cb => unreachable!(),
            };
            *index = (*index & 0xFF00) | u16::from(value);
        }
        _ => registers.write_register8(
            Z80Register8::from_opcode_field(field).expect("non-memory register field"),
            value,
        ),
    }
}

fn jump_condition_matches(opcode: u8, flags: u8, condition_taken: bool) -> bool {
    if opcode == 0xC3 {
        condition_taken
    } else {
        jump_condition(opcode, flags) == Some(condition_taken)
    }
}

fn relative_jump_condition(opcode: u8, flags: u8) -> Option<bool> {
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

fn jump_condition(opcode: u8, flags: u8) -> Option<bool> {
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

fn alu8_immediate_operation(opcode: u8) -> Option<Alu8Operation> {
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

fn alu8_indirect_hl_operation(opcode: u8) -> Option<Alu8Operation> {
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

fn alu8_register_operation(opcode: u8) -> Option<(Alu8Operation, Z80Register8)> {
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

fn inc_dec_register_pair_operation(opcode: u8) -> Option<(Z80RegisterPair, bool)> {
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

fn add_hl_register_pair_operation(opcode: u8) -> Option<Z80RegisterPair> {
    match opcode {
        0x09 => Some(Z80RegisterPair::BC),
        0x19 => Some(Z80RegisterPair::DE),
        0x29 => Some(Z80RegisterPair::HL),
        0x39 => Some(Z80RegisterPair::SP),
        _ => None,
    }
}

fn index_add_register_pair_operation(opcode: u8) -> Option<Z80RegisterPair> {
    match opcode {
        0x09 => Some(Z80RegisterPair::BC),
        0x19 => Some(Z80RegisterPair::DE),
        0x29 => Some(Z80RegisterPair::HL),
        0x39 => Some(Z80RegisterPair::SP),
        _ => None,
    }
}

fn ed_adc_sbc_hl_operation(opcode: u8) -> Option<(Z80RegisterPair, bool)> {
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

fn ed_adc_sbc_hl_result(opcode: u8, lhs: u16, rhs: u16, previous_flags: u8) -> Option<(u16, u8)> {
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

fn add_hl_flags(previous_flags: u8, lhs: u16, rhs: u16) -> u8 {
    let sum = u32::from(lhs) + u32::from(rhs);
    let half_carry = (lhs & 0x0FFF) + (rhs & 0x0FFF) > 0x0FFF;
    (previous_flags & 0xEC)
        | if half_carry { 0x10 } else { 0 }
        | if sum > 0xFFFF { 0x01 } else { 0 }
}

fn next_internal_tstate_phase(phase: InternalTStatePhase) -> Option<InternalTStatePhase> {
    match phase {
        InternalTStatePhase::T5 => Some(InternalTStatePhase::T6),
        InternalTStatePhase::T6 => Some(InternalTStatePhase::T7),
        InternalTStatePhase::T7 => Some(InternalTStatePhase::T8),
        InternalTStatePhase::T8 => Some(InternalTStatePhase::T9),
        InternalTStatePhase::T9 => Some(InternalTStatePhase::T10),
        InternalTStatePhase::T10 => Some(InternalTStatePhase::T11),
        InternalTStatePhase::T11 => Some(InternalTStatePhase::T12),
        InternalTStatePhase::T12 => Some(InternalTStatePhase::T13),
        InternalTStatePhase::T13 => Some(InternalTStatePhase::T14),
        InternalTStatePhase::T14 => Some(InternalTStatePhase::T15),
        InternalTStatePhase::T15
        | InternalTStatePhase::T16
        | InternalTStatePhase::T17
        | InternalTStatePhase::T18
        | InternalTStatePhase::T19
        | InternalTStatePhase::T20
        | InternalTStatePhase::T21 => None,
    }
}

fn inc_dec_register_operation(opcode: u8) -> Option<(Z80Register8, bool)> {
    let is_increment = opcode & 0xC7 == 0x04;
    let is_decrement = opcode & 0xC7 == 0x05;
    if !is_increment && !is_decrement {
        return None;
    }

    let register = Z80Register8::from_opcode_field((opcode >> 3) & 0x07)?;
    Some((register, is_increment))
}

fn register_transfer_fields(opcode: u8) -> Option<(Z80Register8, Z80Register8)> {
    if opcode & 0xC0 != 0x40 {
        return None;
    }

    let destination = Z80Register8::from_opcode_field((opcode >> 3) & 0x07)?;
    let source = Z80Register8::from_opcode_field(opcode & 0x07)?;
    Some((destination, source))
}

fn validate_wait_observation(
    expected_key: TransactionKey,
    observation: WaitObservation,
    is_tw: bool,
) -> Result<(), Z80Error> {
    let expected_boundary = if is_tw {
        WaitBoundary::TwFalling
    } else {
        WaitBoundary::T2Falling
    };
    if observation.key() != expected_key
        || observation.source() == WaitSource::AutomaticTw
        || observation.boundary() != expected_boundary
        || (is_tw && observation.sample_id() == 0)
        || (!is_tw && observation.sample_id() != 0)
    {
        return Err(Z80Error::InvalidWaitObservation);
    }
    Ok(())
}

fn memory_write_pins(write: MemoryWriteState) -> MemoryWritePins {
    let (mreq_n, wr_n, wait_sample, commit_boundary) = match write.phase {
        MemoryWritePhase::T1 => (true, true, false, false),
        MemoryWritePhase::T2 | MemoryWritePhase::Wait => (false, false, true, false),
        MemoryWritePhase::T3 => (false, false, false, true),
    };
    MemoryWritePins {
        transaction_id: write.transaction_id,
        phase: write.phase,
        address: write.address,
        data: write.data,
        m1_n: true,
        mreq_n,
        rd_n: true,
        wr_n,
        rfsh_n: true,
        wait_sample,
        commit_boundary,
    }
}

fn memory_read_pins(read: MemoryReadState) -> MemoryReadPins {
    let (mreq_n, rd_n, wait_sample, data_sample, transaction_complete) = match read.phase {
        MemoryReadPhase::T1 => (true, true, false, false, false),
        MemoryReadPhase::T2 | MemoryReadPhase::Wait => (false, false, true, false, false),
        MemoryReadPhase::T3 => (
            false,
            false,
            false,
            true,
            !matches!(
                read.purpose,
                MemoryReadPurpose::IncDecIndirectHl { .. }
                    | MemoryReadPurpose::CallAddressHigh { .. }
                    | MemoryReadPurpose::ExSpHlHigh { .. }
                    | MemoryReadPurpose::CbBit { .. }
                    | MemoryReadPurpose::CbMemory { .. }
            ),
        ),
        MemoryReadPhase::T4 => (true, true, false, false, true),
    };
    MemoryReadPins {
        transaction_id: read.transaction_id,
        phase: read.phase,
        address: read.address,
        m1_n: true,
        mreq_n,
        rd_n,
        rfsh_n: true,
        wait_sample,
        data_sample,
        transaction_complete,
    }
}

fn io_read_pins(read: IoReadState) -> IoReadPins {
    let active = read.phase != IoCyclePhase::T1;
    let wait_sample = matches!(
        read.phase,
        IoCyclePhase::T2 | IoCyclePhase::TwAutomatic | IoCyclePhase::TwExternal
    );
    IoReadPins {
        transaction_id: read.transaction_id,
        phase: read.phase,
        port_address: read.port_address,
        iorq_n: !active,
        rd_n: !active,
        wait_sample,
        data_sample: read.phase == IoCyclePhase::T3,
    }
}

fn io_write_pins(write: IoWriteState) -> IoWritePins {
    let active = write.phase != IoCyclePhase::T1;
    let wait_sample = matches!(
        write.phase,
        IoCyclePhase::T2 | IoCyclePhase::TwAutomatic | IoCyclePhase::TwExternal
    );
    IoWritePins {
        transaction_id: write.transaction_id,
        phase: write.phase,
        port_address: write.port_address,
        data: write.data,
        iorq_n: !active,
        wr_n: !active,
        wait_sample,
        device_commit_pending: write.phase == IoCyclePhase::T3,
    }
}

fn interrupt_acknowledge_pins(
    state: InterruptAcknowledgeState,
) -> InterruptAcknowledgePins {
    let (address, m1_n, iorq_n, mreq_n, rfsh_n, wait_sample, vector_sample) =
        match state.phase {
            InterruptAcknowledgePhase::T1 => {
                (state.address, false, true, true, true, false, false)
            }
            InterruptAcknowledgePhase::T2 => {
                (state.address, false, true, true, true, true, false)
            }
            InterruptAcknowledgePhase::Tw1
            | InterruptAcknowledgePhase::Tw2
            | InterruptAcknowledgePhase::TwExternal => {
                (state.address, false, false, true, true, true, false)
            }
            InterruptAcknowledgePhase::T3 => (
                state.address,
                false,
                false,
                true,
                true,
                false,
                !matches!(state.interrupt_mode, Z80InterruptMode::Mode1),
            ),
            // The final T4 is the M1 refresh tail, matching the ordinary
            // four-T M1 cycle after the two automatic INTACK wait states.
            InterruptAcknowledgePhase::T4 => {
                (state.address, true, true, false, false, false, false)
            }
        };
    InterruptAcknowledgePins {
        transaction_id: state.transaction_id,
        phase: state.phase,
        address,
        refresh_address: state.refresh_address,
        interrupt_mode: state.interrupt_mode,
        m1_n,
        iorq_n,
        mreq_n,
        rd_n: true,
        wr_n: true,
        rfsh_n,
        wait_sample,
        vector_sample,
        refresh_on_completion: state.phase == InterruptAcknowledgePhase::T4,
    }
}

fn interrupt_mode2_context_valid(
    context: InterruptMode2ServiceContext,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    expected_sp: u16,
) -> bool {
    let mut expected_registers = context.original_registers;
    expected_registers.sp = expected_sp;
    let expected_arch = context.architectural_state;
    context.vector_table_address
        == ((u16::from(context.original_registers.i) << 8) | u16::from(context.raw_vector))
        && registers == expected_registers
        // Input levels and the latched NMI edge are externally owned and may
        // change while the interrupt service continuation is in flight.
        && architectural_state.f == expected_arch.f
        && architectural_state.alternate == expected_arch.alternate
        && architectural_state.ix == expected_arch.ix
        && architectural_state.iy == expected_arch.iy
        && architectural_state.wz == expected_arch.wz
        && architectural_state.q == expected_arch.q
        && architectural_state.q_previous == expected_arch.q_previous
        && architectural_state.interrupt_mode == Z80InterruptMode::Mode2
        && expected_arch.interrupt_mode == Z80InterruptMode::Mode2
        && !architectural_state.iff1
        && !architectural_state.iff2
        && !architectural_state.halted
        && !architectural_state.ei_delay
        && !architectural_state.int_accept_pending
        && !expected_arch.iff1
        && !expected_arch.iff2
        && !expected_arch.halted
        && !expected_arch.ei_delay
        && !expected_arch.int_accept_pending
        && context.m1_transaction_id.checked_add(5).is_some()
}

fn interrupt_acknowledge_snapshot_valid(
    state: InterruptAcknowledgeSnapshot,
    registers: Z80Registers,
    architectural_state: Z80ArchitecturalState,
    next_transaction_id: u64,
) -> bool {
    let expected_refresh_after =
        (registers.r & 0x80) | (registers.r.wrapping_add(1) & 0x7F);
    let expected_refresh_address =
        u16::from_be_bytes([registers.i, expected_refresh_after]);
    let vector_valid = match (state.interrupt_mode, state.phase, state.vector) {
        (Z80InterruptMode::Mode1, _, None) => true,
        (
            Z80InterruptMode::Mode0 | Z80InterruptMode::Mode2,
            InterruptAcknowledgePhase::T4,
            Some(_),
        ) => true,
        (Z80InterruptMode::Mode0 | Z80InterruptMode::Mode2, phase, None)
            if phase != InterruptAcknowledgePhase::T4 => true,
        _ => false,
    };
    let phase_valid = match state.phase {
        InterruptAcknowledgePhase::T1 | InterruptAcknowledgePhase::T2 => {
            state.wait_sample_count == 0 && state.wait_source.is_none()
        }
        InterruptAcknowledgePhase::Tw1 => {
            state.wait_sample_count == 1 && state.wait_source.is_some()
        }
        InterruptAcknowledgePhase::Tw2 => {
            state.wait_sample_count == 2 && state.wait_source.is_some()
        }
        InterruptAcknowledgePhase::TwExternal => {
            state.wait_sample_count >= 3
                && state.wait_source.is_some()
                && state.last_wait_asserted
        }
        InterruptAcknowledgePhase::T3 | InterruptAcknowledgePhase::T4 => {
            state.wait_sample_count >= 3
                && state.wait_source.is_some()
                && !state.last_wait_asserted
        }
    };
    state.transaction_id.checked_add(1) == Some(next_transaction_id)
        && state.transaction_id < next_transaction_id
        && state.address == registers.pc
        && state.refresh_after_m1 == expected_refresh_after
        && state.refresh_address == expected_refresh_address
        && state.interrupt_mode == architectural_state.interrupt_mode
        && !architectural_state.iff1
        && !architectural_state.iff2
        && !architectural_state.halted
        && !architectural_state.int_accept_pending
        && vector_valid
        && phase_valid
}

fn m1_pins(m1: M1State) -> M1Pins {
    let (address, m1_n, mreq_n, rd_n, rfsh_n, wait_sample, opcode_sample) = match m1.phase {
        M1Phase::T1 => (m1.address, false, true, true, true, false, false),
        M1Phase::T2 | M1Phase::Wait | M1Phase::T3 => (
            m1.address,
            false,
            false,
            false,
            true,
            matches!(m1.phase, M1Phase::T2 | M1Phase::Wait),
            m1.phase == M1Phase::T3,
        ),
        M1Phase::T4 => (m1.refresh_address, true, false, true, false, false, false),
    };
    M1Pins {
        transaction_id: m1.transaction_id,
        phase: m1.phase,
        address,
        m1_n,
        mreq_n,
        rd_n,
        rfsh_n,
        wait_sample,
        opcode_sample,
    }
}

#[cfg(test)]
mod tests;
