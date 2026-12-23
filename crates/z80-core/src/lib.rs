#![forbid(unsafe_code)]

//! Minimal temporal Z80 participant for SUN V2.
//!
//! The CPU never advances machine time. CHRONOS grants local T-states and the
//! bus adapter supplies typed WAIT observations and sampled bus values at declared edges.

mod alu8;
mod architectural_state;

pub use architectural_state::{
    Z80_SNAPSHOT_VERSION, Z80AlternateRegisters, Z80ArchitecturalState, Z80InterruptLines,
    Z80InterruptMode,
};

use alu8::{Alu8Operation, apply_accumulator, decrement, increment};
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

/// Register pairs accepted by the base Z80 PUSH/POP instructions.
/// AF is intentionally separate from Z80RegisterPair because F is stored
/// in Z80ArchitecturalState rather than Z80Registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80StackRegisterPair {
    BC,
    DE,
    HL,
    AF,
}

impl Z80StackRegisterPair {
    const fn push_opcode(self) -> u8 {
        match self {
            Self::BC => 0xC5,
            Self::DE => 0xD5,
            Self::HL => 0xE5,
            Self::AF => 0xF5,
        }
    }

    const fn pop_opcode(self) -> u8 {
        match self {
            Self::BC => 0xC1,
            Self::DE => 0xD1,
            Self::HL => 0xE1,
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
    Srl,
}

/// CB-1: documented rotate/shift operations in a register operand.
/// Field 6 ((HL)) and the undocumented SLL group (CB 30-37) are excluded.
fn cb_rotate_shift_operation(subopcode: u8) -> Option<(CbRotateShiftOperation, Z80Register8)> {
    let operation = match subopcode & 0xF8 {
        0x00 => CbRotateShiftOperation::Rlc,
        0x08 => CbRotateShiftOperation::Rrc,
        0x10 => CbRotateShiftOperation::Rl,
        0x18 => CbRotateShiftOperation::Rr,
        0x20 => CbRotateShiftOperation::Sla,
        0x28 => CbRotateShiftOperation::Sra,
        0x38 => CbRotateShiftOperation::Srl,
        _ => return None,
    };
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

fn apply_cb_rotate_shift(operation: CbRotateShiftOperation, value: u8, carry_in: u8) -> (u8, u8) {
    let carry_in = carry_in & 0x01;
    match operation {
        CbRotateShiftOperation::Rlc => (value.rotate_left(1), value >> 7),
        CbRotateShiftOperation::Rrc => (value.rotate_right(1), value & 0x01),
        CbRotateShiftOperation::Rl => (((value << 1) | carry_in), value >> 7),
        CbRotateShiftOperation::Rr => (((value >> 1) | (carry_in << 7)), value & 0x01),
        CbRotateShiftOperation::Sla => ((value << 1), value >> 7),
        CbRotateShiftOperation::Sra => (((value >> 1) | (value & 0x80)), value & 0x01),
        CbRotateShiftOperation::Srl => ((value >> 1), value & 0x01),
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M1Purpose {
    /// Normal opcode fetch; the sampled byte participates in instruction decode.
    OpcodeFetch,
    /// NMI acknowledge read; the sampled byte is ignored and PC is not incremented.
    NmiAcknowledge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M1Prefix {
    Base,
    Ed,
    Cb,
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
    StoreRegisterIndirectHl(Z80Register8),
    StoreImmediateIndirectHl,
    IncDecIndirectHl {
        is_increment: bool,
        original_data: u8,
        previous_flags: u8,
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
    PushHigh {
        instruction_address: u16,
        original_sp: u16,
        pair: Z80StackRegisterPair,
        pair_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    PushLow {
        instruction_address: u16,
        original_sp: u16,
        pair: Z80StackRegisterPair,
        pair_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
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
            Self::PushHigh { pair, .. } | Self::PushLow { pair, .. } => pair.push_opcode(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Z80Action {
    M1(M1Pins),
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
pub enum IoWriteSource {
    ImmediateAccumulator,
    Register(Z80Register8),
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
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryReadPurpose {
    LoadRegisterImmediate(Z80Register8),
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
    LoadRegisterIndirectHl(Z80Register8),
    LoadRegisterPairImmediateLow(Z80RegisterPair),
    LoadRegisterPairImmediateHigh {
        register: Z80RegisterPair,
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
        pair: Z80StackRegisterPair,
        original_pair_value: u16,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
    },
    PopHigh {
        instruction_address: u16,
        original_sp: u16,
        pair: Z80StackRegisterPair,
        original_pair_value: u16,
        low_byte: u8,
        previous_flags: u8,
        m1_transaction_id: u64,
        refresh_after_m1: u8,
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
pub struct InternalTStateSnapshot {
    pub transaction_id: u64,
    pub instruction_address: u16,
    pub opcode: u8,
    pub register_pair: Z80RegisterPair,
    pub original_value: u16,
    pub source_value: Option<u16>,
    pub result: u16,
    pub previous_flags: u8,
    pub result_flags: u8,
    pub refresh_after_m1: u8,
    pub phase: InternalTStatePhase,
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
pub enum Z80ExecutionSnapshot {
    Ready,
    M1(M1Snapshot),
    MemoryRead(MemoryReadSnapshot),
    MemoryWrite(MemoryWriteSnapshot),
    IoRead(IoReadSnapshot),
    IoWrite(IoWriteSnapshot),
    InternalTState(InternalTStateSnapshot),
    RelativeJump(RelativeJumpSnapshot),
    DjnzPreRead(DjnzPreReadSnapshot),
    PushPreWrite(PushPreWriteSnapshot),
    RstPreWrite(RstPreWriteSnapshot),
    DjnzTaken(DjnzTakenSnapshot),
    RetCcNotTaken(RetCcNotTakenSnapshot),
    RetCcTakenPreRead(RetCcTakenPreReadSnapshot),
    LdSpHl(LdSpHlSnapshot),
    InstructionBoundary { opcode: u8 },
    PrefixedInstructionBoundary { prefix: M1Prefix, opcode: u8 },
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
}

impl From<IoReadState> for IoReadSnapshot {
    fn from(value: IoReadState) -> Self {
        Self {
            transaction_id: value.transaction_id,
            port_address: value.port_address,
            phase: value.phase,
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
    original_value: u16,
    source_value: Option<u16>,
    result: u16,
    previous_flags: u8,
    result_flags: u8,
    refresh_after_m1: u8,
    phase: InternalTStatePhase,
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
enum Execution {
    Ready,
    M1(M1State),
    MemoryRead(MemoryReadState),
    MemoryWrite(MemoryWriteState),
    IoRead(IoReadState),
    IoWrite(IoWriteState),
    InternalTState(InternalTStateState),
    RelativeJump(RelativeJumpState),
    DjnzPreRead(DjnzPreReadState),
    PushPreWrite(PushPreWriteState),
    RstPreWrite(RstPreWriteState),
    DjnzTaken(DjnzTakenState),
    RetCcNotTaken(RetCcNotTakenState),
    RetCcTakenPreRead(RetCcTakenPreReadState),
    LdSpHl(LdSpHlState),
    InstructionBoundary { opcode: u8 },
    PrefixedInstructionBoundary { prefix: M1Prefix, opcode: u8 },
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

    /// Begin the next opcode fetch. The previous boundary must be acknowledged.
    ///
    /// Each instruction reserves two monotonic transaction IDs before any T-state
    /// grant: one for M1 and one for its first operand bus cycle. A later bus cycle
    /// in a multi-cycle instruction reserves its own ID when the preceding operand
    /// is sampled.
    pub fn begin_instruction(&mut self) -> Result<u64, Z80Error> {
        match self.execution {
            Execution::Ready => {}
            Execution::M1(_)
            | Execution::MemoryRead(_)
            | Execution::MemoryWrite(_)
            | Execution::IoRead(_)
            | Execution::IoWrite(_)
            | Execution::InternalTState(_)
            | Execution::RelativeJump(_)
            | Execution::DjnzPreRead(_)
            | Execution::PushPreWrite(_)
            | Execution::DjnzTaken(_)
            | Execution::RstPreWrite(_)
            | Execution::RetCcNotTaken(_)
            | Execution::RetCcTakenPreRead(_)
            | Execution::LdSpHl(_) => {
                return Err(Z80Error::InstructionAlreadyActive);
            }
            Execution::InstructionBoundary { .. }
            | Execution::PrefixedInstructionBoundary { .. } => {
                return Err(Z80Error::InstructionBoundaryPending);
            }
            Execution::Fault { .. } => return Err(Z80Error::NoInstructionActive),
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
        let purpose = if self.architectural_state.interrupt_lines.nmi_edge_pending {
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
            Execution::MemoryRead(read) => Ok(Z80Action::MemoryRead(memory_read_pins(read))),
            Execution::MemoryWrite(write) => Ok(Z80Action::MemoryWrite(memory_write_pins(write))),
            Execution::IoRead(read) => Ok(Z80Action::IoRead(io_read_pins(read))),
            Execution::IoWrite(write) => Ok(Z80Action::IoWrite(io_write_pins(write))),
            Execution::InternalTState(state) => Ok(Z80Action::InternalTState {
                opcode: state.opcode,
                phase: state.phase,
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
            },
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
            Execution::InstructionBoundary { opcode }
            | Execution::PrefixedInstructionBoundary { opcode, .. } => {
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
                let next_pc = self.registers.pc.wrapping_add(1);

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
                    if let Some((operation, register)) = cb_rotate_shift_operation(opcode) {
                        let value = self.registers.read_register8(register);
                        let carry_in = self.architectural_state.f & 0x01;
                        let (result, carry_out) = apply_cb_rotate_shift(operation, value, carry_in);
                        self.registers.write_register8(register, result);
                        // S/Z/H/PV/N/C from result+carry; F3/F5 preserved verbatim (UNKNOWN policy).
                        let mut flags = self.architectural_state.f & 0x28;
                        if result & 0x80 != 0 {
                            flags |= 0x80;
                        }
                        if result == 0 {
                            flags |= 0x40;
                        }
                        if cb_parity_even(result) {
                            flags |= 0x04;
                        }
                        flags |= carry_out;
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
                    let interrupt_mode = match opcode {
                        0x46 => Some(Z80InterruptMode::Mode0),
                        0x56 => Some(Z80InterruptMode::Mode1),
                        0x5E => Some(Z80InterruptMode::Mode2),
                        _ => None,
                    };
                    if let Some(mode) = interrupt_mode {
                        self.architectural_state.interrupt_mode = mode;
                        self.registers.pc = next_pc;
                        self.registers.r = m1.refresh_after_m1;
                        self.execution = Execution::PrefixedInstructionBoundary {
                            prefix: M1Prefix::Ed,
                            opcode,
                        };
                        return Ok(());
                    }
                    if opcode == 0x45 {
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
                    if opcode == 0x44 {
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
                            pair,
                            original_pair_value,
                            previous_flags: self.architectural_state.f,
                            m1_transaction_id: m1.transaction_id,
                            refresh_after_m1: m1.refresh_after_m1,
                        },
                    });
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
                    MemoryReadPurpose::LoadRegisterImmediate(register) => {
                        self.registers
                            .write_register8(register, sample.value() as u8);
                        self.registers.pc = self.registers.pc.wrapping_add(1);
                        self.execution = Execution::InstructionBoundary {
                            opcode: register.immediate_load_opcode(),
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
                    MemoryReadPurpose::IncDecIndirectHlPendingWrite { .. } => {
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
                        if prefix == M1Prefix::Ed && opcode != 0x45 {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        let high_byte = sample.value() as u8;
                        self.registers.sp = self.registers.sp.wrapping_add(1);
                        self.registers.pc = u16::from_le_bytes([low_byte, high_byte]);
                        if prefix == M1Prefix::Ed {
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
                        pair,
                        original_pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != original_sp
                            || self.registers.pc != instruction_address.wrapping_add(1)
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
                        pair,
                        original_pair_value,
                        low_byte,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        if read.address != original_sp.wrapping_add(1)
                            || self.registers.pc != instruction_address.wrapping_add(1)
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
                        self.execution = Execution::InstructionBoundary {
                            opcode: pair.pop_opcode(),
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
                self.registers.a = sample.value() as u8;
                self.execution = Execution::InstructionBoundary { opcode: 0xDB };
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
                self.execution = Execution::InstructionBoundary {
                    opcode: write.source.instruction_opcode(),
                };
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
                            || (is_nmi && self.architectural_state.interrupt_lines.nmi_edge_pending)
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
                            || (is_nmi && self.architectural_state.interrupt_lines.nmi_edge_pending)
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
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_address = original_sp.wrapping_sub(1);
                        if self.registers.sp != expected_address
                            || write.address != expected_address
                            || write.data != (pair_value >> 8) as u8
                            || self.registers.pc != instruction_address.wrapping_add(1)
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
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        let expected_address = original_sp.wrapping_sub(2);
                        if self.registers.sp != expected_address
                            || write.address != expected_address
                            || write.data != pair_value as u8
                            || self.registers.pc != instruction_address.wrapping_add(1)
                            || read_stack_pair(&self.registers, &self.architectural_state, pair)
                                != pair_value
                            || self.architectural_state.f != previous_flags
                            || self.registers.r != refresh_after_m1
                            || m1_transaction_id.checked_add(2) != Some(write.transaction_id)
                            || m1_transaction_id.checked_add(3) != Some(self.next_transaction_id)
                        {
                            return Err(Z80Error::InvalidSnapshot);
                        }
                        self.execution = Execution::InstructionBoundary {
                            opcode: pair.push_opcode(),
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
                || (state.is_nmi && self.architectural_state.interrupt_lines.nmi_edge_pending)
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
                || state.opcode != state.pair.push_opcode()
                || self.registers.pc != state.instruction_address.wrapping_add(1)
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
            if state.transaction_id.checked_add(2) != Some(self.next_transaction_id)
                || state.opcode != 0xF9
                || self.registers.pc != state.instruction_address.wrapping_add(1)
                || self.registers.hl != state.original_hl
                || self.architectural_state.f != state.previous_flags
                || self.registers.r != state.refresh_after_m1
                || !matches!(
                    state.phase,
                    InternalTStatePhase::T5 | InternalTStatePhase::T6
                )
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.phase == InternalTStatePhase::T5 {
                state.phase = InternalTStatePhase::T6;
                self.execution = Execution::LdSpHl(state);
            } else {
                self.registers.sp = state.original_hl;
                self.execution = Execution::InstructionBoundary {
                    opcode: state.opcode,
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

        let Execution::InternalTState(mut state) = self.execution else {
            return Err(Z80Error::NoInstructionActive);
        };
        if input != Z80TStateInput::default() {
            return Err(Z80Error::UnexpectedInput);
        }
        let final_phase = if state.source_value.is_some() {
            InternalTStatePhase::T11
        } else {
            InternalTStatePhase::T6
        };
        if state.phase == final_phase {
            let destination_value = if state.source_value.is_some() {
                self.registers.hl
            } else {
                self.registers.read_register_pair(state.register_pair)
            };
            if destination_value != state.original_value
                || self.architectural_state.f != state.previous_flags
                || state.source_value.is_some_and(|source| {
                    self.registers.read_register_pair(state.register_pair) != source
                })
            {
                return Err(Z80Error::InvalidSnapshot);
            }
            if state.source_value.is_some() {
                self.registers.hl = state.result;
            } else {
                self.registers
                    .write_register_pair(state.register_pair, state.result);
            }
            self.architectural_state.f = state.result_flags;
            self.execution = Execution::InstructionBoundary {
                opcode: state.opcode,
            };
        } else {
            state.phase =
                next_internal_tstate_phase(state.phase).ok_or(Z80Error::InvalidSnapshot)?;
            self.execution = Execution::InternalTState(state);
        }
        Ok(())
    }

    /// Consume the boundary after CHRONOS performs the required observation.
    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, Z80Error> {
        match self.execution {
            Execution::InstructionBoundary { opcode }
            | Execution::PrefixedInstructionBoundary { opcode, .. } => {
                self.execution = Execution::Ready;
                Ok(opcode)
            }
            _ => Err(Z80Error::NoInstructionBoundary),
        }
    }

    pub fn snapshot(&self) -> Z80Snapshot {
        let execution = match self.execution {
            Execution::Ready => Z80ExecutionSnapshot::Ready,
            Execution::M1(m1) => Z80ExecutionSnapshot::M1(m1.into()),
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
                    original_value: state.original_value,
                    source_value: state.source_value,
                    result: state.result,
                    previous_flags: state.previous_flags,
                    result_flags: state.result_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
                })
            }
            Execution::RelativeJump(state) => Z80ExecutionSnapshot::RelativeJump(state.into()),
            Execution::DjnzPreRead(state) => Z80ExecutionSnapshot::DjnzPreRead(state.into()),
            Execution::PushPreWrite(state) => Z80ExecutionSnapshot::PushPreWrite(state.into()),
            Execution::RstPreWrite(state) => Z80ExecutionSnapshot::RstPreWrite(state.into()),
            Execution::DjnzTaken(state) => Z80ExecutionSnapshot::DjnzTaken(state.into()),
            Execution::RetCcNotTaken(state) => Z80ExecutionSnapshot::RetCcNotTaken(state.into()),
            Execution::RetCcTakenPreRead(state) => {
                Z80ExecutionSnapshot::RetCcTakenPreRead(state.into())
            }
            Execution::LdSpHl(state) => Z80ExecutionSnapshot::LdSpHl(state.into()),
            Execution::InstructionBoundary { opcode } => {
                Z80ExecutionSnapshot::InstructionBoundary { opcode }
            }
            Execution::PrefixedInstructionBoundary { prefix, opcode } => {
                Z80ExecutionSnapshot::PrefixedInstructionBoundary { prefix, opcode }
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

        let execution = match snapshot.execution {
            Z80ExecutionSnapshot::Ready => Execution::Ready,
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
                    M1Purpose::OpcodeFetch => true,
                    M1Purpose::NmiAcknowledge => {
                        state.prefix == M1Prefix::Base
                            && !snapshot.architectural_state.iff1
                            && !snapshot.architectural_state.interrupt_lines.nmi_edge_pending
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
                    MemoryReadPurpose::LoadRegisterImmediate(_) => {
                        state.address == snapshot.registers.pc
                    }
                    MemoryReadPurpose::Alu8Immediate { opcode } => {
                        state.address == snapshot.registers.pc
                            && alu8_immediate_operation(opcode).is_some()
                    }
                    MemoryReadPurpose::LoadRegisterPairImmediateLow(_)
                    | MemoryReadPurpose::LoadRegisterPairImmediateHigh { .. } => {
                        state.address == snapshot.registers.pc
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
                                M1Prefix::Ed => opcode == 0x45,
                                M1Prefix::Cb => false,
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
                                M1Prefix::Ed => opcode == 0x45,
                                M1Prefix::Cb => false,
                            }
                    }
                    MemoryReadPurpose::PopLow {
                        instruction_address,
                        original_sp,
                        pair,
                        original_pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.address == original_sp
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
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
                        pair,
                        original_pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                        ..
                    } => {
                        state.address == original_sp.wrapping_add(1)
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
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
                if state.transaction_id.checked_add(1) != Some(snapshot.next_transaction_id)
                    || !purpose_valid
                {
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
                    MemoryWritePurpose::IncDecIndirectHl { .. } => snapshot.registers.hl,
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
                    MemoryWritePurpose::StoreHlAbsoluteLow { high_byte, .. } => {
                        state.data == snapshot.registers.hl as u8
                            && high_byte == (snapshot.registers.hl >> 8) as u8
                    }
                    MemoryWritePurpose::StoreHlAbsoluteHigh { low_byte, .. } => {
                        state.data == (snapshot.registers.hl >> 8) as u8
                            && low_byte == snapshot.registers.hl as u8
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
                            && (!is_nmi
                                || (!snapshot.architectural_state.iff1
                                    && !snapshot.architectural_state.interrupt_lines.nmi_edge_pending))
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
                            && (!is_nmi
                                || (!snapshot.architectural_state.iff1
                                    && !snapshot.architectural_state.interrupt_lines.nmi_edge_pending))
                            && m1_transaction_id.checked_add(2) == Some(state.transaction_id)
                            && m1_transaction_id.checked_add(3)
                                == Some(snapshot.next_transaction_id)
                    }
                    MemoryWritePurpose::PushHigh {
                        instruction_address,
                        original_sp,
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.data == (pair_value >> 8) as u8
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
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
                        pair,
                        pair_value,
                        previous_flags,
                        m1_transaction_id,
                        refresh_after_m1,
                    } => {
                        state.data == pair_value as u8
                            && snapshot.registers.pc == instruction_address.wrapping_add(1)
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
                if state.transaction_id.checked_add(1) != Some(snapshot.next_transaction_id)
                    || (state.port_address >> 8) as u8 != snapshot.registers.a
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::IoRead(IoReadState {
                    transaction_id: state.transaction_id,
                    port_address: state.port_address,
                    phase: state.phase,
                })
            }
            Z80ExecutionSnapshot::IoWrite(state) => {
                let source_valid = match state.source {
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
                let inc_dec_valid = if let Some((expected_pair, is_increment)) =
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
                let add_hl_valid = if let Some(expected_pair) =
                    add_hl_register_pair_operation(state.opcode)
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
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || state.instruction_address.wrapping_add(1) != snapshot.registers.pc
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || (!inc_dec_valid && !add_hl_valid)
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::InternalTState(InternalTStateState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
                    register_pair: state.register_pair,
                    original_value: state.original_value,
                    source_value: state.source_value,
                    result: state.result,
                    previous_flags: state.previous_flags,
                    result_flags: state.result_flags,
                    refresh_after_m1: state.refresh_after_m1,
                    phase: state.phase,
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
                    || (state.is_nmi
                        && snapshot.architectural_state.interrupt_lines.nmi_edge_pending)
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
                    || state.opcode != state.pair.push_opcode()
                    || snapshot.registers.pc != state.instruction_address.wrapping_add(1)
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
            Z80ExecutionSnapshot::LdSpHl(state) => {
                if state.transaction_id.checked_add(2) != Some(snapshot.next_transaction_id)
                    || state.opcode != 0xF9
                    || snapshot.registers.pc != state.instruction_address.wrapping_add(1)
                    || snapshot.registers.hl != state.original_hl
                    || snapshot.architectural_state.f != state.previous_flags
                    || snapshot.registers.r != state.refresh_after_m1
                    || !matches!(
                        state.phase,
                        InternalTStatePhase::T5 | InternalTStatePhase::T6
                    )
                {
                    return Err(Z80Error::InvalidSnapshot);
                }
                Execution::LdSpHl(LdSpHlState {
                    transaction_id: state.transaction_id,
                    instruction_address: state.instruction_address,
                    opcode: state.opcode,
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
            } if opcode == 0x44
                || (opcode == 0x45
                    && snapshot.architectural_state.iff1 == snapshot.architectural_state.iff2)
                || matches!(
                    (opcode, snapshot.architectural_state.interrupt_mode),
                    (0x46, Z80InterruptMode::Mode0)
                        | (0x56, Z80InterruptMode::Mode1)
                        | (0x5E, Z80InterruptMode::Mode2)
                ) =>
            {
                Execution::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode,
                }
            }
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: M1Prefix::Cb,
                opcode,
            } if cb_rotate_shift_operation(opcode).is_some() => {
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
        InternalTStatePhase::T13 => None,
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
mod tests {
    use super::{
        InternalTStatePhase, IoCyclePhase, M1Phase, M1Prefix, MemoryReadPhase, MemoryWritePhase,
        RelativeJumpSnapshot, Z80, Z80_SNAPSHOT_VERSION, Z80Action, Z80AlternateRegisters,
        Z80ArchitecturalState, Z80Error, Z80ExecutionSnapshot, Z80InterruptLines, Z80InterruptMode,
        Z80Register8, Z80Registers, Z80TStateInput, register_transfer_fields,
    };
    use std::cell::Cell;
    use sun_bus_core::{
        BusBoundary, BusOperation, CommitPlan, EvidenceClass, PendingBusTransaction,
        TransactionDescriptor, TransactionKey, WaitBoundary, WaitSource,
    };
    use sun_device_contracts::{
        DeviceIdentity, DeviceRevision, EvidenceClass as DeviceEvidenceClass,
        IoCommitAuthorization, IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection,
        IoOperationId, IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
        IoReadEffectDisposition, IoReadOperationContract, IoReadSampleBoundary, PortMatch,
        ProfileIdentity, SoftwareDeviceModelIdentity, TestEvidence,
    };

    fn key(id: u64) -> TransactionKey {
        TransactionKey {
            owner: 0,
            id,
            generation: 0,
        }
    }

    fn io_key(id: u64) -> TransactionKey {
        TransactionKey {
            owner: 1,
            id,
            generation: 1,
        }
    }

    fn wait(id: u64, sample_id: u32, boundary: WaitBoundary, asserted: bool) -> Z80TStateInput {
        wait_for_key(key(id), sample_id, boundary, asserted)
    }

    fn io_wait(id: u64, sample_id: u32, boundary: WaitBoundary, asserted: bool) -> Z80TStateInput {
        wait_for_key(io_key(id), sample_id, boundary, asserted)
    }

    fn wait_for_key(
        transaction_key: TransactionKey,
        sample_id: u32,
        _boundary: WaitBoundary,
        asserted: bool,
    ) -> Z80TStateInput {
        let descriptor = TransactionDescriptor::new(
            transaction_key,
            BusOperation::MemoryRead,
            0,
            None,
            &[sun_bus_core::SamplePlan {
                marker_id: 0,
                boundary: BusBoundary::MemoryReadT3,
                evidence: sun_bus_core::EvidenceClass::Inference,
            }],
            &[],
            false,
        )
        .unwrap();
        let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
        ledger.begin().unwrap();
        let mut observation = None;
        for index in 0..=sample_id {
            observation = Some(
                ledger
                    .record_wait_sample(
                        transaction_key,
                        index,
                        WaitSource::Fixture,
                        if index == 0 {
                            WaitBoundary::T2Falling
                        } else {
                            WaitBoundary::TwFalling
                        },
                        if index == sample_id { asserted } else { true },
                    )
                    .unwrap(),
            );
        }
        Z80TStateInput {
            wait_observation: observation,
            opcode_sample: None,
            memory_sample: None,
            memory_commit: None,
            io_sample: None,
            io_commit: None,
        }
    }

    fn write_wait(
        transaction_id: u64,
        address: u16,
        data: u8,
        sample_id: u32,
        asserted: bool,
    ) -> Z80TStateInput {
        let transaction_key = key(transaction_id);
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(transaction_key, address, data).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let mut observation = None;
        for index in 0..=sample_id {
            observation = Some(
                ledger
                    .record_wait_sample(
                        transaction_key,
                        index,
                        WaitSource::Fixture,
                        if index == 0 {
                            WaitBoundary::T2Falling
                        } else {
                            WaitBoundary::TwFalling
                        },
                        if index == sample_id { asserted } else { true },
                    )
                    .unwrap(),
            );
        }
        Z80TStateInput {
            wait_observation: observation,
            ..Z80TStateInput::default()
        }
    }

    fn memory(transaction_id: u64, data: u8) -> Z80TStateInput {
        memory_for_key(key(transaction_id), data)
    }

    fn memory_io(transaction_id: u64, data: u8) -> Z80TStateInput {
        memory_for_key(io_key(transaction_id), data)
    }

    fn memory_for_key(transaction_key: TransactionKey, data: u8) -> Z80TStateInput {
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_read(transaction_key, 0).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let sample = ledger
            .sample(transaction_key, 0, BusBoundary::MemoryReadT3, data as u64)
            .unwrap();
        Z80TStateInput {
            wait_observation: None,
            opcode_sample: None,
            memory_sample: Some(sample),
            memory_commit: None,
            io_sample: None,
            io_commit: None,
        }
    }

    fn opcode(transaction_id: u64, data: u8) -> Z80TStateInput {
        opcode_for_key(key(transaction_id), data)
    }

    fn opcode_io(transaction_id: u64, data: u8) -> Z80TStateInput {
        opcode_for_key(io_key(transaction_id), data)
    }

    fn opcode_for_key(transaction_key: TransactionKey, data: u8) -> Z80TStateInput {
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::opcode_fetch(transaction_key, 0).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let sample = ledger
            .sample(transaction_key, 0, BusBoundary::M1OpcodeT3, data as u64)
            .unwrap();
        Z80TStateInput {
            wait_observation: None,
            opcode_sample: Some(sample),
            memory_sample: None,
            memory_commit: None,
            io_sample: None,
            io_commit: None,
        }
    }

    fn execute_single_m1_register_instruction(cpu: &mut Z80, opcode_byte: u8) {
        let id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        assert_eq!(cpu.registers().pc, 1);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }

    fn execute_single_m1_alu_hl_instruction(cpu: &mut Z80, opcode_byte: u8, operand: u8) {
        let address = cpu.registers().hl;
        let original_a = cpu.registers().a;
        let original_f = cpu.architectural_state().f;
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected ALU (HL) memory-read T1");
        };
        assert_eq!(
            (read_t1.phase, read_t1.address),
            (MemoryReadPhase::T1, address)
        );
        let read_id = read_t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(cpu.registers().a, original_a);
        assert_eq!(cpu.architectural_state().f, original_f);

        let Z80Action::MemoryRead(read_t2) = cpu.next_action().unwrap() else {
            panic!("expected ALU (HL) memory-read T2");
        };
        assert_eq!(read_t2.phase, MemoryReadPhase::T2);
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        assert_eq!(cpu.registers().a, original_a);
        assert_eq!(cpu.architectural_state().f, original_f);

        let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
            panic!("expected ALU (HL) memory-read T3");
        };
        assert!(read_t3.data_sample);
        cpu.complete_memory_read_tstate(memory(read_id, operand))
            .unwrap();

        assert_eq!(cpu.registers().pc, 1);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        let boundary_restored = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(boundary_restored.snapshot(), cpu.snapshot());
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }

    fn execute_single_m1_immediate_alu_instruction(cpu: &mut Z80, opcode_byte: u8, operand: u8) {
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected immediate ALU operand memory-read T1");
        };
        assert_eq!((read_t1.phase, read_t1.address), (MemoryReadPhase::T1, 1));
        let read_id = read_t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();

        let Z80Action::MemoryRead(read_t2) = cpu.next_action().unwrap() else {
            panic!("expected immediate ALU operand memory-read T2");
        };
        assert_eq!(read_t2.phase, MemoryReadPhase::T2);
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();

        let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
            panic!("expected immediate ALU operand memory-read T3");
        };
        assert!(read_t3.data_sample);
        cpu.complete_memory_read_tstate(memory(read_id, operand))
            .unwrap();

        assert_eq!(cpu.registers().pc, 2);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary {
                opcode: opcode_byte
            }
        );
        let boundary_restored = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(boundary_restored.snapshot(), cpu.snapshot());
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
    }

    fn io_read_authorization(
        owner_id: u64,
        generation: u64,
        port_address: u16,
    ) -> IoReadAuthorization {
        IoReadAuthorization::test_fixture(
            IoReadAuthorizationSelector::new(
                ProfileIdentity::new("sms1-z80-read-test", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-z80-read-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-z80-read-test", DeviceRevision::Exact(1)).unwrap(),
                IoOperationId::new("sms1.vdp.read-data-test").unwrap(),
                PortMatch::new(port_address, u16::MAX).unwrap(),
                IoReadOperationContract::new(
                    IoReadSampleBoundary::T3Inference,
                    IoReadEffectDisposition::NoStateMutation,
                    IoReadDriveDisposition::FullByteDriven,
                ),
            ),
            TestEvidence {
                digest: [0x6B; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://z80/io-read",
                source_revision: "z80-read-fixture-1",
                observation_scenario: Some("exact-port-read"),
            },
            IoCommitRuntimeIdentity::new(owner_id, generation).unwrap(),
        )
        .unwrap()
    }

    fn io_read_wait(id: u64, sample_id: u32, asserted: bool) -> Z80TStateInput {
        let transaction_key = io_key(id);
        let descriptor = TransactionDescriptor::io_read_authorized(
            transaction_key,
            0xA5BE,
            io_read_authorization(transaction_key.owner, transaction_key.generation, 0xA5BE),
        )
        .unwrap();
        let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
        ledger.begin().unwrap();
        let mut observation = None;
        for index in 0..=sample_id {
            if index == 1 {
                ledger.record_automatic_tw(transaction_key, 0).unwrap();
            }
            observation = Some(
                ledger
                    .record_wait_sample(
                        transaction_key,
                        index,
                        WaitSource::Fixture,
                        if index == 0 {
                            WaitBoundary::T2Falling
                        } else {
                            WaitBoundary::TwFalling
                        },
                        if index == sample_id { asserted } else { true },
                    )
                    .unwrap(),
            );
        }
        Z80TStateInput {
            wait_observation: observation,
            ..Z80TStateInput::default()
        }
    }

    fn io_write_plan_for(port_address: u16) -> CommitPlan {
        let authorization = IoCommitAuthorization::test_fixture(
            IoCommitAuthorizationSelector::new(
                ProfileIdentity::new("sms1-z80-test", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-z80-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-z80-test", DeviceRevision::Exact(1)).unwrap(),
                IoOperationId::new("vdp-control-write-test").unwrap(),
                PortMatch::new(port_address, u16::MAX).unwrap(),
                IoDirection::Write,
            ),
            TestEvidence {
                digest: [0xA5; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://z80/io-write",
                source_revision: "z80-fixture-1",
                observation_scenario: Some("one-control-write"),
            },
            IoCommitRuntimeIdentity::new(1, 1).unwrap(),
        )
        .unwrap();
        CommitPlan {
            marker_id: 0,
            boundary: BusBoundary::IoWriteOperationCompletion,
            evidence: EvidenceClass::Observation,
            authorization: Some(authorization),
        }
    }

    fn io_write_wait(id: u64, sample_id: u32, asserted: bool) -> Z80TStateInput {
        io_write_wait_for(id, 0x66BE, 0x66, sample_id, asserted)
    }

    fn io_write_wait_for(
        id: u64,
        port_address: u16,
        data: u8,
        sample_id: u32,
        asserted: bool,
    ) -> Z80TStateInput {
        let transaction_key = io_key(id);
        let descriptor = TransactionDescriptor::io_write(
            transaction_key,
            port_address,
            data,
            io_write_plan_for(port_address),
        )
        .unwrap();
        let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
        ledger.begin().unwrap();
        let mut observation = None;
        for index in 0..=sample_id {
            if index == 1 {
                ledger.record_automatic_tw(transaction_key, 0).unwrap();
            }
            observation = Some(
                ledger
                    .record_wait_sample(
                        transaction_key,
                        index,
                        WaitSource::Fixture,
                        if index == 0 {
                            WaitBoundary::T2Falling
                        } else {
                            WaitBoundary::TwFalling
                        },
                        if index == sample_id { asserted } else { true },
                    )
                    .unwrap(),
            );
        }
        Z80TStateInput {
            wait_observation: observation,
            ..Z80TStateInput::default()
        }
    }

    fn io_read_sample(id: u64, value: u8) -> Z80TStateInput {
        let transaction_key = io_key(id);
        let descriptor = TransactionDescriptor::io_read_authorized(
            transaction_key,
            0xA5BE,
            io_read_authorization(transaction_key.owner, transaction_key.generation, 0xA5BE),
        )
        .unwrap();
        let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
        ledger.begin().unwrap();
        ledger
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        ledger.record_automatic_tw(transaction_key, 0).unwrap();
        ledger
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        let sample = ledger
            .sample(
                transaction_key,
                0,
                BusBoundary::IoReadT3Inference,
                u64::from(value),
            )
            .unwrap();
        Z80TStateInput {
            io_sample: Some(sample),
            ..Z80TStateInput::default()
        }
    }

    fn io_write_commit(id: u64, effect_id: u64) -> Z80TStateInput {
        io_write_commit_for(id, 0x66BE, 0x66, effect_id)
    }

    fn io_write_commit_for(id: u64, port_address: u16, data: u8, effect_id: u64) -> Z80TStateInput {
        let transaction_key = io_key(id);
        let plan = io_write_plan_for(port_address);
        let descriptor =
            TransactionDescriptor::io_write(transaction_key, port_address, data, plan).unwrap();
        let mut ledger = PendingBusTransaction::new(descriptor).unwrap();
        ledger.begin().unwrap();
        ledger
            .record_wait_sample(
                transaction_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        ledger.record_automatic_tw(transaction_key, 0).unwrap();
        ledger
            .record_wait_sample(
                transaction_key,
                1,
                WaitSource::Fixture,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        let receipt = ledger
            .commit_with(transaction_key, 0, plan.boundary, effect_id, || {
                Ok::<(), ()>(())
            })
            .unwrap();
        Z80TStateInput {
            io_commit: Some(receipt),
            ..Z80TStateInput::default()
        }
    }

    #[test]
    fn ld_a_indirect_bc_reads_at_bc_in_seven_tstates_and_restores_pending_read() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x2100,
            a: 0x11,
            bc: 0xC234,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x0A)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected BC-indirect memory read");
        };
        assert_eq!(
            (read_t1.phase, read_t1.address),
            (MemoryReadPhase::T1, 0xC234)
        );
        let read_id = read_t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();

        let snapshot = cpu.snapshot();
        let mut invalid_snapshot = snapshot;
        invalid_snapshot.registers.bc = 0xC235;
        assert_eq!(
            Z80::restore(invalid_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let mut restored = Z80::restore(snapshot).unwrap();
        let Z80Action::MemoryRead(read_t2) = restored.next_action().unwrap() else {
            panic!("expected restored memory-read T2");
        };
        assert_eq!(
            (read_t2.phase, read_t2.address),
            (MemoryReadPhase::T2, 0xC234)
        );
        restored
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();

        let Z80Action::MemoryRead(read_t3) = restored.next_action().unwrap() else {
            panic!("expected memory-read T3");
        };
        assert!(read_t3.data_sample);
        restored
            .complete_memory_read_tstate(memory(read_id, 0x6D))
            .unwrap();

        assert_eq!(restored.registers().a, 0x6D);
        assert_eq!(restored.registers().pc, 0x2101);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x0A }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x0A));
    }

    #[test]
    fn ld_a_indirect_de_reads_at_de_in_seven_tstates_and_restores_pending_read() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x2100,
            a: 0x11,
            de: 0xC456,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x1A)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected DE-indirect memory read");
        };
        assert_eq!(
            (read_t1.phase, read_t1.address),
            (MemoryReadPhase::T1, 0xC456)
        );
        let read_id = read_t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();

        let snapshot = cpu.snapshot();
        let mut invalid_snapshot = snapshot;
        invalid_snapshot.registers.de = 0xC457;
        assert_eq!(
            Z80::restore(invalid_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let mut restored = Z80::restore(snapshot).unwrap();
        let Z80Action::MemoryRead(read_t2) = restored.next_action().unwrap() else {
            panic!("expected restored memory-read T2");
        };
        assert_eq!(
            (read_t2.phase, read_t2.address),
            (MemoryReadPhase::T2, 0xC456)
        );
        restored
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();

        let Z80Action::MemoryRead(read_t3) = restored.next_action().unwrap() else {
            panic!("expected memory-read T3");
        };
        assert!(read_t3.data_sample);
        restored
            .complete_memory_read_tstate(memory(read_id, 0x5E))
            .unwrap();

        assert_eq!(restored.registers().a, 0x5E);
        assert_eq!(restored.registers().pc, 0x2101);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x1A }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x1A));
    }

    #[test]
    fn ld_a_indirect_hl_reads_at_hl_in_seven_tstates_and_restores_pending_read() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x2000,
            a: 0x11,
            hl: 0xC123,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        let mut tstates = 0;

        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode(m1_id, 0x7E)).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;

        assert_eq!(cpu.registers().pc, 0x2001);
        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected indirect memory read");
        };
        assert_eq!(
            (read_t1.phase, read_t1.address),
            (MemoryReadPhase::T1, 0xC123)
        );
        assert!(read_t1.mreq_n && read_t1.rd_n);
        let read_id = read_t1.transaction_id;

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;

        let snapshot = cpu.snapshot();
        let mut restored = Z80::restore(snapshot).unwrap();
        let Z80Action::MemoryRead(read_t2) = restored.next_action().unwrap() else {
            panic!("expected restored memory-read T2");
        };
        assert_eq!(
            (read_t2.phase, read_t2.address),
            (MemoryReadPhase::T2, 0xC123)
        );
        restored
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;

        let Z80Action::MemoryRead(read_t3) = restored.next_action().unwrap() else {
            panic!("expected memory-read T3");
        };
        assert!(read_t3.data_sample);
        restored
            .complete_memory_read_tstate(memory(read_id, 0xA5))
            .unwrap();
        tstates += 1;

        assert_eq!(tstates, 7);
        assert_eq!(restored.registers().a, 0xA5);
        assert_eq!(restored.registers().pc, 0x2001);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x7E }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x7E));
    }

    #[test]
    fn nop_m1_exposes_fetch_sample_refresh_and_boundary() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x1234,
            a: 0,
            bc: 0,
            de: 0,
            hl: 0,
            sp: 0,
            i: 0xAB,
            r: 0xFE,
        });
        let id = cpu.begin_instruction().unwrap();
        let Z80Action::M1(t1) = cpu.next_action().unwrap() else {
            panic!("expected T1");
        };
        assert_eq!((t1.phase, t1.address), (M1Phase::T1, 0x1234));
        assert!(!t1.m1_n);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::M1(t2) = cpu.next_action().unwrap() else {
            panic!("expected T2");
        };
        assert!(t2.wait_sample);
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
            .unwrap();

        let Z80Action::M1(t3) = cpu.next_action().unwrap() else {
            panic!("expected T3");
        };
        assert!(t3.opcode_sample);
        cpu.complete_m1_tstate(opcode(id, 0x00)).unwrap();

        let Z80Action::M1(t4) = cpu.next_action().unwrap() else {
            panic!("expected T4");
        };
        assert_eq!((t4.phase, t4.address), (M1Phase::T4, 0xABFF));
        assert!(!t4.rfsh_n && !t4.mreq_n);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x00 }
        );
        assert_eq!((cpu.registers().pc, cpu.registers().r), (0x1235, 0xFF));
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
    }

    #[test]
    fn in_a_immediate_runs_three_m_cycles_and_samples_at_io_t3() {
        let mut cpu = Z80::new_with_identity(
            Z80Registers {
                pc: 0x4000,
                a: 0xA5,
                ..Z80Registers::default()
            },
            1,
            1,
        );
        let m1_id = cpu.begin_instruction().unwrap();
        let mut cycles = 0;

        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cycles += 1;
        cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cycles += 1;
        cpu.complete_m1_tstate(opcode_io(m1_id, 0xDB)).unwrap();
        cycles += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cycles += 1;

        let Z80Action::MemoryRead(operand_t1) = cpu.next_action().unwrap() else {
            panic!("expected immediate port operand read");
        };
        let operand_id = operand_t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cycles += 1;
        cpu.complete_memory_read_tstate(io_wait(operand_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cycles += 1;
        cpu.complete_memory_read_tstate(memory_io(operand_id, 0xBE))
            .unwrap();
        cycles += 1;

        let Z80Action::IoRead(io_t1) = cpu.next_action().unwrap() else {
            panic!("expected I/O read T1");
        };
        let io_id = io_t1.transaction_id;
        assert_eq!(io_id, operand_id + 1);
        assert_eq!(io_t1.port_address, 0xA5BE);
        assert!(io_t1.iorq_n && io_t1.rd_n);
        cpu.complete_io_read_tstate(Z80TStateInput::default())
            .unwrap();
        cycles += 1;

        let Z80Action::IoRead(io_t2) = cpu.next_action().unwrap() else {
            panic!("expected I/O read T2");
        };
        assert_eq!(io_t2.phase, IoCyclePhase::T2);
        assert!(io_t2.wait_sample && !io_t2.iorq_n && !io_t2.rd_n);
        cpu.complete_io_read_tstate(io_read_wait(io_id, 0, true))
            .unwrap();
        cycles += 1;

        let Z80Action::IoRead(io_tw) = cpu.next_action().unwrap() else {
            panic!("expected automatic I/O TW");
        };
        assert_eq!(io_tw.phase, IoCyclePhase::TwAutomatic);
        assert!(io_tw.wait_sample);
        cpu.complete_io_read_tstate(io_read_wait(io_id, 1, false))
            .unwrap();
        cycles += 1;

        let Z80Action::IoRead(io_t3) = cpu.next_action().unwrap() else {
            panic!("expected I/O read T3");
        };
        assert_eq!(io_t3.phase, IoCyclePhase::T3);
        assert!(io_t3.data_sample);
        cpu.complete_io_read_tstate(io_read_sample(io_id, 0x5A))
            .unwrap();
        cycles += 1;

        assert_eq!(cycles, 11);
        assert_eq!(cpu.registers().a, 0x5A);
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0xDB }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xDB));
    }

    #[test]
    fn io_wait_sampling_distinguishes_automatic_and_external_tw_states() {
        let mut cpu = Z80::new_with_identity(
            Z80Registers {
                pc: 0x4100,
                a: 0xA5,
                ..Z80Registers::default()
            },
            1,
            1,
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode_io(m1_id, 0xDB)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(operand) = cpu.next_action().unwrap() else {
            panic!("expected operand read");
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(io_wait(
            operand.transaction_id,
            0,
            WaitBoundary::T2Falling,
            false,
        ))
        .unwrap();
        cpu.complete_memory_read_tstate(memory_io(operand.transaction_id, 0xBE))
            .unwrap();

        let Z80Action::IoRead(t1) = cpu.next_action().unwrap() else {
            panic!("expected I/O read");
        };
        let io_id = t1.transaction_id;
        cpu.complete_io_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_io_read_tstate(io_read_wait(io_id, 0, false))
            .unwrap();

        let Z80Action::IoRead(tw_auto) = cpu.next_action().unwrap() else {
            panic!("expected automatic TW");
        };
        assert_eq!(tw_auto.phase, IoCyclePhase::TwAutomatic);
        cpu.complete_io_read_tstate(io_read_wait(io_id, 1, true))
            .unwrap();

        let Z80Action::IoRead(tw_external) = cpu.next_action().unwrap() else {
            panic!("expected external TW after T2 WAIT");
        };
        assert_eq!(tw_external.phase, IoCyclePhase::TwExternal);
        cpu.complete_io_read_tstate(io_read_wait(io_id, 2, true))
            .unwrap();

        let Z80Action::IoRead(tw_external_again) = cpu.next_action().unwrap() else {
            panic!("expected repeated external TW");
        };
        assert_eq!(tw_external_again.phase, IoCyclePhase::TwExternal);
        cpu.complete_io_read_tstate(io_read_wait(io_id, 3, false))
            .unwrap();

        let Z80Action::IoRead(t3) = cpu.next_action().unwrap() else {
            panic!("expected T3 after WAIT release");
        };
        assert_eq!(t3.phase, IoCyclePhase::T3);
        cpu.complete_io_read_tstate(io_read_sample(io_id, 0xC3))
            .unwrap();
        assert_eq!(cpu.registers().a, 0xC3);
    }

    #[test]
    fn out_immediate_a_preserves_port_and_data_until_device_commit() {
        let mut cpu = Z80::new_with_identity(
            Z80Registers {
                pc: 0x5000,
                a: 0x66,
                ..Z80Registers::default()
            },
            1,
            1,
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode_io(m1_id, 0xD3)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(operand) = cpu.next_action().unwrap() else {
            panic!("expected immediate port operand read");
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(io_wait(
            operand.transaction_id,
            0,
            WaitBoundary::T2Falling,
            false,
        ))
        .unwrap();
        cpu.complete_memory_read_tstate(memory_io(operand.transaction_id, 0xBE))
            .unwrap();

        let Z80Action::IoWrite(t1) = cpu.next_action().unwrap() else {
            panic!("expected I/O write T1");
        };
        let io_id = t1.transaction_id;
        assert_eq!((t1.port_address, t1.data), (0x66BE, 0x66));
        let io_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(io_snapshot).unwrap().snapshot(), io_snapshot);
        cpu.complete_io_write_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_io_write_tstate(io_write_wait(io_id, 0, false))
            .unwrap();
        cpu.complete_io_write_tstate(io_write_wait(io_id, 1, false))
            .unwrap();

        let Z80Action::IoWrite(t3) = cpu.next_action().unwrap() else {
            panic!("expected I/O write T3");
        };
        assert_eq!(t3.phase, IoCyclePhase::T3);
        assert!(t3.device_commit_pending);
        cpu.complete_io_write_tstate(io_write_commit(io_id, 0x77))
            .unwrap();

        assert_eq!(cpu.registers().a, 0x66);
        assert_eq!(cpu.registers().pc, 0x5002);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0xD3 }
        );
    }

    #[test]
    fn ed_out_c_register_opcodes_use_bc_and_complete_in_twelve_tstates() {
        for (subopcode, expected_data) in [
            (0x41, 0x7E), // B
            (0x49, 0x7F), // C
            (0x51, 0x56), // D
            (0x59, 0x78), // E
            (0x61, 0x9A), // H
            (0x69, 0xBC), // L
            (0x79, 0xDE), // A
        ] {
            let initial = Z80Registers {
                pc: 0x7FFE,
                a: 0xDE,
                bc: 0x7E7F,
                de: 0x5678,
                hl: 0x9ABC,
                i: 0x12,
                r: 0xFE,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new_with_identity(initial, 1, 1);
            let mut tstates = 0;

            let first_m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(io_wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(opcode_io(first_m1_id, 0xED))
                .unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;

            let Z80Action::M1(second_m1_t1) = cpu.next_action().unwrap() else {
                panic!("ED prefix must start a second M1 fetch");
            };
            assert_eq!(second_m1_t1.phase, M1Phase::T1);
            assert_eq!(second_m1_t1.transaction_id, first_m1_id + 1);
            assert_eq!(second_m1_t1.address, 0x7FFF);
            let prefix_snapshot = cpu.snapshot();
            let restored_prefix = Z80::restore(prefix_snapshot).unwrap();
            assert_eq!(restored_prefix.snapshot(), prefix_snapshot);
            let Z80ExecutionSnapshot::M1(prefix_state) = prefix_snapshot.execution else {
                panic!("expected second M1 snapshot");
            };
            assert_eq!(prefix_state.prefix, M1Prefix::Ed);

            let second_m1_id = second_m1_t1.transaction_id;
            let mut cpu = restored_prefix;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(opcode_io(second_m1_id, subopcode))
                .unwrap();
            tstates += 1;

            let Z80Action::M1(second_m1_t4) = cpu.next_action().unwrap() else {
                panic!("expected second M1 refresh T4");
            };
            assert_eq!(second_m1_t4.phase, M1Phase::T4);
            assert_eq!(second_m1_t4.address, 0x1280);
            let opcode_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(opcode_snapshot).unwrap().snapshot(),
                opcode_snapshot
            );

            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;
            assert_eq!(cpu.registers().pc, 0x8000);
            assert_eq!(cpu.registers().r, 0x80);

            let Z80Action::IoWrite(io_t1) = cpu.next_action().unwrap() else {
                panic!("ED OUT (C),r must start an I/O write cycle");
            };
            assert_eq!(io_t1.phase, IoCyclePhase::T1);
            assert_eq!(io_t1.transaction_id, first_m1_id + 2);
            assert_eq!(io_t1.port_address, initial.bc);
            assert_eq!(io_t1.data, expected_data);

            let io_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(io_snapshot).unwrap().snapshot(), io_snapshot);
            let mut invalid_io_snapshot = io_snapshot;
            if let Z80ExecutionSnapshot::IoWrite(mut state) = invalid_io_snapshot.execution {
                state.data ^= 0x80;
                invalid_io_snapshot.execution = Z80ExecutionSnapshot::IoWrite(state);
            } else {
                panic!("expected I/O write snapshot");
            }
            assert_eq!(
                Z80::restore(invalid_io_snapshot),
                Err(Z80Error::InvalidSnapshot)
            );
            let mut invalid_port_snapshot = io_snapshot;
            if let Z80ExecutionSnapshot::IoWrite(mut state) = invalid_port_snapshot.execution {
                state.port_address ^= 0x0100;
                invalid_port_snapshot.execution = Z80ExecutionSnapshot::IoWrite(state);
            } else {
                panic!("expected I/O write snapshot");
            }
            assert_eq!(
                Z80::restore(invalid_port_snapshot),
                Err(Z80Error::InvalidSnapshot)
            );

            let io_id = io_t1.transaction_id;
            cpu.complete_io_write_tstate(Z80TStateInput::default())
                .unwrap();
            tstates += 1;
            cpu.complete_io_write_tstate(io_write_wait_for(
                io_id,
                initial.bc,
                expected_data,
                0,
                false,
            ))
            .unwrap();
            tstates += 1;
            cpu.complete_io_write_tstate(io_write_wait_for(
                io_id,
                initial.bc,
                expected_data,
                1,
                false,
            ))
            .unwrap();
            tstates += 1;

            let Z80Action::IoWrite(io_t3) = cpu.next_action().unwrap() else {
                panic!("expected I/O write T3");
            };
            assert_eq!(io_t3.phase, IoCyclePhase::T3);
            assert_eq!(io_t3.port_address, initial.bc);
            assert_eq!(io_t3.data, expected_data);
            assert!(io_t3.device_commit_pending);
            cpu.complete_io_write_tstate(io_write_commit_for(
                io_id,
                initial.bc,
                expected_data,
                io_id + 1,
            ))
            .unwrap();
            tstates += 1;

            assert_eq!(tstates, 12);
            assert_eq!(cpu.registers().pc, 0x8000);
            assert_eq!(cpu.registers().r, 0x80);
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InstructionBoundary { opcode: subopcode }
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
        }
    }

    #[test]
    fn ed_out_c_register_snapshot_restores_wait_extension_without_changing_request() {
        let initial = Z80Registers {
            pc: 0x9000,
            a: 0xA5,
            bc: 0x7E7F,
            de: 0x1234,
            hl: 0x5678,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new_with_identity(initial, 1, 1);
        let first_m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(io_wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode_io(first_m1_id, 0xED))
            .unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::M1(second_m1) = cpu.next_action().unwrap() else {
            panic!("expected ED second M1");
        };
        let second_m1_id = second_m1.transaction_id;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(io_wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode_io(second_m1_id, 0x41))
            .unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::IoWrite(io_t1) = cpu.next_action().unwrap() else {
            panic!("expected OUT (C),B I/O cycle");
        };
        let io_id = io_t1.transaction_id;
        cpu.complete_io_write_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_io_write_tstate(io_write_wait_for(io_id, initial.bc, 0x7E, 0, true))
            .unwrap();

        let snapshot = cpu.snapshot();
        let mut restored = Z80::restore(snapshot).unwrap();
        let Z80Action::IoWrite(tw_automatic) = restored.next_action().unwrap() else {
            panic!("expected mandatory automatic TW after T2 WAIT");
        };
        assert_eq!(tw_automatic.phase, IoCyclePhase::TwAutomatic);
        assert_eq!(tw_automatic.transaction_id, io_id);
        assert_eq!(tw_automatic.port_address, initial.bc);
        assert_eq!(tw_automatic.data, 0x7E);

        restored
            .complete_io_write_tstate(io_write_wait_for(io_id, initial.bc, 0x7E, 1, true))
            .unwrap();
        let Z80Action::IoWrite(tw_external) = restored.next_action().unwrap() else {
            panic!("expected external WAIT extension");
        };
        assert_eq!(tw_external.phase, IoCyclePhase::TwExternal);
        assert_eq!(tw_external.transaction_id, io_id);
        assert_eq!(tw_external.port_address, initial.bc);
        assert_eq!(tw_external.data, 0x7E);
    }

    #[test]
    fn ed_out_c_undocumented_zero_source_remains_unsupported() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0xA000,
            bc: 0x7E7F,
            ..Z80Registers::default()
        });
        let first_m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(first_m1_id, 0xED)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::M1(second_m1) = cpu.next_action().unwrap() else {
            panic!("expected ED second M1");
        };
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(
            second_m1.transaction_id,
            0,
            WaitBoundary::T2Falling,
            false,
        ))
        .unwrap();
        cpu.complete_m1_tstate(opcode(second_m1.transaction_id, 0x71))
            .unwrap();
        assert_eq!(
            cpu.complete_m1_tstate(Z80TStateInput::default()),
            Err(Z80Error::UnsupportedOpcode {
                opcode: 0x71,
                address: 0xA001,
            })
        );
        assert!(matches!(
            cpu.snapshot().execution,
            Z80ExecutionSnapshot::Fault {
                opcode: 0x71,
                address: 0xA001
            }
        ));
    }

    #[test]
    fn io_snapshot_preserves_automatic_tw_phase_after_t2() {
        let mut cpu = Z80::new_with_identity(
            Z80Registers {
                pc: 0x6000,
                a: 0xA5,
                ..Z80Registers::default()
            },
            1,
            1,
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(io_wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode_io(m1_id, 0xDB)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(operand) = cpu.next_action().unwrap() else {
            panic!("expected operand read");
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(io_wait(
            operand.transaction_id,
            0,
            WaitBoundary::T2Falling,
            false,
        ))
        .unwrap();
        cpu.complete_memory_read_tstate(memory_io(operand.transaction_id, 0xBE))
            .unwrap();

        let Z80Action::IoRead(t1) = cpu.next_action().unwrap() else {
            panic!("expected I/O read");
        };
        let io_id = t1.transaction_id;
        cpu.complete_io_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_io_read_tstate(io_read_wait(io_id, 0, true))
            .unwrap();

        let snapshot = cpu.snapshot();
        let mut restored = Z80::restore(snapshot).unwrap();
        let Z80Action::IoRead(tw_auto) = restored.next_action().unwrap() else {
            panic!("expected automatic TW after restore");
        };
        assert_eq!(tw_auto.phase, IoCyclePhase::TwAutomatic);
        restored
            .complete_io_read_tstate(io_read_wait(io_id, 1, false))
            .unwrap();
        let Z80Action::IoRead(tw_external) = restored.next_action().unwrap() else {
            panic!("expected external TW after restore");
        };
        assert_eq!(tw_external.phase, IoCyclePhase::T3);
    }

    #[test]
    fn ld_a_immediate_uses_a_separate_resumable_memory_read_cycle() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x2000,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x3E)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
            panic!("expected immediate memory read T1");
        };
        assert_eq!(
            (t1.phase, t1.address, t1.mreq_n, t1.rd_n),
            (MemoryReadPhase::T1, 0x2001, true, true)
        );
        let read_id = t1.transaction_id;
        assert_eq!(read_id, m1_id + 1);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();

        let Z80Action::MemoryRead(t2) = cpu.next_action().unwrap() else {
            panic!("expected T2");
        };
        assert!(t2.wait_sample && !t2.mreq_n && !t2.rd_n);
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();

        let Z80Action::MemoryRead(t3) = cpu.next_action().unwrap() else {
            panic!("expected T3");
        };
        assert!(t3.data_sample);
        cpu.complete_memory_read_tstate(memory(read_id, 0x42))
            .unwrap();

        assert_eq!(cpu.registers().a, 0x42);
        assert_eq!(cpu.registers().pc, 0x2002);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x3E }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x3E));
    }

    #[test]
    fn memory_read_wait_keeps_identity_and_snapshot_restores_pending_sample() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x3000,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x3E)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
            panic!("expected T1");
        };
        let read_id = t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        let Z80Action::MemoryRead(tw) = cpu.next_action().unwrap() else {
            panic!("expected Tw");
        };
        assert_eq!(
            (tw.phase, tw.transaction_id),
            (MemoryReadPhase::Wait, read_id)
        );

        let restored = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(restored.snapshot(), cpu.snapshot());
        restored.next_action().unwrap();
    }

    #[test]
    fn memory_read_sample_is_required_and_identity_checked_atomically() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x3E)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
            panic!("expected T1");
        };
        let read_id = t1.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();

        let before = cpu.snapshot();
        assert_eq!(
            cpu.complete_memory_read_tstate(Z80TStateInput::default()),
            Err(Z80Error::MissingMemorySample)
        );
        assert_eq!(cpu.snapshot(), before);
        assert_eq!(
            cpu.complete_memory_read_tstate(memory(read_id + 1, 0x55)),
            Err(Z80Error::WrongTransactionKey {
                expected: key(read_id),
                received: key(read_id + 1)
            })
        );
        assert_eq!(cpu.snapshot(), before);

        cpu.complete_memory_read_tstate(memory(read_id, 0x55))
            .unwrap();
        assert_eq!(cpu.registers().a, 0x55);
        assert_eq!(cpu.registers().pc, 0x4002);
    }

    #[test]
    fn wait_extends_m1_without_changing_transaction_identity() {
        let mut cpu = Z80::new(Z80Registers::default());
        let id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        let Z80Action::M1(tw) = cpu.next_action().unwrap() else {
            panic!("expected Tw");
        };
        assert_eq!((tw.phase, tw.transaction_id), (M1Phase::Wait, id));
        cpu.complete_m1_tstate(wait(id, 1, WaitBoundary::TwFalling, true))
            .unwrap();
        cpu.complete_m1_tstate(wait(id, 2, WaitBoundary::TwFalling, false))
            .unwrap();
        let Z80Action::M1(t3) = cpu.next_action().unwrap() else {
            panic!("expected T3");
        };
        assert_eq!((t3.transaction_id, t3.phase), (id, M1Phase::T3));
        cpu.complete_m1_tstate(opcode(id, 0x00)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        assert_eq!(cpu.registers().pc, 1);
    }

    #[test]
    fn wrong_sample_identity_and_wrong_phase_are_atomic() {
        let mut cpu = Z80::new(Z80Registers::default());
        let id = cpu.begin_instruction().unwrap();
        let before = cpu.snapshot();
        assert_eq!(
            cpu.complete_m1_tstate(opcode(id, 0)),
            Err(Z80Error::UnexpectedInput)
        );
        assert_eq!(cpu.snapshot(), before);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        let before_t3 = cpu.snapshot();
        assert_eq!(
            cpu.complete_m1_tstate(opcode(id + 1, 0)),
            Err(Z80Error::WrongTransactionKey {
                expected: key(id),
                received: key(id + 1)
            })
        );
        assert_eq!(cpu.snapshot(), before_t3);
    }

    #[test]
    fn snapshot_restore_preserves_mid_wait_continuation() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4567,
            a: 0,
            bc: 0,
            de: 0,
            hl: 0,
            sp: 0,
            i: 0x12,
            r: 0xFE,
        });
        let id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        cpu.complete_m1_tstate(wait(id, 1, WaitBoundary::TwFalling, true))
            .unwrap();
        let restored = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(restored.snapshot(), cpu.snapshot());
        assert_eq!(restored.next_action(), cpu.next_action());
    }

    #[test]
    fn restore_rejects_inconsistent_refresh_and_phase_history() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x1000,
            a: 0,
            bc: 0,
            de: 0,
            hl: 0,
            sp: 0,
            i: 0x34,
            r: 0x7F,
        });
        cpu.begin_instruction().unwrap();
        let mut snapshot = cpu.snapshot();
        let Z80ExecutionSnapshot::M1(mut m1) = snapshot.execution else {
            panic!("expected M1 snapshot");
        };
        m1.refresh_address ^= 1;
        snapshot.execution = Z80ExecutionSnapshot::M1(m1);
        assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));

        let mut cpu = Z80::new(Z80Registers::default());
        cpu.begin_instruction().unwrap();
        let mut snapshot = cpu.snapshot();
        let Z80ExecutionSnapshot::M1(mut m1) = snapshot.execution else {
            panic!("expected M1 snapshot");
        };
        m1.phase = M1Phase::T2;
        m1.opcode = Some(0x00);
        snapshot.execution = Z80ExecutionSnapshot::M1(m1);
        assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));
    }

    #[test]
    fn transaction_id_exhaustion_is_rejected_before_instruction_starts() {
        let snapshot = super::Z80Snapshot {
            version: Z80_SNAPSHOT_VERSION,
            registers: Z80Registers::default(),
            architectural_state: Z80ArchitecturalState::synthetic_zeroed(),
            owner: 0,
            generation: 0,
            next_transaction_id: u64::MAX - 1,
            execution: Z80ExecutionSnapshot::Ready,
        };
        let mut cpu = Z80::restore(snapshot).unwrap();
        let before = cpu.snapshot();
        assert_eq!(cpu.begin_instruction(), Err(Z80Error::RequestIdExhausted));
        assert_eq!(cpu.snapshot(), before);
    }

    #[test]
    fn ld_hl_a_commits_only_at_wr_deassert_and_consumes_ledger_receipt() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            a: 0xA5,
            hl: 0xC123,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x77)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryWrite(t1) = cpu.next_action().unwrap() else {
            panic!("expected memory-write T1");
        };
        let write_id = t1.transaction_id;
        assert_eq!((t1.address, t1.data), (0xC123, 0xA5));
        assert!(t1.mreq_n && t1.wr_n && !t1.commit_boundary);

        cpu.complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_write_tstate(write_wait(write_id, 0xC123, 0xA5, 0, true))
            .unwrap();
        let Z80Action::MemoryWrite(tw) = cpu.next_action().unwrap() else {
            panic!("expected memory-write Tw");
        };
        assert_eq!(tw.phase, MemoryWritePhase::Wait);
        assert_eq!(tw.transaction_id, write_id);
        cpu.complete_memory_write_tstate(write_wait(write_id, 0xC123, 0xA5, 1, false))
            .unwrap();

        let Z80Action::MemoryWrite(t3) = cpu.next_action().unwrap() else {
            panic!("expected memory-write T3");
        };
        assert_eq!(t3.phase, MemoryWritePhase::T3);
        assert!(!t3.mreq_n && !t3.wr_n && t3.commit_boundary);

        let before = cpu.snapshot();
        assert_eq!(
            cpu.complete_memory_write_tstate(Z80TStateInput::default()),
            Err(Z80Error::MissingMemoryCommit)
        );
        assert_eq!(cpu.snapshot(), before);

        let transaction_key = cpu.transaction_key(write_id);
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(transaction_key, 0xC123, 0xA5).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let effects = Cell::new(0_u8);
        let first_receipt = ledger
            .commit_with(
                transaction_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                0xC123_A500,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        let ledger_snapshot = ledger.snapshot();
        let mut restored_ledger = PendingBusTransaction::restore(ledger_snapshot).unwrap();
        let retry_receipt = restored_ledger
            .commit_with(
                transaction_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                0xC123_A500,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        assert_eq!(first_receipt, retry_receipt);
        assert_eq!(effects.get(), 1);

        let mut restored_cpu = Z80::restore(before).unwrap();
        restored_cpu
            .complete_memory_write_tstate(Z80TStateInput {
                memory_commit: Some(retry_receipt),
                ..Z80TStateInput::default()
            })
            .unwrap();
        assert_eq!(restored_cpu.registers().pc, 0x4001);
        assert_eq!(
            restored_cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x77 }
        );
        assert_eq!(restored_cpu.acknowledge_instruction_boundary(), Ok(0x77));
    }

    #[test]
    fn stale_generation_sample_is_rejected_before_cpu_mutation() {
        let mut cpu = Z80::new_with_identity(Z80Registers::default(), 0x51, 7);
        let id = cpu.begin_instruction().unwrap();
        let active_key = cpu.transaction_key(id);

        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let mut wait_ledger =
            PendingBusTransaction::new(TransactionDescriptor::memory_read(active_key, 0).unwrap())
                .unwrap();
        wait_ledger.begin().unwrap();
        let wait = wait_ledger
            .record_wait_sample(
                active_key,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        cpu.complete_m1_tstate(Z80TStateInput {
            wait_observation: Some(wait),
            opcode_sample: None,
            memory_sample: None,
            memory_commit: None,
            io_sample: None,
            io_commit: None,
        })
        .unwrap();

        let stale_key = TransactionKey {
            owner: active_key.owner,
            id: active_key.id,
            generation: active_key.generation + 1,
        };
        let mut stale_ledger =
            PendingBusTransaction::new(TransactionDescriptor::opcode_fetch(stale_key, 0).unwrap())
                .unwrap();
        stale_ledger.begin().unwrap();
        let stale_sample = stale_ledger
            .sample(stale_key, 0, BusBoundary::M1OpcodeT3, 0)
            .unwrap();

        let before = cpu.snapshot();
        assert_eq!(
            cpu.complete_m1_tstate(Z80TStateInput {
                wait_observation: None,
                opcode_sample: Some(stale_sample),
                memory_sample: None,
                memory_commit: None,
                io_sample: None,
                io_commit: None,
            }),
            Err(Z80Error::WrongTransactionKey {
                expected: active_key,
                received: stale_key,
            })
        );
        assert_eq!(cpu.snapshot(), before);
    }

    #[test]
    fn ld_register_to_register_covers_all_49_pairs_and_snapshot_boundaries() {
        let registers = [
            (Z80Register8::B, 0_u8),
            (Z80Register8::C, 1_u8),
            (Z80Register8::D, 2_u8),
            (Z80Register8::E, 3_u8),
            (Z80Register8::H, 4_u8),
            (Z80Register8::L, 5_u8),
            (Z80Register8::A, 7_u8),
        ];

        let initial = Z80Registers {
            pc: 0xFFFF,
            a: 0x78,
            bc: 0x1223,
            de: 0x3445,
            hl: 0x5667,
            sp: 0,
            i: 0x9A,
            r: 0xFF,
        };

        for (destination, destination_code) in registers {
            for (source, source_code) in registers {
                let opcode_byte = 0x40 | (destination_code << 3) | source_code;
                let mut expected = initial;
                let source_value = match source {
                    Z80Register8::A => initial.a,
                    Z80Register8::B => (initial.bc >> 8) as u8,
                    Z80Register8::C => initial.bc as u8,
                    Z80Register8::D => (initial.de >> 8) as u8,
                    Z80Register8::E => initial.de as u8,
                    Z80Register8::H => (initial.hl >> 8) as u8,
                    Z80Register8::L => initial.hl as u8,
                };
                match destination {
                    Z80Register8::A => expected.a = source_value,
                    Z80Register8::B => {
                        expected.bc = (u16::from(source_value) << 8) | (expected.bc & 0x00FF);
                    }
                    Z80Register8::C => {
                        expected.bc = (expected.bc & 0xFF00) | u16::from(source_value);
                    }
                    Z80Register8::D => {
                        expected.de = (u16::from(source_value) << 8) | (expected.de & 0x00FF);
                    }
                    Z80Register8::E => {
                        expected.de = (expected.de & 0xFF00) | u16::from(source_value);
                    }
                    Z80Register8::H => {
                        expected.hl = (u16::from(source_value) << 8) | (expected.hl & 0x00FF);
                    }
                    Z80Register8::L => {
                        expected.hl = (expected.hl & 0xFF00) | u16::from(source_value);
                    }
                }
                expected.pc = initial.pc.wrapping_add(1);
                expected.r = 0x80;

                let mut cpu = Z80::new(initial);
                let m1_id = cpu.begin_instruction().unwrap();
                assert_eq!(m1_id, 0);
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();

                let m1_t4_snapshot = cpu.snapshot();
                let restored_before_t4 = Z80::restore(m1_t4_snapshot).unwrap();
                assert_eq!(restored_before_t4.snapshot(), m1_t4_snapshot);
                assert_eq!(restored_before_t4.registers(), initial);

                let mut restored = restored_before_t4;
                restored
                    .complete_m1_tstate(Z80TStateInput::default())
                    .unwrap();

                assert_eq!(restored.registers(), expected, "opcode {opcode_byte:#04X}");
                assert_eq!(
                    restored.next_action().unwrap(),
                    Z80Action::InstructionBoundary {
                        opcode: opcode_byte
                    }
                );
                let boundary_snapshot = restored.snapshot();
                assert_eq!(
                    Z80::restore(boundary_snapshot).unwrap().snapshot(),
                    boundary_snapshot
                );
                assert_eq!(boundary_snapshot.next_transaction_id, 2);

                for memory_opcode in [
                    0x46, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x7E, // source (HL)
                    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, // destination (HL)
                ] {
                    assert!(register_transfer_fields(memory_opcode).is_none());
                    let mut memory_boundary = boundary_snapshot;
                    memory_boundary.execution = Z80ExecutionSnapshot::InstructionBoundary {
                        opcode: memory_opcode,
                    };
                    // These opcodes already have independent memory-cycle implementations.
                    assert_eq!(
                        Z80::restore(memory_boundary).unwrap().snapshot(),
                        memory_boundary
                    );
                }

                let mut invalid_halt = boundary_snapshot;
                invalid_halt.execution = Z80ExecutionSnapshot::InstructionBoundary { opcode: 0x76 };
                assert_eq!(Z80::restore(invalid_halt), Err(Z80Error::InvalidSnapshot));

                assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
            }
        }
    }

    #[test]
    fn ld_register_to_register_excludes_hl_memory_encodings_and_halt() {
        for opcode_byte in [
            0x46, 0x4E, 0x56, 0x5E, 0x66, 0x6E, 0x7E, // source (HL)
            0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x77, // destination (HL)
            0x76, // HALT
        ] {
            assert!(register_transfer_fields(opcode_byte).is_none());
        }
    }

    #[test]
    fn ed_im_modes_select_mode_and_preserve_other_architectural_state() {
        for (subopcode, expected_mode) in [
            (0x46_u8, Z80InterruptMode::Mode0),
            (0x56_u8, Z80InterruptMode::Mode1),
            (0x5E_u8, Z80InterruptMode::Mode2),
        ] {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x4000,
                    r: 0x80,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: 0xA5,
                    iff1: true,
                    iff2: false,
                    ei_delay: true,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let first = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(first, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(first, 0xED)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
                panic!("ED prefix must request its second M1");
            };
            assert_eq!(second_t1.address, 0x4001);
            assert_eq!(second_t1.transaction_id, first + 1);
            let second = second_t1.transaction_id;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(second, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(second, subopcode)).unwrap();
            let pending = cpu.snapshot();
            assert_eq!(Z80::restore(pending).unwrap().snapshot(), pending);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            assert_eq!(cpu.architectural_state().interrupt_mode, expected_mode);
            assert_eq!(cpu.architectural_state().f, 0xA5);
            assert!(cpu.architectural_state().iff1);
            assert!(!cpu.architectural_state().iff2);
            assert!(cpu.architectural_state().ei_delay);
            assert_eq!(cpu.registers().pc, 0x4002);
            assert_eq!(cpu.registers().r, 0x82);
            let boundary = cpu.snapshot();
            assert_eq!(
                boundary.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode: subopcode,
                }
            );
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            let mut invalid_boundary = boundary;
            invalid_boundary.architectural_state.interrupt_mode = match expected_mode {
                Z80InterruptMode::Mode0 => Z80InterruptMode::Mode1,
                Z80InterruptMode::Mode1 => Z80InterruptMode::Mode2,
                Z80InterruptMode::Mode2 => Z80InterruptMode::Mode0,
            };
            assert_eq!(
                Z80::restore(invalid_boundary),
                Err(Z80Error::InvalidSnapshot)
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
        }
    }

    #[test]
    fn ed_neg_updates_accumulator_and_documented_flags_without_advancing_global_time() {
        for accumulator in 0_u8..=u8::MAX {
            for initial_flags in [0x00_u8, 0x28, 0xD7, 0xFF] {
                let mut cpu = Z80::new_with_architectural_state(
                    Z80Registers {
                        pc: 0x5000,
                        a: accumulator,
                        r: 0x80,
                        ..Z80Registers::default()
                    },
                    Z80ArchitecturalState {
                        f: initial_flags,
                        iff1: true,
                        iff2: false,
                        ei_delay: true,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                let first = cpu.begin_instruction().unwrap();
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                cpu.complete_m1_tstate(wait(first, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                cpu.complete_m1_tstate(opcode(first, 0xED)).unwrap();
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

                let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
                    panic!("ED prefix must request its second M1");
                };
                let second = second_t1.transaction_id;
                assert_eq!(second, first + 1);
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                cpu.complete_m1_tstate(wait(second, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                cpu.complete_m1_tstate(opcode(second, 0x44)).unwrap();
                let pending = cpu.snapshot();
                assert_eq!(Z80::restore(pending).unwrap().snapshot(), pending);
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

                let result = 0_u8.wrapping_sub(accumulator);
                let mut expected_flags = initial_flags & 0x28;
                if result & 0x80 != 0 {
                    expected_flags |= 0x80;
                }
                if result == 0 {
                    expected_flags |= 0x40;
                }
                if accumulator & 0x0F != 0 {
                    expected_flags |= 0x10;
                }
                if accumulator == 0x80 {
                    expected_flags |= 0x04;
                }
                expected_flags |= 0x02;
                if accumulator != 0 {
                    expected_flags |= 0x01;
                }

                assert_eq!(cpu.registers().a, result, "A={accumulator:02X}");
                assert_eq!(
                    cpu.architectural_state().f,
                    expected_flags,
                    "A={accumulator:02X}, F={initial_flags:02X}"
                );
                assert!(cpu.architectural_state().iff1);
                assert!(!cpu.architectural_state().iff2);
                assert!(cpu.architectural_state().ei_delay);
                assert_eq!(cpu.registers().pc, 0x5002);
                assert_eq!(cpu.registers().r, 0x82);
                let boundary = cpu.snapshot();
                assert_eq!(
                    boundary.execution,
                    Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                        prefix: M1Prefix::Ed,
                        opcode: 0x44,
                    }
                );
                assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
                assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x44));
            }
        }
    }

    #[test]
    fn unsupported_opcode_faults_explicitly_after_m1() {
        let mut cpu = Z80::new(Z80Registers::default());
        let id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(id, 0x76)).unwrap();
        assert_eq!(
            cpu.complete_m1_tstate(Z80TStateInput::default()),
            Err(Z80Error::UnsupportedOpcode {
                opcode: 0x76,
                address: 0
            })
        );
        assert_eq!(
            cpu.next_action(),
            Err(Z80Error::UnsupportedOpcode {
                opcode: 0x76,
                address: 0
            })
        );
    }

    #[test]
    fn ld_indirect_bc_and_de_a_write_selected_pair_and_validate_snapshot() {
        for (opcode_byte, registers, expected_address) in [
            (
                0x02,
                Z80Registers {
                    pc: 0x4100,
                    a: 0xA6,
                    bc: 0xC234,
                    de: 0xD345,
                    ..Z80Registers::default()
                },
                0xC234,
            ),
            (
                0x12,
                Z80Registers {
                    pc: 0x4200,
                    a: 0x5B,
                    bc: 0xC234,
                    de: 0xD345,
                    ..Z80Registers::default()
                },
                0xD345,
            ),
        ] {
            let mut cpu = Z80::new(registers);
            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let Z80Action::MemoryWrite(t1) = cpu.next_action().unwrap() else {
                panic!("expected indirect memory-write T1");
            };
            assert_eq!((t1.address, t1.data), (expected_address, registers.a));
            let snapshot = cpu.snapshot();
            let mut invalid = snapshot;
            if opcode_byte == 0x02 {
                invalid.registers.bc ^= 1;
            } else {
                invalid.registers.de ^= 1;
            }
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

            let mut restored = Z80::restore(snapshot).unwrap();
            let write_id = t1.transaction_id;
            restored
                .complete_memory_write_tstate(Z80TStateInput::default())
                .unwrap();
            restored
                .complete_memory_write_tstate(write_wait(
                    write_id,
                    expected_address,
                    registers.a,
                    0,
                    false,
                ))
                .unwrap();
            let Z80Action::MemoryWrite(t3) = restored.next_action().unwrap() else {
                panic!("expected indirect memory-write T3");
            };
            assert!(t3.commit_boundary);
            let key = restored.transaction_key(write_id);
            let mut ledger = PendingBusTransaction::new(
                TransactionDescriptor::memory_write(key, expected_address, registers.a).unwrap(),
            )
            .unwrap();
            ledger.begin().unwrap();
            let receipt = ledger
                .commit_with(
                    key,
                    0,
                    BusBoundary::MemoryWriteWrDeassert,
                    (u64::from(expected_address) << 8) | u64::from(registers.a),
                    || Ok::<(), ()>(()),
                )
                .unwrap();
            restored
                .complete_memory_write_tstate(Z80TStateInput {
                    memory_commit: Some(receipt),
                    ..Z80TStateInput::default()
                })
                .unwrap();
            assert_eq!(restored.registers().pc, registers.pc.wrapping_add(1));
            assert_eq!(
                restored.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn ld_register_immediate_samples_operand_and_restores_pending_read() {
        for (opcode_byte, expected_a, expected_bc, expected_de, expected_hl) in [
            (0x06, 0x11, 0xAA33, 0x4455, 0x6677),
            (0x0E, 0x11, 0x22AA, 0x4455, 0x6677),
            (0x16, 0x11, 0x2233, 0xAA55, 0x6677),
            (0x1E, 0x11, 0x2233, 0x44AA, 0x6677),
            (0x26, 0x11, 0x2233, 0x4455, 0xAA77),
            (0x2E, 0x11, 0x2233, 0x4455, 0x66AA),
            (0x3E, 0xAA, 0x2233, 0x4455, 0x6677),
        ] {
            let initial = Z80Registers {
                pc: 0x2000,
                a: 0x11,
                bc: 0x2233,
                de: 0x4455,
                hl: 0x6677,
                ..Z80Registers::default()
            };
            let mut expected = initial;
            expected.pc = 0x2002;
            expected.r = 1;
            expected.a = expected_a;
            expected.bc = expected_bc;
            expected.de = expected_de;
            expected.hl = expected_hl;

            let mut cpu = Z80::new(initial);
            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let Z80Action::MemoryRead(t1) = cpu.next_action().unwrap() else {
                panic!("expected immediate memory-read T1");
            };
            assert_eq!(t1.address, 0x2001);
            let read_id = t1.transaction_id;
            let snapshot = cpu.snapshot();
            let restored = Z80::restore(snapshot).unwrap();
            assert_eq!(restored.snapshot(), snapshot);

            let mut invalid = snapshot;
            invalid.registers.pc = invalid.registers.pc.wrapping_add(1);
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

            let mut restored = restored;
            restored
                .complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            restored
                .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            restored
                .complete_memory_read_tstate(memory(read_id, 0xAA))
                .unwrap();

            assert_eq!(restored.registers(), expected);
            assert_eq!(
                restored.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn ld_hl_immediate_reads_operand_then_commits_distinct_memory_write() {
        let initial = Z80Registers {
            pc: 0x2200,
            a: 0x55,
            hl: 0xC345,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new(initial);
        let mut tstates = 0;

        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode(m1_id, 0x36)).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;

        let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
            panic!("expected immediate operand read T1");
        };
        assert_eq!(read_t1.address, 0x2201);
        assert_eq!(read_t1.transaction_id, m1_id + 1);
        let read_id = read_t1.transaction_id;
        let read_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(read_snapshot).unwrap().snapshot(),
            read_snapshot
        );

        let mut invalid_read = read_snapshot;
        invalid_read.registers.pc = invalid_read.registers.pc.wrapping_add(1);
        assert_eq!(Z80::restore(invalid_read), Err(Z80Error::InvalidSnapshot));

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_memory_read_tstate(memory(read_id, 0xA9))
            .unwrap();
        tstates += 1;

        let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
            panic!("expected memory write T1 after immediate sample");
        };
        assert_eq!(write_t1.transaction_id, read_id + 1);
        assert_eq!(write_t1.address, initial.hl);
        assert_eq!(write_t1.data, 0xA9);
        let write_id = write_t1.transaction_id;
        let write_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(write_snapshot).unwrap().snapshot(),
            write_snapshot
        );

        let mut invalid_write = write_snapshot;
        invalid_write.registers.hl = invalid_write.registers.hl.wrapping_add(1);
        assert_eq!(Z80::restore(invalid_write), Err(Z80Error::InvalidSnapshot));

        let mut restored = Z80::restore(write_snapshot).unwrap();
        restored
            .complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        restored
            .complete_memory_write_tstate(write_wait(write_id, initial.hl, 0xA9, 0, false))
            .unwrap();
        tstates += 1;

        let Z80Action::MemoryWrite(write_t3) = restored.next_action().unwrap() else {
            panic!("expected memory write T3");
        };
        assert!(write_t3.commit_boundary);
        let key = restored.transaction_key(write_id);
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(key, initial.hl, 0xA9).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let receipt = ledger
            .commit_with(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                (u64::from(initial.hl) << 8) | 0xA9,
                || Ok::<(), ()>(()),
            )
            .unwrap();
        restored
            .complete_memory_write_tstate(Z80TStateInput {
                memory_commit: Some(receipt),
                ..Z80TStateInput::default()
            })
            .unwrap();
        tstates += 1;

        assert_eq!(tstates, 10);
        assert_eq!(restored.registers().pc, 0x2202);
        assert_eq!(restored.registers().hl, initial.hl);
        assert_eq!(restored.registers().a, initial.a);
        assert_eq!(
            restored.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x36 }
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x36));
    }

    #[test]
    fn jp_nn_reads_little_endian_target_in_ten_tstates_and_restores() {
        let initial = Z80Registers {
            pc: 0x2300,
            a: 0x5A,
            hl: 0xC345,
            ..Z80Registers::default()
        };
        let initial_flags = 0xA5;
        let mut cpu = Z80::new_with_architectural_state(
            initial,
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let mut tstates = 0;

        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(opcode(m1_id, 0xC3)).unwrap();
        tstates += 1;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        tstates += 1;

        let Z80Action::MemoryRead(low_t1) = cpu.next_action().unwrap() else {
            panic!("expected JP nn low-byte read T1");
        };
        assert_eq!(low_t1.address, 0x2301);
        assert_eq!(low_t1.transaction_id, m1_id + 1);
        let low_id = low_t1.transaction_id;
        let low_snapshot = cpu.snapshot();
        assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
        let mut invalid_low = low_snapshot;
        invalid_low.registers.pc = invalid_low.registers.pc.wrapping_add(1);
        assert_eq!(Z80::restore(invalid_low), Err(Z80Error::InvalidSnapshot));

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        let low_t2_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(low_t2_snapshot).unwrap().snapshot(),
            low_t2_snapshot
        );
        cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        let low_t3_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(low_t3_snapshot).unwrap().snapshot(),
            low_t3_snapshot
        );
        cpu.complete_memory_read_tstate(memory(low_id, 0x34))
            .unwrap();
        tstates += 1;

        let Z80Action::MemoryRead(high_t1) = cpu.next_action().unwrap() else {
            panic!("expected JP nn high-byte read T1");
        };
        assert_eq!(high_t1.address, 0x2302);
        assert_eq!(high_t1.transaction_id, low_id + 1);
        let high_id = high_t1.transaction_id;
        let high_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_snapshot).unwrap().snapshot(),
            high_snapshot
        );
        let mut invalid_high = high_snapshot;
        invalid_high.registers.pc = invalid_high.registers.pc.wrapping_add(1);
        assert_eq!(Z80::restore(invalid_high), Err(Z80Error::InvalidSnapshot));

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        tstates += 1;
        let high_t2_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_t2_snapshot).unwrap().snapshot(),
            high_t2_snapshot
        );
        cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        tstates += 1;
        cpu.complete_memory_read_tstate(memory(high_id, 0x12))
            .unwrap();
        tstates += 1;

        assert_eq!(tstates, 10);
        assert_eq!(cpu.registers().pc, 0x1234);
        assert_eq!(cpu.registers().r, 1);
        assert_eq!(cpu.registers().a, initial.a);
        assert_eq!(cpu.registers().hl, initial.hl);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0xC3 }
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC3));
    }

    #[test]
    fn jp_cc_nn_covers_all_conditions_taken_and_not_taken_without_changing_flags() {
        let cases = [
            (0xC2, 0x40, false), // NZ
            (0xCA, 0x40, true),  // Z
            (0xD2, 0x01, false), // NC
            (0xDA, 0x01, true),  // C
            (0xE2, 0x04, false), // PO
            (0xEA, 0x04, true),  // PE
            (0xF2, 0x80, false), // P
            (0xFA, 0x80, true),  // M
        ];

        for (opcode_byte, condition_mask, set_means_taken) in cases {
            for taken in [false, true] {
                let initial_flags = (0xA5 & !condition_mask)
                    | if taken == set_means_taken {
                        condition_mask
                    } else {
                        0
                    };
                let initial = Z80Registers {
                    pc: 0x2300,
                    a: 0x5A,
                    hl: 0xC345,
                    ..Z80Registers::default()
                };
                let mut cpu = Z80::new_with_architectural_state(
                    initial,
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                let m1_id = cpu.begin_instruction().unwrap();
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

                let Z80Action::MemoryRead(low_t1) = cpu.next_action().unwrap() else {
                    panic!("expected JP cc,nn low-byte read");
                };
                assert_eq!(low_t1.address, 0x2301);
                let low_id = low_t1.transaction_id;
                let low_snapshot = cpu.snapshot();
                assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);

                cpu.complete_memory_read_tstate(Z80TStateInput::default())
                    .unwrap();
                cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                cpu.complete_memory_read_tstate(memory(low_id, 0x34))
                    .unwrap();

                let Z80Action::MemoryRead(high_t1) = cpu.next_action().unwrap() else {
                    panic!("expected JP cc,nn high-byte read");
                };
                assert_eq!(high_t1.address, 0x2302);
                let high_id = high_t1.transaction_id;
                assert_eq!(high_id, low_id + 1);
                let high_snapshot = cpu.snapshot();
                assert_eq!(
                    Z80::restore(high_snapshot).unwrap().snapshot(),
                    high_snapshot
                );

                let mut invalid_condition = high_snapshot;
                invalid_condition.architectural_state.f ^= condition_mask;
                assert_eq!(
                    Z80::restore(invalid_condition),
                    Err(Z80Error::InvalidSnapshot)
                );

                cpu.complete_memory_read_tstate(Z80TStateInput::default())
                    .unwrap();
                cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                cpu.complete_memory_read_tstate(memory(high_id, 0x12))
                    .unwrap();

                assert_eq!(cpu.registers().pc, if taken { 0x1234 } else { 0x2303 });
                assert_eq!(cpu.registers().r, 1);
                assert_eq!(cpu.registers().a, initial.a);
                assert_eq!(cpu.registers().hl, initial.hl);
                assert_eq!(cpu.architectural_state().f, initial_flags);
                assert_eq!(
                    cpu.next_action().unwrap(),
                    Z80Action::InstructionBoundary {
                        opcode: opcode_byte
                    }
                );
                assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
            }
        }
    }

    #[test]
    fn jp_cc_nn_not_taken_wraps_operand_fetch_and_sequential_pc() {
        let initial_flags = 0x40; // Z set: NZ is false.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0xFFFE,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0xC2)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0xFFFF);
                pins.transaction_id
            }
            other => panic!("expected JP NZ low-byte read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(low_id, 0x34))
            .unwrap();

        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0x0000);
                pins.transaction_id
            }
            other => panic!("expected JP NZ high-byte read, got {other:?}"),
        };
        assert_eq!(high_id, low_id + 1);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(high_id, 0x12))
            .unwrap();

        assert_eq!(cpu.registers().pc, 0x0001);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0xC2 })
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC2));
    }

    #[test]
    fn jp_hl_loads_pc_from_hl_in_one_m1_without_changing_flags() {
        let initial_flags = 0xD7;
        for target in [0x0000, 0x1234, 0xFFFF] {
            let initial = Z80Registers {
                pc: 0xFFFF,
                hl: target,
                r: 0x80,
                a: 0x5A,
                ..Z80Registers::default()
            };
            let mut uninterrupted = Z80::new_with_architectural_state(
                initial,
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let m1_id = uninterrupted.begin_instruction().unwrap();
            uninterrupted
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();
            uninterrupted
                .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            uninterrupted
                .complete_m1_tstate(opcode(m1_id, 0xE9))
                .unwrap();

            let t4_snapshot = uninterrupted.snapshot();
            let mut restored = Z80::restore(t4_snapshot).unwrap();
            assert_eq!(restored.snapshot(), t4_snapshot);

            uninterrupted
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();
            restored
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();

            assert_eq!(uninterrupted.snapshot(), restored.snapshot());
            assert_eq!(uninterrupted.registers().pc, target);
            assert_eq!(uninterrupted.registers().hl, target);
            assert_eq!(uninterrupted.registers().r, 0x81);
            assert_eq!(uninterrupted.registers().a, initial.a);
            assert_eq!(uninterrupted.architectural_state().f, initial_flags);
            assert_eq!(
                uninterrupted.next_action(),
                Ok(Z80Action::InstructionBoundary { opcode: 0xE9 })
            );
            assert_eq!(
                Z80::restore(uninterrupted.snapshot()).unwrap().snapshot(),
                uninterrupted.snapshot()
            );
            assert_eq!(uninterrupted.acknowledge_instruction_boundary(), Ok(0xE9));
        }
    }

    #[test]
    fn djnz_decrements_b_preserves_flags_and_uses_documented_m_cycle_timing() {
        for original_b in [0x00_u8, 0x01, 0x02, 0xFF] {
            for (instruction_address, displacement) in
                [(0x1000_u16, 0xFE_u8), (0xFFFE_u16, 0x02_u8)]
            {
                let initial_flags = 0xD7;
                let initial = Z80Registers {
                    pc: instruction_address,
                    r: 0x80,
                    a: 0x5A,
                    bc: (u16::from(original_b) << 8) | 0x34,
                    de: 0x1234,
                    hl: 0xBEEF,
                    sp: 0xD000,
                    ..Z80Registers::default()
                };
                let mut cpu = Z80::new_with_architectural_state(
                    initial,
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );
                let m1_id = cpu.begin_instruction().unwrap();
                let mut elapsed_tstates = 0;
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                elapsed_tstates += 1;
                cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                elapsed_tstates += 1;
                cpu.complete_m1_tstate(opcode(m1_id, 0x10)).unwrap();
                elapsed_tstates += 1;
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                elapsed_tstates += 1;

                assert_eq!(
                    cpu.next_action(),
                    Ok(Z80Action::InternalTState {
                        opcode: 0x10,
                        phase: InternalTStatePhase::T5,
                    })
                );
                let pre_read = cpu.snapshot();
                assert_eq!(Z80::restore(pre_read).unwrap().snapshot(), pre_read);
                cpu = Z80::restore(pre_read).unwrap();
                let mut malformed_pre_read = pre_read;
                if let Z80ExecutionSnapshot::DjnzPreRead(mut state) = malformed_pre_read.execution {
                    state.decremented_b ^= 1;
                    malformed_pre_read.execution = Z80ExecutionSnapshot::DjnzPreRead(state);
                } else {
                    panic!("expected DJNZ pre-read snapshot");
                }
                assert_eq!(
                    Z80::restore(malformed_pre_read),
                    Err(Z80Error::InvalidSnapshot)
                );

                cpu.complete_internal_tstate(Z80TStateInput::default())
                    .unwrap();
                elapsed_tstates += 1;
                let decremented_b = original_b.wrapping_sub(1);
                assert_eq!(cpu.registers().bc >> 8, u16::from(original_b));
                let operand_id = match cpu.next_action().unwrap() {
                    Z80Action::MemoryRead(pins) => {
                        assert_eq!(pins.address, instruction_address.wrapping_add(1));
                        pins.transaction_id
                    }
                    other => panic!("expected DJNZ displacement read, got {other:?}"),
                };
                let pending_operand = cpu.snapshot();
                assert_eq!(
                    Z80::restore(pending_operand).unwrap().snapshot(),
                    pending_operand
                );
                cpu = Z80::restore(pending_operand).unwrap();
                let mut malformed_operand = pending_operand;
                malformed_operand.registers.bc ^= 0x0100;
                assert_eq!(
                    Z80::restore(malformed_operand),
                    Err(Z80Error::InvalidSnapshot)
                );

                cpu.complete_memory_read_tstate(Z80TStateInput::default())
                    .unwrap();
                elapsed_tstates += 1;
                assert_eq!(cpu.registers().bc >> 8, u16::from(decremented_b));
                assert_eq!(cpu.registers().pc, instruction_address.wrapping_add(2));
                let after_m2_t1 = cpu.snapshot();
                assert_eq!(Z80::restore(after_m2_t1).unwrap().snapshot(), after_m2_t1);
                cpu = Z80::restore(after_m2_t1).unwrap();
                cpu.complete_memory_read_tstate(wait(
                    operand_id,
                    0,
                    WaitBoundary::T2Falling,
                    false,
                ))
                .unwrap();
                elapsed_tstates += 1;
                cpu.complete_memory_read_tstate(memory(operand_id, displacement))
                    .unwrap();
                elapsed_tstates += 1;

                let sequential_pc = instruction_address.wrapping_add(2);
                let expected_target =
                    sequential_pc.wrapping_add((displacement as i8) as i16 as u16);
                let taken = decremented_b != 0;
                if taken {
                    for phase in [
                        InternalTStatePhase::T9,
                        InternalTStatePhase::T10,
                        InternalTStatePhase::T11,
                        InternalTStatePhase::T12,
                        InternalTStatePhase::T13,
                    ] {
                        let snapshot = cpu.snapshot();
                        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                        cpu = Z80::restore(snapshot).unwrap();
                        assert_eq!(
                            cpu.next_action(),
                            Ok(Z80Action::InternalTState {
                                opcode: 0x10,
                                phase,
                            })
                        );
                        if phase == InternalTStatePhase::T9 {
                            let mut malformed_taken = snapshot;
                            if let Z80ExecutionSnapshot::DjnzTaken(mut state) =
                                malformed_taken.execution
                            {
                                state.target_pc ^= 1;
                                malformed_taken.execution = Z80ExecutionSnapshot::DjnzTaken(state);
                            } else {
                                panic!("expected DJNZ taken snapshot");
                            }
                            assert_eq!(
                                Z80::restore(malformed_taken),
                                Err(Z80Error::InvalidSnapshot)
                            );
                        }
                        cpu.complete_internal_tstate(Z80TStateInput::default())
                            .unwrap();
                        elapsed_tstates += 1;
                    }
                    assert_eq!(cpu.registers().pc, expected_target);
                    assert_eq!(elapsed_tstates, 13);
                } else {
                    assert_eq!(cpu.registers().pc, sequential_pc);
                    assert_eq!(elapsed_tstates, 8);
                }

                assert_eq!(cpu.registers().bc >> 8, u16::from(decremented_b));
                assert_eq!(cpu.registers().bc as u8, initial.bc as u8);
                assert_eq!(cpu.registers().a, initial.a);
                assert_eq!(cpu.registers().de, initial.de);
                assert_eq!(cpu.registers().hl, initial.hl);
                assert_eq!(cpu.registers().sp, initial.sp);
                assert_eq!(cpu.registers().r, 0x81);
                assert_eq!(cpu.architectural_state().f, initial_flags);
                assert_eq!(
                    cpu.next_action(),
                    Ok(Z80Action::InstructionBoundary { opcode: 0x10 })
                );
                let boundary = cpu.snapshot();
                assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
                assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x10));
            }
        }
    }

    #[test]
    fn djnz_displacement_wait_is_resumable_without_repeating_b_decrement() {
        let initial_flags = 0xA5;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x2000,
                r: 0x80,
                bc: 0x0207,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x10)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        let pre_read = cpu.snapshot();
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        let operand_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected DJNZ displacement read, got {other:?}"),
        };
        assert_eq!(cpu.registers().bc >> 8, 2);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(cpu.registers().bc >> 8, 1);
        assert_eq!(cpu.registers().pc, 0x2002);
        let after_m2_t1 = cpu.snapshot();
        assert_eq!(Z80::restore(after_m2_t1).unwrap().snapshot(), after_m2_t1);
        cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        let waiting = cpu.snapshot();
        assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
        cpu = Z80::restore(waiting).unwrap();
        cpu.complete_memory_read_tstate(wait(operand_id, 1, WaitBoundary::TwFalling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(operand_id, 0xFC))
            .unwrap();
        assert_eq!(cpu.registers().bc >> 8, 1);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0x10,
                phase: InternalTStatePhase::T9,
            })
        );
        let resumed = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(resumed.snapshot(), cpu.snapshot());
        assert_eq!(Z80::restore(pre_read).unwrap().snapshot(), pre_read);
    }

    #[test]
    fn jr_cc_uses_z_and_c_flags_with_taken_and_not_taken_timing_and_restore() {
        let cases = [
            (0x20, 0x00, true),  // JR NZ, Z clear
            (0x20, 0x40, false), // JR NZ, Z set
            (0x28, 0x40, true),  // JR Z, Z set
            (0x28, 0x00, false), // JR Z, Z clear
            (0x30, 0x00, true),  // JR NC, C clear
            (0x30, 0x01, false), // JR NC, C set
            (0x38, 0x01, true),  // JR C, C set
            (0x38, 0x00, false), // JR C, C clear
        ];

        for (opcode_byte, initial_flags, taken) in cases {
            for displacement in [0x02_u8, 0xFE_u8] {
                let instruction_address = 0xFFFE_u16;
                let sequential_pc = instruction_address.wrapping_add(2);
                let expected_target =
                    sequential_pc.wrapping_add((displacement as i8) as i16 as u16);
                let mut cpu = Z80::new_with_architectural_state(
                    Z80Registers {
                        pc: instruction_address,
                        r: 0x80,
                        a: 0x5A,
                        hl: 0xBEEF,
                        ..Z80Registers::default()
                    },
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );

                let m1_id = cpu.begin_instruction().unwrap();
                let mut elapsed_tstates = 0;
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                elapsed_tstates += 1;
                cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                    .unwrap();
                elapsed_tstates += 1;
                cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
                elapsed_tstates += 1;
                cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
                elapsed_tstates += 1;

                let operand_id = match cpu.next_action().unwrap() {
                    Z80Action::MemoryRead(pins) => {
                        assert_eq!(pins.address, instruction_address.wrapping_add(1));
                        pins.transaction_id
                    }
                    other => panic!("expected JR cc displacement read, got {other:?}"),
                };
                let pending_read = cpu.snapshot();
                assert_eq!(Z80::restore(pending_read).unwrap().snapshot(), pending_read);
                cpu.complete_memory_read_tstate(Z80TStateInput::default())
                    .unwrap();
                elapsed_tstates += 1;
                cpu.complete_memory_read_tstate(wait(
                    operand_id,
                    0,
                    WaitBoundary::T2Falling,
                    false,
                ))
                .unwrap();
                elapsed_tstates += 1;
                let mut malformed = cpu.snapshot();
                malformed.architectural_state.f ^= 0x40;
                assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
                cpu.complete_memory_read_tstate(memory(operand_id, displacement))
                    .unwrap();
                elapsed_tstates += 1;

                assert_eq!(cpu.registers().pc, sequential_pc);
                assert_eq!(cpu.architectural_state().f, initial_flags);
                if taken {
                    for phase in [
                        InternalTStatePhase::T8,
                        InternalTStatePhase::T9,
                        InternalTStatePhase::T10,
                        InternalTStatePhase::T11,
                        InternalTStatePhase::T12,
                    ] {
                        let snapshot = cpu.snapshot();
                        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                        assert_eq!(
                            cpu.next_action(),
                            Ok(Z80Action::InternalTState {
                                opcode: opcode_byte,
                                phase,
                            })
                        );
                        cpu.complete_internal_tstate(Z80TStateInput::default())
                            .unwrap();
                        elapsed_tstates += 1;
                    }
                    assert_eq!(cpu.registers().pc, expected_target);
                    assert_eq!(elapsed_tstates, 12);
                } else {
                    assert_eq!(cpu.registers().pc, sequential_pc);
                    assert_eq!(elapsed_tstates, 7);
                }

                assert_eq!(cpu.registers().r, 0x81);
                assert_eq!(cpu.registers().a, 0x5A);
                assert_eq!(cpu.registers().hl, 0xBEEF);
                assert_eq!(cpu.architectural_state().f, initial_flags);
                assert_eq!(
                    cpu.next_action(),
                    Ok(Z80Action::InstructionBoundary {
                        opcode: opcode_byte,
                    })
                );
                let boundary = cpu.snapshot();
                assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
                assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
            }
        }
    }

    #[test]
    fn jr_e_signed_displacement_uses_five_internal_tstates_and_wraps_pc() {
        let cases = [
            (0x1000, 0x03_u8, 0x1005), // +3 from the PC after the displacement.
            (0x1000, 0xFE_u8, 0x1000), // -2 returns to the opcode.
            (0x1000, 0x7F_u8, 0x1081), // maximum positive displacement.
            (0x1000, 0x80_u8, 0x0F82), // minimum negative displacement.
            (0xFFFE, 0xFE_u8, 0xFFFE), // operand fetch and target wrap at 16 bits.
            (0xFFFD, 0x02_u8, 0x0001), // positive target wraps after the operand fetch.
        ];

        for (instruction_address, displacement, expected_target) in cases {
            let initial_flags = 0xD7;
            let initial = Z80Registers {
                pc: instruction_address,
                r: 0x80,
                a: 0x5A,
                hl: 0xBEEF,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new_with_architectural_state(
                initial,
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, 0x18)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let Z80Action::MemoryRead(operand_t1) = cpu.next_action().unwrap() else {
                panic!("expected JR e displacement read");
            };
            assert_eq!(operand_t1.address, instruction_address.wrapping_add(1));
            let operand_id = operand_t1.transaction_id;
            assert_eq!(operand_id, m1_id + 1);
            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_memory_read_tstate(memory(operand_id, displacement))
                .unwrap();

            let sequential_pc = instruction_address.wrapping_add(2);
            assert_eq!(cpu.registers().pc, sequential_pc);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InternalTState {
                    opcode: 0x18,
                    phase: InternalTStatePhase::T8
                })
            );

            let mut internal_tstates = 0;
            for phase in [
                InternalTStatePhase::T8,
                InternalTStatePhase::T9,
                InternalTStatePhase::T10,
                InternalTStatePhase::T11,
                InternalTStatePhase::T12,
            ] {
                let snapshot = cpu.snapshot();
                assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                if phase == InternalTStatePhase::T8 {
                    let mutations: [fn(&mut RelativeJumpSnapshot); 6] = [
                        |state| state.target_pc ^= 1,
                        |state| state.opcode = 0x20,
                        |state| state.displacement ^= 1,
                        |state| state.previous_flags ^= 1,
                        |state| state.refresh_after_m1 ^= 1,
                        |state| state.phase = InternalTStatePhase::T5,
                    ];
                    for mutate in mutations {
                        let mut invalid = snapshot;
                        let Z80ExecutionSnapshot::RelativeJump(ref mut state) = invalid.execution
                        else {
                            panic!("expected relative-jump snapshot");
                        };
                        mutate(state);
                        assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
                    }
                }

                assert_eq!(
                    cpu.next_action(),
                    Ok(Z80Action::InternalTState {
                        opcode: 0x18,
                        phase
                    })
                );
                cpu.complete_internal_tstate(Z80TStateInput::default())
                    .unwrap();
                internal_tstates += 1;
            }

            assert_eq!(internal_tstates, 5);
            assert_eq!(cpu.registers().pc, expected_target);
            assert_eq!(cpu.registers().r, 0x81);
            assert_eq!(cpu.registers().a, initial.a);
            assert_eq!(cpu.registers().hl, initial.hl);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary { opcode: 0x18 })
            );
            let boundary = cpu.snapshot();
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x18));
        }
    }

    #[test]
    fn jr_e_operand_wait_and_snapshot_restore_preserve_relative_continuation() {
        let initial_flags = 0xA5;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x2200,
                r: 0x80,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x18)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let operand_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected JR e operand read, got {other:?}"),
        };
        let operand_t1 = cpu.snapshot();
        assert_eq!(Z80::restore(operand_t1).unwrap().snapshot(), operand_t1);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        let operand_t2 = cpu.snapshot();
        assert_eq!(Z80::restore(operand_t2).unwrap().snapshot(), operand_t2);
        cpu.complete_memory_read_tstate(wait(operand_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        let waiting = cpu.snapshot();
        assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);

        cpu.complete_memory_read_tstate(wait(operand_id, 1, WaitBoundary::TwFalling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(operand_id, 0x03))
            .unwrap();
        let internal = cpu.snapshot();
        let mut resumed = Z80::restore(internal).unwrap();
        assert_eq!(resumed.snapshot(), internal);

        for _ in 0..5 {
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            resumed
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            assert_eq!(resumed.snapshot(), cpu.snapshot());
        }

        assert_eq!(cpu.registers().pc, 0x2205);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0x18 })
        );
    }

    #[test]
    fn jp_cc_nn_waits_and_snapshot_restore_preserve_both_operand_reads() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x2400,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0xC2)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected JP nn low read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        let low_wait_snapshot = cpu.snapshot();
        let mut restored = Z80::restore(low_wait_snapshot).unwrap();
        assert_eq!(restored.snapshot(), cpu.snapshot());
        let low_release = wait(low_id, 1, WaitBoundary::TwFalling, false);
        cpu.complete_memory_read_tstate(low_release).unwrap();
        restored.complete_memory_read_tstate(low_release).unwrap();
        let low_sample = memory(low_id, 0x78);
        cpu.complete_memory_read_tstate(low_sample).unwrap();
        restored.complete_memory_read_tstate(low_sample).unwrap();

        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected JP nn high read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        let high_wait_snapshot = cpu.snapshot();
        restored = Z80::restore(high_wait_snapshot).unwrap();
        assert_eq!(restored.snapshot(), cpu.snapshot());
        let high_release = wait(high_id, 1, WaitBoundary::TwFalling, false);
        cpu.complete_memory_read_tstate(high_release).unwrap();
        restored.complete_memory_read_tstate(high_release).unwrap();
        let high_sample = memory(high_id, 0x56);
        cpu.complete_memory_read_tstate(high_sample).unwrap();
        restored.complete_memory_read_tstate(high_sample).unwrap();

        assert_eq!(cpu.snapshot(), restored.snapshot());
        assert_eq!(cpu.registers().pc, 0x5678);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0xC2 })
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC2));
    }

    #[test]
    fn jp_nn_operand_fetch_wraps_from_ffff_to_0000() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0xFFFE,
            ..Z80Registers::default()
        });
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0xC3)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0xFFFF);
                pins.transaction_id
            }
            other => panic!("expected JP nn low read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(low_id, 0xCD))
            .unwrap();

        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0x0000);
                pins.transaction_id
            }
            other => panic!("expected JP nn high read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(high_id, 0xAB))
            .unwrap();

        assert_eq!(cpu.registers().pc, 0xABCD);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC3));
    }

    #[test]
    fn ld_register_pair_immediate_reads_little_endian_bytes_and_restores() {
        for (opcode_byte, expected_bc, expected_de, expected_hl) in [
            (0x01, 0x1234, 0xCCDD, 0xEEFF),
            (0x11, 0xAABB, 0x1234, 0xEEFF),
            (0x21, 0xAABB, 0xCCDD, 0x1234),
        ] {
            let initial = Z80Registers {
                pc: 0x2300,
                a: 0x55,
                bc: 0xAABB,
                de: 0xCCDD,
                hl: 0xEEFF,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new(initial);
            let mut tstates = 0;

            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;

            let Z80Action::MemoryRead(low_t1) = cpu.next_action().unwrap() else {
                panic!("expected low immediate byte read T1");
            };
            assert_eq!(low_t1.address, 0x2301);
            assert_eq!(low_t1.transaction_id, m1_id + 1);
            let low_id = low_t1.transaction_id;
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);

            let mut invalid_low = low_snapshot;
            invalid_low.registers.pc = invalid_low.registers.pc.wrapping_add(1);
            assert_eq!(Z80::restore(invalid_low), Err(Z80Error::InvalidSnapshot));

            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            tstates += 1;
            cpu.complete_memory_read_tstate(wait(low_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            tstates += 1;
            cpu.complete_memory_read_tstate(memory(low_id, 0x34))
                .unwrap();
            tstates += 1;

            let Z80Action::MemoryRead(high_t1) = cpu.next_action().unwrap() else {
                panic!("expected high immediate byte read T1");
            };
            assert_eq!(high_t1.address, 0x2302);
            assert_eq!(high_t1.transaction_id, low_id + 1);
            let high_id = high_t1.transaction_id;
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );

            let mut invalid_high = high_snapshot;
            invalid_high.registers.pc = invalid_high.registers.pc.wrapping_add(1);
            assert_eq!(Z80::restore(invalid_high), Err(Z80Error::InvalidSnapshot));

            let mut restored = Z80::restore(high_snapshot).unwrap();
            restored
                .complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            tstates += 1;
            restored
                .complete_memory_read_tstate(wait(high_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            tstates += 1;
            restored
                .complete_memory_read_tstate(memory(high_id, 0x12))
                .unwrap();
            tstates += 1;

            assert_eq!(tstates, 10);
            assert_eq!(restored.registers().pc, 0x2303);
            assert_eq!(restored.registers().a, initial.a);
            assert_eq!(restored.registers().bc, expected_bc);
            assert_eq!(restored.registers().de, expected_de);
            assert_eq!(restored.registers().hl, expected_hl);
            assert_eq!(
                restored.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn ld_indirect_hl_register_writes_selected_byte_and_restores() {
        for (opcode_byte, expected_data) in [
            (0x70, 0x22),
            (0x71, 0x33),
            (0x72, 0x44),
            (0x73, 0x55),
            (0x74, 0xC3),
            (0x75, 0x45),
        ] {
            let initial = Z80Registers {
                pc: 0x2400,
                a: 0x5A,
                bc: 0x2233,
                de: 0x4455,
                hl: 0xC345,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new(initial);
            let mut tstates = 0;
            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            tstates += 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            tstates += 1;

            let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
                panic!("expected register-to-(HL) write T1");
            };
            assert_eq!(write_t1.address, initial.hl);
            assert_eq!(write_t1.data, expected_data);
            let write_id = write_t1.transaction_id;
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);

            let mut invalid = snapshot;
            match opcode_byte {
                0x70 => invalid.registers.bc ^= 0x0100,
                0x71 => invalid.registers.bc ^= 0x0001,
                0x72 => invalid.registers.de ^= 0x0100,
                0x73 => invalid.registers.de ^= 0x0001,
                0x74 => invalid.registers.hl ^= 0x0100,
                0x75 => invalid.registers.hl ^= 0x0001,
                _ => unreachable!(),
            }
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

            let mut restored = Z80::restore(snapshot).unwrap();
            restored
                .complete_memory_write_tstate(Z80TStateInput::default())
                .unwrap();
            tstates += 1;
            restored
                .complete_memory_write_tstate(write_wait(
                    write_id,
                    initial.hl,
                    expected_data,
                    0,
                    false,
                ))
                .unwrap();
            tstates += 1;
            let Z80Action::MemoryWrite(write_t3) = restored.next_action().unwrap() else {
                panic!("expected register-to-(HL) write T3");
            };
            assert!(write_t3.commit_boundary);
            let key = restored.transaction_key(write_id);
            let mut ledger = PendingBusTransaction::new(
                TransactionDescriptor::memory_write(key, initial.hl, expected_data).unwrap(),
            )
            .unwrap();
            ledger.begin().unwrap();
            let receipt = ledger
                .commit_with(
                    key,
                    0,
                    BusBoundary::MemoryWriteWrDeassert,
                    (u64::from(initial.hl) << 8) | u64::from(expected_data),
                    || Ok::<(), ()>(()),
                )
                .unwrap();
            restored
                .complete_memory_write_tstate(Z80TStateInput {
                    memory_commit: Some(receipt),
                    ..Z80TStateInput::default()
                })
                .unwrap();
            tstates += 1;

            assert_eq!(tstates, 7);
            assert_eq!(restored.registers().pc, 0x2401);
            assert_eq!(restored.registers().bc, initial.bc);
            assert_eq!(restored.registers().de, initial.de);
            assert_eq!(restored.registers().hl, initial.hl);
            assert_eq!(
                restored.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn ld_register_from_hl_indirect_samples_memory_and_restores() {
        for (opcode_byte, expected_a, expected_bc, expected_de, expected_hl) in [
            (0x46, 0x5A, 0xA933, 0x4455, 0xC345),
            (0x4E, 0x5A, 0x22A9, 0x4455, 0xC345),
            (0x56, 0x5A, 0x2233, 0xA955, 0xC345),
            (0x5E, 0x5A, 0x2233, 0x44A9, 0xC345),
            (0x66, 0x5A, 0x2233, 0x4455, 0xA945),
            (0x6E, 0x5A, 0x2233, 0x4455, 0xC3A9),
        ] {
            let initial = Z80Registers {
                pc: 0x2500,
                a: 0x5A,
                bc: 0x2233,
                de: 0x4455,
                hl: 0xC345,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new(initial);
            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
                panic!("expected HL-indirect memory read T1");
            };
            assert_eq!(read_t1.address, initial.hl);
            assert_eq!(read_t1.transaction_id, m1_id + 1);
            let read_id = read_t1.transaction_id;
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);

            let mut invalid = snapshot;
            invalid.registers.hl = invalid.registers.hl.wrapping_add(1);
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

            let mut restored = Z80::restore(snapshot).unwrap();
            restored
                .complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            restored
                .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            restored
                .complete_memory_read_tstate(memory(read_id, 0xA9))
                .unwrap();

            assert_eq!(restored.registers().pc, 0x2501);
            assert_eq!(restored.registers().a, expected_a);
            assert_eq!(restored.registers().bc, expected_bc);
            assert_eq!(restored.registers().de, expected_de);
            assert_eq!(restored.registers().hl, expected_hl);
            assert_eq!(
                restored.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(restored.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn register_alu_families_update_accumulator_and_documented_flags() {
        let cases: [(u8, u8, u8, u8, u8, u8); 8] = [
            (0x80, 0x7F, 0x01, 0x28, 0x80, 0xBC),
            (0x88, 0x7F, 0x00, 0x29, 0x80, 0xBC),
            (0x90, 0x80, 0x01, 0x28, 0x7F, 0x3E),
            (0x98, 0x00, 0x00, 0x29, 0xFF, 0xBB),
            (0xA0, 0xF0, 0x0F, 0x28, 0x00, 0x7C),
            (0xA8, 0x0F, 0x03, 0x28, 0x0C, 0x2C),
            (0xB0, 0x01, 0x02, 0x28, 0x03, 0x2C),
            (0xB8, 0x10, 0x20, 0x28, 0x10, 0xAB),
        ];

        for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    a: accumulator,
                    bc: u16::from(operand) << 8,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            execute_single_m1_register_instruction(&mut cpu, opcode_byte);
            assert_eq!(cpu.registers().a, expected_a, "opcode {opcode_byte:02X}");
            assert_eq!(
                cpu.architectural_state().f,
                expected_f,
                "opcode {opcode_byte:02X}"
            );
        }
    }

    #[test]
    fn inc_dec_register_families_preserve_carry_and_unused_flag_bits() {
        let mut increment_cpu = Z80::new_with_architectural_state(
            Z80Registers {
                bc: 0x7F00,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut increment_cpu, 0x04);
        assert_eq!(increment_cpu.registers().bc >> 8, 0x80);
        assert_eq!(increment_cpu.architectural_state().f, 0xBD);

        let mut decrement_cpu = Z80::new_with_architectural_state(
            Z80Registers {
                bc: 0x8000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut decrement_cpu, 0x05);
        assert_eq!(decrement_cpu.registers().bc >> 8, 0x7F);
        assert_eq!(decrement_cpu.architectural_state().f, 0x3F);
    }

    #[test]
    fn add_hl_register_pairs_take_eleven_tstates_update_flags_and_resume_snapshots() {
        let cases = [
            (
                0x09,
                super::Z80RegisterPair::BC,
                0x0FFF,
                0x0001,
                0x1000,
                0xFF,
                0xFC,
            ),
            (
                0x19,
                super::Z80RegisterPair::DE,
                0xFFFF,
                0x0001,
                0x0000,
                0xFF,
                0xFD,
            ),
            (
                0x29,
                super::Z80RegisterPair::HL,
                0x8000,
                0x8000,
                0x0000,
                0xFF,
                0xED,
            ),
            (
                0x39,
                super::Z80RegisterPair::SP,
                0x1234,
                0x0100,
                0x1334,
                0x13,
                0x00,
            ),
        ];

        for (
            opcode_byte,
            source_pair,
            original_hl,
            source_value,
            expected_hl,
            initial_flags,
            expected_flags,
        ) in cases
        {
            let mut registers = Z80Registers {
                pc: 0x2100,
                hl: original_hl,
                ..Z80Registers::default()
            };
            if source_pair != super::Z80RegisterPair::HL {
                registers.write_register_pair(source_pair, source_value);
            }
            let mut uninterrupted = Z80::new_with_architectural_state(
                registers,
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let m1_id = uninterrupted.begin_instruction().unwrap();
            let mut t_states = 0;
            uninterrupted
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;
            uninterrupted
                .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            t_states += 1;
            uninterrupted
                .complete_m1_tstate(opcode(m1_id, opcode_byte))
                .unwrap();
            t_states += 1;
            uninterrupted
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;

            assert_eq!(uninterrupted.registers().hl, original_hl);
            assert_eq!(uninterrupted.architectural_state().f, initial_flags);
            let phases = [
                super::InternalTStatePhase::T5,
                super::InternalTStatePhase::T6,
                super::InternalTStatePhase::T7,
                super::InternalTStatePhase::T8,
                super::InternalTStatePhase::T9,
                super::InternalTStatePhase::T10,
                super::InternalTStatePhase::T11,
            ];
            for (index, phase) in phases.into_iter().enumerate() {
                assert_eq!(
                    uninterrupted.next_action().unwrap(),
                    Z80Action::InternalTState {
                        opcode: opcode_byte,
                        phase,
                    }
                );
                let snapshot = uninterrupted.snapshot();
                let mut resumed = Z80::restore(snapshot).unwrap();
                assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
                if index == 0 {
                    let mut invalid = snapshot;
                    let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid.execution
                    else {
                        panic!("expected ADD HL internal snapshot");
                    };
                    state.result ^= 1;
                    assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));
                    let mut invalid_source = snapshot;
                    let Z80ExecutionSnapshot::InternalTState(ref mut state) =
                        invalid_source.execution
                    else {
                        panic!("expected ADD HL internal snapshot");
                    };
                    state.source_value = Some(state.source_value.unwrap() ^ 1);
                    assert_eq!(Z80::restore(invalid_source), Err(Z80Error::InvalidSnapshot));
                    let before_invalid = uninterrupted.snapshot();
                    assert_eq!(
                        uninterrupted.complete_internal_tstate(memory(2, 0xAA)),
                        Err(Z80Error::UnexpectedInput)
                    );
                    assert_eq!(uninterrupted.snapshot(), before_invalid);
                }
                uninterrupted
                    .complete_internal_tstate(Z80TStateInput::default())
                    .unwrap();
                resumed
                    .complete_internal_tstate(Z80TStateInput::default())
                    .unwrap();
                t_states += 1;
                assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
            }

            assert_eq!(t_states, 11, "opcode {opcode_byte:02X}");
            assert_eq!(uninterrupted.registers().hl, expected_hl);
            assert_eq!(uninterrupted.architectural_state().f, expected_flags);
            assert_eq!(uninterrupted.registers().pc, 0x2101);
            assert_eq!(uninterrupted.registers().r, 1);
            assert_eq!(
                uninterrupted.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(
                uninterrupted.acknowledge_instruction_boundary(),
                Ok(opcode_byte)
            );
        }
    }

    #[test]
    fn inc_dec_register_pairs_take_six_tstates_preserve_flags_and_resume_snapshots() {
        let cases = [
            (0x03, super::Z80RegisterPair::BC, 0xFFFF, 0x0000),
            (0x13, super::Z80RegisterPair::DE, 0x00FF, 0x0100),
            (0x23, super::Z80RegisterPair::HL, 0x8000, 0x8001),
            (0x33, super::Z80RegisterPair::SP, 0x1234, 0x1235),
            (0x0B, super::Z80RegisterPair::BC, 0x0000, 0xFFFF),
            (0x1B, super::Z80RegisterPair::DE, 0x0100, 0x00FF),
            (0x2B, super::Z80RegisterPair::HL, 0x0001, 0x0000),
            (0x3B, super::Z80RegisterPair::SP, 0x0000, 0xFFFF),
        ];

        for (opcode_byte, pair, original, expected) in cases {
            let mut registers = Z80Registers {
                pc: 0x2000,
                ..Z80Registers::default()
            };
            registers.write_register_pair(pair, original);
            let mut uninterrupted = Z80::new_with_architectural_state(
                registers,
                Z80ArchitecturalState {
                    f: 0xD7,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let m1_id = uninterrupted.begin_instruction().unwrap();
            let mut t_states = 0;
            uninterrupted
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;
            uninterrupted
                .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            t_states += 1;
            uninterrupted
                .complete_m1_tstate(opcode(m1_id, opcode_byte))
                .unwrap();
            t_states += 1;
            uninterrupted
                .complete_m1_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;

            assert_eq!(uninterrupted.registers().read_register_pair(pair), original);
            assert_eq!(uninterrupted.architectural_state().f, 0xD7);
            assert_eq!(
                uninterrupted.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase: super::InternalTStatePhase::T5,
                }
            );

            let t5_snapshot = uninterrupted.snapshot();
            let mut resumed = Z80::restore(t5_snapshot).unwrap();
            assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
            let mut invalid = t5_snapshot;
            let Z80ExecutionSnapshot::InternalTState(ref mut state) = invalid.execution else {
                panic!("expected internal T5 snapshot");
            };
            state.result ^= 1;
            assert_eq!(Z80::restore(invalid), Err(Z80Error::InvalidSnapshot));

            uninterrupted
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;
            resumed
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
            assert_eq!(
                resumed.next_action().unwrap(),
                Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase: super::InternalTStatePhase::T6,
                }
            );
            let t6_snapshot = uninterrupted.snapshot();
            resumed = Z80::restore(t6_snapshot).unwrap();
            assert_eq!(resumed.next_action(), uninterrupted.next_action());

            let before_invalid = uninterrupted.snapshot();
            let bad_input = memory(2, 0xAA);
            assert_eq!(
                uninterrupted.complete_internal_tstate(bad_input),
                Err(Z80Error::UnexpectedInput)
            );
            assert_eq!(uninterrupted.snapshot(), before_invalid);

            uninterrupted
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            resumed
                .complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;

            assert_eq!(t_states, 6, "opcode {opcode_byte:02X}");
            assert_eq!(uninterrupted.registers().read_register_pair(pair), expected);
            assert_eq!(uninterrupted.architectural_state().f, 0xD7);
            assert_eq!(uninterrupted.registers().pc, 0x2001);
            assert_eq!(uninterrupted.registers().r, 1);
            assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
            assert_eq!(
                uninterrupted.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(
                uninterrupted.acknowledge_instruction_boundary(),
                Ok(opcode_byte)
            );
        }
    }

    #[test]
    fn register_alu_opcode_matrix_accepts_only_register_sources() {
        for base in [0x80, 0x88, 0x90, 0x98, 0xA0, 0xA8, 0xB0, 0xB8] {
            for source in [0_u8, 1, 2, 3, 4, 5, 7] {
                let mut cpu = Z80::new(Z80Registers {
                    a: 0x31,
                    bc: 0x4253,
                    de: 0x6475,
                    hl: 0x8697,
                    ..Z80Registers::default()
                });
                execute_single_m1_register_instruction(&mut cpu, base | source);
            }
        }

        for base in [0x04, 0x05] {
            for register in [0_u8, 1, 2, 3, 4, 5, 7] {
                let mut cpu = Z80::new(Z80Registers {
                    bc: 0x4253,
                    de: 0x6475,
                    hl: 0x8697,
                    ..Z80Registers::default()
                });
                execute_single_m1_register_instruction(&mut cpu, base | (register << 3));
            }
        }
    }

    #[test]
    fn indirect_hl_alu_families_execute_with_documented_flags_and_seven_tstates() {
        let cases: [(u8, u8, u8, u8, u8, u8); 8] = [
            (0x86, 0x7F, 0x01, 0x28, 0x80, 0xBC),
            (0x8E, 0x7F, 0x00, 0x29, 0x80, 0xBC),
            (0x96, 0x80, 0x01, 0x28, 0x7F, 0x3E),
            (0x9E, 0x00, 0x00, 0x29, 0xFF, 0xBB),
            (0xA6, 0xF0, 0x0F, 0x28, 0x00, 0x7C),
            (0xAE, 0x0F, 0x03, 0x28, 0x0C, 0x2C),
            (0xB6, 0x01, 0x02, 0x28, 0x03, 0x2C),
            (0xBE, 0x10, 0x20, 0x28, 0x10, 0xAB),
        ];

        for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    a: accumulator,
                    hl: 0x4567,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            execute_single_m1_alu_hl_instruction(&mut cpu, opcode_byte, operand);
            assert_eq!(cpu.registers().a, expected_a, "opcode {opcode_byte:02X}");
            assert_eq!(
                cpu.architectural_state().f,
                expected_f,
                "opcode {opcode_byte:02X}"
            );
        }
    }

    #[test]
    fn indirect_hl_alu_wait_snapshot_restore_has_identical_continuation() {
        let mut uninterrupted = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0x7F,
                hl: 0x4567,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = uninterrupted.begin_instruction().unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(opcode(m1_id, 0x8E))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();

        let Z80Action::MemoryRead(read_t1) = uninterrupted.next_action().unwrap() else {
            panic!("expected ALU (HL) operand read");
        };
        assert_eq!(
            (read_t1.phase, read_t1.address),
            (MemoryReadPhase::T1, 0x4567)
        );
        let read_id = read_t1.transaction_id;
        uninterrupted
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();

        let snapshot = uninterrupted.snapshot();
        let mut invalid_address_snapshot = snapshot;
        invalid_address_snapshot.registers.hl = 0x4568;
        assert_eq!(
            Z80::restore(invalid_address_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let mut invalid_purpose_snapshot = snapshot;
        let Z80ExecutionSnapshot::MemoryRead(read_state) = &mut invalid_purpose_snapshot.execution
        else {
            panic!("expected ALU (HL) memory-read snapshot");
        };
        read_state.purpose = super::MemoryReadPurpose::Alu8IndirectHl { opcode: 0x00 };
        assert_eq!(
            Z80::restore(invalid_purpose_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let mut restored = Z80::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.next_action(), uninterrupted.next_action());

        let release_wait = wait(read_id, 1, WaitBoundary::TwFalling, false);
        uninterrupted
            .complete_memory_read_tstate(release_wait)
            .unwrap();
        restored.complete_memory_read_tstate(release_wait).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.next_action(), uninterrupted.next_action());

        let operand_sample = memory(read_id, 0x00);
        uninterrupted
            .complete_memory_read_tstate(operand_sample)
            .unwrap();
        restored
            .complete_memory_read_tstate(operand_sample)
            .unwrap();

        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.registers().a, 0x80);
        assert_eq!(restored.architectural_state().f, 0xBC);
        assert_eq!(restored.registers().pc, 1);
        assert_eq!(restored.registers().r, 1);
        assert_eq!(
            restored.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0x8E })
        );
    }

    #[test]
    fn immediate_alu_families_execute_with_documented_flags_and_seven_tstates() {
        let cases: [(u8, u8, u8, u8, u8, u8); 8] = [
            (0xC6, 0x7F, 0x01, 0x28, 0x80, 0xBC),
            (0xCE, 0x7F, 0x00, 0x29, 0x80, 0xBC),
            (0xD6, 0x80, 0x01, 0x28, 0x7F, 0x3E),
            (0xDE, 0x00, 0x00, 0x29, 0xFF, 0xBB),
            (0xE6, 0xF0, 0x0F, 0x28, 0x00, 0x7C),
            (0xEE, 0x0F, 0x03, 0x28, 0x0C, 0x2C),
            (0xF6, 0x01, 0x02, 0x28, 0x03, 0x2C),
            (0xFE, 0x10, 0x20, 0x28, 0x10, 0xAB),
        ];

        for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    a: accumulator,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            execute_single_m1_immediate_alu_instruction(&mut cpu, opcode_byte, operand);
            assert_eq!(cpu.registers().a, expected_a, "opcode {opcode_byte:02X}");
            assert_eq!(
                cpu.architectural_state().f,
                expected_f,
                "opcode {opcode_byte:02X}"
            );
        }
    }

    #[test]
    fn immediate_alu_wait_snapshot_restore_has_identical_continuation() {
        let mut uninterrupted = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0x7F,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = uninterrupted.begin_instruction().unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(opcode(m1_id, 0xCE))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();

        let Z80Action::MemoryRead(read_t1) = uninterrupted.next_action().unwrap() else {
            panic!("expected immediate ADC operand read");
        };
        let read_id = read_t1.transaction_id;
        uninterrupted
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();

        let snapshot = uninterrupted.snapshot();
        let mut invalid_snapshot = snapshot;
        invalid_snapshot.registers.pc = invalid_snapshot.registers.pc.wrapping_add(1);
        assert_eq!(
            Z80::restore(invalid_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let mut invalid_purpose_snapshot = snapshot;
        let Z80ExecutionSnapshot::MemoryRead(read_state) = &mut invalid_purpose_snapshot.execution
        else {
            panic!("expected immediate ALU memory-read snapshot");
        };
        read_state.purpose = super::MemoryReadPurpose::Alu8Immediate { opcode: 0x00 };
        assert_eq!(
            Z80::restore(invalid_purpose_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );

        let mut restored = Z80::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.next_action(), uninterrupted.next_action());

        let release_wait = wait(read_id, 1, WaitBoundary::TwFalling, false);
        uninterrupted
            .complete_memory_read_tstate(release_wait)
            .unwrap();
        restored.complete_memory_read_tstate(release_wait).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.next_action(), uninterrupted.next_action());

        let operand_sample = memory(read_id, 0x00);
        uninterrupted
            .complete_memory_read_tstate(operand_sample)
            .unwrap();
        restored
            .complete_memory_read_tstate(operand_sample)
            .unwrap();

        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.registers().a, 0x80);
        assert_eq!(restored.architectural_state().f, 0xBC);
        assert_eq!(restored.registers().pc, 2);
        assert_eq!(restored.registers().r, 1);
        assert_eq!(
            restored.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0xCE })
        );
    }

    #[test]
    fn register_alu_snapshot_at_m1_t4_restores_identical_result() {
        let mut uninterrupted = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0x7F,
                bc: 0x0000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let id = uninterrupted.begin_instruction().unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        uninterrupted.complete_m1_tstate(opcode(id, 0x88)).unwrap();

        let mut restored = Z80::restore(uninterrupted.snapshot()).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());

        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();

        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.registers().a, 0x80);
        assert_eq!(restored.architectural_state().f, 0xBC);
        assert_eq!(
            restored.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0x88 })
        );

        let mut boundary_restored = Z80::restore(restored.snapshot()).unwrap();
        assert_eq!(boundary_restored.snapshot(), restored.snapshot());
        assert_eq!(
            boundary_restored.acknowledge_instruction_boundary(),
            Ok(0x88)
        );
    }

    fn architectural_state_fixture() -> Z80ArchitecturalState {
        Z80ArchitecturalState {
            f: 0xD7,
            alternate: Z80AlternateRegisters {
                a: 0xA5,
                f: 0xB6,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
            },
            ix: 0x1357,
            iy: 0x2468,
            iff1: true,
            iff2: false,
            interrupt_mode: Z80InterruptMode::Mode2,
            halted: true,
            ei_delay: true,
            interrupt_lines: Z80InterruptLines {
                int_level: true,
                nmi_level: false,
                nmi_edge_pending: true,
            },
            wz: Some(0xBEEF),
            q: Some(0x5A),
            q_previous: Some(0xA5),
        }
    }

    #[test]
    fn architectural_extension_is_preserved_by_versioned_ready_snapshot() {
        let architectural_state = architectural_state_fixture();
        let cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x2345,
                a: 0x67,
                bc: 0x89AB,
                de: 0xCDEF,
                hl: 0x0123,
                sp: 0xFEDC,
                i: 0x42,
                r: 0x81,
            },
            architectural_state,
            0x51,
            0x17,
        );

        let snapshot = cpu.snapshot();
        assert_eq!(snapshot.version, Z80_SNAPSHOT_VERSION);
        assert_eq!(snapshot.architectural_state, architectural_state);

        let restored = Z80::restore(snapshot).unwrap();
        assert_eq!(restored.architectural_state(), architectural_state);
        assert_eq!(restored.snapshot(), snapshot);
    }

    #[test]
    fn architectural_extension_survives_active_m1_snapshot_restore() {
        let architectural_state = architectural_state_fixture();
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x4567,
                i: 0x89,
                r: 0xFE,
                ..Z80Registers::default()
            },
            architectural_state,
            0x61,
            0x19,
        );
        cpu.begin_instruction().unwrap();

        let snapshot = cpu.snapshot();
        assert_eq!(snapshot.architectural_state, architectural_state);
        let restored = Z80::restore(snapshot).unwrap();
        assert_eq!(restored.architectural_state(), architectural_state);
        assert_eq!(restored.snapshot(), snapshot);
    }

    #[test]
    fn architectural_extension_survives_mid_wait_restore_with_identical_continuation() {
        let architectural_state = architectural_state_fixture();
        let mut uninterrupted = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x4567,
                i: 0x12,
                r: 0xFE,
                ..Z80Registers::default()
            },
            architectural_state,
            0,
            0,
        );

        let id = uninterrupted.begin_instruction().unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(id, 1, WaitBoundary::TwFalling, true))
            .unwrap();

        let mut resumed = Z80::restore(uninterrupted.snapshot()).unwrap();
        assert_eq!(resumed.architectural_state(), architectural_state);
        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        assert_eq!(resumed.next_action(), uninterrupted.next_action());

        uninterrupted
            .complete_m1_tstate(wait(id, 2, WaitBoundary::TwFalling, false))
            .unwrap();
        resumed
            .complete_m1_tstate(wait(id, 2, WaitBoundary::TwFalling, false))
            .unwrap();
        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        assert_eq!(resumed.next_action(), uninterrupted.next_action());

        uninterrupted.complete_m1_tstate(opcode(id, 0x00)).unwrap();
        resumed.complete_m1_tstate(opcode(id, 0x00)).unwrap();
        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        assert_eq!(resumed.next_action(), uninterrupted.next_action());

        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        resumed
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();

        assert_eq!(resumed.snapshot(), uninterrupted.snapshot());
        assert_eq!(resumed.registers(), uninterrupted.registers());
        assert_eq!(resumed.architectural_state(), architectural_state);
    }

    #[test]
    fn synthetic_zeroed_keeps_wz_and_q_unknown() {
        let state = Z80ArchitecturalState::synthetic_zeroed();
        assert_eq!(state.wz, None);
        assert_eq!(state.q, None);
        assert_eq!(state.q_previous, None);

        let cpu = Z80::new_with_architectural_state(Z80Registers::default(), state);
        let restored = Z80::restore(cpu.snapshot()).unwrap();
        assert_eq!(restored.architectural_state(), state);
    }

    #[test]
    fn interrupt_line_updates_latch_nmi_edges_without_advancing_execution() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers::default(),
            Z80ArchitecturalState::synthetic_zeroed(),
        );
        cpu.begin_instruction().unwrap();
        let action_before = cpu.next_action().unwrap();
        let snapshot_before = cpu.snapshot();

        cpu.set_interrupt_lines(false, true);
        assert_eq!(
            cpu.architectural_state().interrupt_lines,
            Z80InterruptLines {
                int_level: false,
                nmi_level: true,
                nmi_edge_pending: true,
            }
        );
        assert_eq!(cpu.next_action(), Ok(action_before));
        assert_eq!(cpu.registers(), snapshot_before.registers);
        assert_eq!(cpu.snapshot().execution, snapshot_before.execution);
        assert_eq!(
            cpu.snapshot().next_transaction_id,
            snapshot_before.next_transaction_id
        );
        assert_eq!(
            cpu.architectural_state().iff1,
            snapshot_before.architectural_state.iff1
        );
        assert_eq!(
            cpu.architectural_state().iff2,
            snapshot_before.architectural_state.iff2
        );
        assert_eq!(
            cpu.architectural_state().ei_delay,
            snapshot_before.architectural_state.ei_delay
        );

        // A held NMI level does not retrigger; INT remains level-sensitive.
        cpu.set_interrupt_lines(true, true);
        assert_eq!(
            cpu.architectural_state().interrupt_lines,
            Z80InterruptLines {
                int_level: true,
                nmi_level: true,
                nmi_edge_pending: true,
            }
        );

        // Releasing NMI rearms the edge detector but does not erase the pending latch.
        cpu.set_interrupt_lines(false, false);
        assert_eq!(
            cpu.architectural_state().interrupt_lines,
            Z80InterruptLines {
                int_level: false,
                nmi_level: false,
                nmi_edge_pending: true,
            }
        );
        let snapshot = cpu.snapshot();
        let restored = Z80::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), snapshot);
        assert_eq!(restored.architectural_state(), cpu.architectural_state());

        // After release, a later assertion satisfies the inactive-to-active edge condition.
        // The one-bit hardware latch remains set until a future NMI acceptance consumes it.
        cpu.set_interrupt_lines(false, true);
        assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    }

    #[test]
    fn already_asserted_nmi_level_does_not_synthesize_a_new_edge() {
        let mut state = Z80ArchitecturalState::synthetic_zeroed();
        state.interrupt_lines.nmi_level = true;
        let mut cpu = Z80::new_with_architectural_state(Z80Registers::default(), state);

        cpu.set_interrupt_lines(false, true);

        assert!(cpu.architectural_state().interrupt_lines.nmi_level);
        assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    }

    #[test]
    fn restore_rejects_previous_and_unknown_z80_snapshot_versions() {
        for version in 1..Z80_SNAPSHOT_VERSION {
            let mut snapshot = Z80::new(Z80Registers::default()).snapshot();
            snapshot.version = version;

            assert_eq!(Z80::restore(snapshot), Err(Z80Error::InvalidSnapshot));
        }

        let mut future_snapshot = Z80::new(Z80Registers::default()).snapshot();
        future_snapshot.version = Z80_SNAPSHOT_VERSION + 1;
        assert_eq!(
            Z80::restore(future_snapshot),
            Err(Z80Error::InvalidSnapshot)
        );
    }

    #[test]
    fn indirect_hl_alu_flag_matrix_covers_arithmetic_logic_and_compare_edges() {
        // Expected bytes are explicit test oracles, not computed through apply_accumulator.
        let cases: [(u8, u8, u8, u8, u8, u8); 15] = [
            (0x86, 0xFF, 0x01, 0x28, 0x00, 0x79), // ADD: zero, H and C
            (0x8E, 0x7F, 0x00, 0x29, 0x80, 0xBC), // ADC: signed overflow, carry-in
            (0x8E, 0xFF, 0x00, 0x29, 0x00, 0x79), // ADC: carry-in, half-carry and carry-out
            (0x96, 0x80, 0x01, 0x28, 0x7F, 0x3E), // SUB: half-borrow and signed overflow
            (0x96, 0x10, 0x10, 0x28, 0x00, 0x6A), // SUB: equality / zero
            (0x9E, 0x00, 0x00, 0x29, 0xFF, 0xBB), // SBC: borrow-in and wrapping
            (0x9E, 0x80, 0x7F, 0x29, 0x00, 0x7E), // SBC: half-borrow and signed overflow
            (0xA6, 0xF0, 0x0F, 0x28, 0x00, 0x7C), // AND: zero, H and even parity
            (0xA6, 0x0F, 0x03, 0x28, 0x03, 0x3C), // AND: nonzero, H and even parity
            (0xAE, 0x0F, 0x03, 0x28, 0x0C, 0x2C), // XOR: even parity
            (0xAE, 0x01, 0x00, 0x28, 0x01, 0x28), // XOR: odd parity
            (0xB6, 0x01, 0x02, 0x28, 0x03, 0x2C), // OR: even parity
            (0xB6, 0x01, 0x00, 0x28, 0x01, 0x28), // OR: odd parity
            (0xBE, 0x10, 0x20, 0x28, 0x10, 0xAB), // CP: borrow, A unchanged
            (0xBE, 0x20, 0x20, 0x28, 0x20, 0x6A), // CP: equality, A unchanged
        ];

        for (opcode_byte, accumulator, operand, initial_flags, expected_a, expected_f) in cases {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    a: accumulator,
                    hl: 0xA55A,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            execute_single_m1_alu_hl_instruction(&mut cpu, opcode_byte, operand);
            assert_eq!(
                cpu.registers().a,
                expected_a,
                "A for opcode {opcode_byte:02X}"
            );
            assert_eq!(
                cpu.architectural_state().f,
                expected_f,
                "F for opcode {opcode_byte:02X}"
            );
        }
    }

    #[test]
    fn indirect_hl_alu_preserves_f3_f5_for_all_operations() {
        for opcode_byte in [0x86, 0x8E, 0x96, 0x9E, 0xA6, 0xAE, 0xB6, 0xBE] {
            for undefined_bits in [0x00, 0x08, 0x20, 0x28] {
                let carry_in = matches!(opcode_byte, 0x8E | 0x9E);
                let initial_flags = undefined_bits | u8::from(carry_in);
                let mut cpu = Z80::new_with_architectural_state(
                    Z80Registers {
                        a: 0x55,
                        hl: 0xC123,
                        ..Z80Registers::default()
                    },
                    Z80ArchitecturalState {
                        f: initial_flags,
                        ..Z80ArchitecturalState::synthetic_zeroed()
                    },
                );

                execute_single_m1_alu_hl_instruction(&mut cpu, opcode_byte, 0x0F);
                assert_eq!(
                    cpu.architectural_state().f & 0x28,
                    undefined_bits,
                    "F3/F5 preservation for opcode {opcode_byte:02X}, initial {undefined_bits:02X}"
                );
            }
        }
    }

    #[test]
    fn indirect_hl_alu_wait_can_remain_asserted_for_multiple_tw_samples() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0x7F,
                hl: 0x4567,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(m1_id, 0x8E)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::MemoryRead(read) = cpu.next_action().unwrap() else {
            panic!("expected ALU (HL) memory read");
        };
        let read_id = read.transaction_id;
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        let foreign_key = TransactionKey {
            owner: 9,
            id: read_id,
            generation: 0,
        };
        let foreign_wait = wait_for_key(foreign_key, 0, WaitBoundary::T2Falling, true);
        assert!(matches!(
            cpu.complete_memory_read_tstate(foreign_wait),
            Err(super::Z80Error::InvalidWaitObservation)
        ));
        cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        assert!(
            matches!(cpu.next_action().unwrap(), Z80Action::MemoryRead(pins) if pins.phase == MemoryReadPhase::Wait && pins.transaction_id == read_id)
        );

        cpu.complete_memory_read_tstate(wait(read_id, 1, WaitBoundary::TwFalling, true))
            .unwrap();
        assert_eq!(cpu.registers().a, 0x7F);
        assert_eq!(cpu.architectural_state().f, 0x29);

        cpu.complete_memory_read_tstate(wait(read_id, 2, WaitBoundary::TwFalling, false))
            .unwrap();
        assert_eq!(cpu.registers().a, 0x7F);
        assert_eq!(cpu.architectural_state().f, 0x29);
        assert!(matches!(
            cpu.next_action().unwrap(),
            Z80Action::MemoryRead(pins) if pins.phase == MemoryReadPhase::T3 && pins.transaction_id == read_id
        ));
        cpu.complete_memory_read_tstate(memory(read_id, 0x00))
            .unwrap();
        assert_eq!(cpu.registers().a, 0x80);
        assert_eq!(cpu.architectural_state().f, 0xBC);
    }
    fn memory_write_receipt(transaction_id: u64, address: u16, data: u8) -> Z80TStateInput {
        let transaction_key = key(transaction_id);
        let mut ledger = PendingBusTransaction::new(
            TransactionDescriptor::memory_write(transaction_key, address, data).unwrap(),
        )
        .unwrap();
        ledger.begin().unwrap();
        let receipt = ledger
            .commit_with(
                transaction_key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                (u64::from(address) << 8) | u64::from(data),
                || Ok::<(), ()>(()),
            )
            .unwrap();
        Z80TStateInput {
            memory_commit: Some(receipt),
            ..Z80TStateInput::default()
        }
    }

    fn complete_instruction_m1(cpu: &mut Z80, opcode_byte: u8) {
        let transaction_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(transaction_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(transaction_id, opcode_byte))
            .unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    }

    fn complete_memory_read_cycle(cpu: &mut Z80, transaction_id: u64, data: u8) {
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(transaction_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_memory_read_tstate(memory(transaction_id, data))
            .unwrap();
    }

    fn complete_memory_write_cycle(cpu: &mut Z80, transaction_id: u64, address: u16, data: u8) {
        cpu.complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_write_tstate(write_wait(transaction_id, address, data, 0, false))
            .unwrap();
        cpu.complete_memory_write_tstate(memory_write_receipt(transaction_id, address, data))
            .unwrap();
    }

    #[test]
    fn push_register_pairs_store_high_then_low_and_use_eleven_tstates() {
        let initial_flags = 0xA5;
        let cases = [
            (0xC5, super::Z80StackRegisterPair::BC, 0x1234),
            (0xD5, super::Z80StackRegisterPair::DE, 0x5678),
            (0xE5, super::Z80StackRegisterPair::HL, 0x9ABC),
            (0xF5, super::Z80StackRegisterPair::AF, 0x5AA5),
        ];

        for (opcode_byte, pair, pair_value) in cases {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x4000,
                    r: 0x80,
                    a: 0x5A,
                    bc: 0x1234,
                    de: 0x5678,
                    hl: 0x9ABC,
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            assert_eq!(
                super::read_stack_pair(&cpu.registers(), &cpu.architectural_state(), pair),
                pair_value
            );
            let mut elapsed_tstates = 0;
            complete_instruction_m1(&mut cpu, opcode_byte);
            elapsed_tstates += 4;

            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InternalTState {
                    opcode: opcode_byte,
                    phase: InternalTStatePhase::T5,
                })
            );
            let prewrite = cpu.snapshot();
            assert_eq!(Z80::restore(prewrite).unwrap().snapshot(), prewrite);
            let mut malformed = prewrite;
            let Z80ExecutionSnapshot::PushPreWrite(ref mut state) = malformed.execution else {
                panic!("expected PUSH pre-write continuation");
            };
            state.pair_value ^= 1;
            assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            elapsed_tstates += 1;

            let high_write = match cpu.next_action().unwrap() {
                Z80Action::MemoryWrite(pins) => pins,
                other => panic!("expected PUSH high stack write, got {other:?}"),
            };
            assert_eq!(high_write.address, 0xCFFF);
            assert_eq!(high_write.data, (pair_value >> 8) as u8);
            assert_eq!(cpu.registers().sp, 0xCFFF);
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );
            let mut malformed = high_snapshot;
            let Z80ExecutionSnapshot::MemoryWrite(ref mut state) = malformed.execution else {
                panic!("expected PUSH high write snapshot");
            };
            state.data ^= 1;
            assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
            complete_memory_write_cycle(
                &mut cpu,
                high_write.transaction_id,
                high_write.address,
                high_write.data,
            );
            elapsed_tstates += 3;

            let low_write = match cpu.next_action().unwrap() {
                Z80Action::MemoryWrite(pins) => pins,
                other => panic!("expected PUSH low stack write, got {other:?}"),
            };
            assert_eq!(low_write.address, 0xCFFE);
            assert_eq!(low_write.data, pair_value as u8);
            assert_eq!(cpu.registers().sp, 0xCFFE);
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
            complete_memory_write_cycle(
                &mut cpu,
                low_write.transaction_id,
                low_write.address,
                low_write.data,
            );
            elapsed_tstates += 3;

            assert_eq!(elapsed_tstates, 11);
            assert_eq!(cpu.registers().pc, 0x4001);
            assert_eq!(cpu.registers().sp, 0xCFFE);
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.registers().bc, 0x1234);
            assert_eq!(cpu.registers().de, 0x5678);
            assert_eq!(cpu.registers().hl, 0x9ABC);
            assert_eq!(cpu.registers().r, 0x81);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                })
            );
            let boundary = cpu.snapshot();
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn push_stack_pointer_wraps_at_zero_without_changing_byte_order() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            bc: 0x1234,
            sp: 0x0000,
            ..Z80Registers::default()
        });
        complete_instruction_m1(&mut cpu, 0xC5);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        let high = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected wrapped PUSH high write, got {other:?}"),
        };
        assert_eq!(high.address, 0xFFFF);
        assert_eq!(high.data, 0x12);
        complete_memory_write_cycle(&mut cpu, high.transaction_id, high.address, high.data);
        let low = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected wrapped PUSH low write, got {other:?}"),
        };
        assert_eq!(low.address, 0xFFFE);
        assert_eq!(low.data, 0x34);
        complete_memory_write_cycle(&mut cpu, low.transaction_id, low.address, low.data);
        assert_eq!(cpu.registers().sp, 0xFFFE);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC5));
    }

    #[test]
    fn pop_register_pairs_read_low_then_high_and_use_ten_tstates() {
        let initial_flags = 0x5A;
        let cases = [
            (0xC1, super::Z80StackRegisterPair::BC, 0x34, 0x12),
            (0xD1, super::Z80StackRegisterPair::DE, 0x34, 0x12),
            (0xE1, super::Z80StackRegisterPair::HL, 0x34, 0x12),
            (0xF1, super::Z80StackRegisterPair::AF, 0xA5, 0x5A),
        ];

        for (opcode_byte, pair, low_byte, high_byte) in cases {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x4000,
                    r: 0x80,
                    a: 0xA0,
                    bc: 0x1111,
                    de: 0x2222,
                    hl: 0x3333,
                    sp: 0xFFFF,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let mut elapsed_tstates = 0;
            complete_instruction_m1(&mut cpu, opcode_byte);
            elapsed_tstates += 4;

            let low_read = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => pins,
                other => panic!("expected POP low stack read, got {other:?}"),
            };
            assert_eq!(low_read.address, 0xFFFF);
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
            complete_memory_read_cycle(&mut cpu, low_read.transaction_id, low_byte);
            elapsed_tstates += 3;
            assert_eq!(cpu.registers().sp, 0x0000);

            let high_read = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => pins,
                other => panic!("expected POP high stack read, got {other:?}"),
            };
            assert_eq!(high_read.address, 0x0000);
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );
            let mut mutated_destination = high_snapshot;
            match pair {
                super::Z80StackRegisterPair::BC => mutated_destination.registers.bc ^= 1,
                super::Z80StackRegisterPair::DE => mutated_destination.registers.de ^= 1,
                super::Z80StackRegisterPair::HL => mutated_destination.registers.hl ^= 1,
                super::Z80StackRegisterPair::AF => mutated_destination.registers.a ^= 1,
            }
            assert_eq!(
                Z80::restore(mutated_destination),
                Err(Z80Error::InvalidSnapshot)
            );
            let mut malformed = high_snapshot;
            let Z80ExecutionSnapshot::MemoryRead(ref mut state) = malformed.execution else {
                panic!("expected POP high read snapshot");
            };
            state.address ^= 1;
            assert_eq!(Z80::restore(malformed), Err(Z80Error::InvalidSnapshot));
            complete_memory_read_cycle(&mut cpu, high_read.transaction_id, high_byte);
            elapsed_tstates += 3;

            assert_eq!(elapsed_tstates, 10);
            assert_eq!(cpu.registers().pc, 0x4001);
            assert_eq!(cpu.registers().sp, 0x0001);
            assert_eq!(cpu.registers().r, 0x81);
            let expected_pair = u16::from_be_bytes([high_byte, low_byte]);
            match pair {
                super::Z80StackRegisterPair::BC => {
                    assert_eq!(cpu.registers().bc, expected_pair);
                    assert_eq!(cpu.architectural_state().f, initial_flags);
                }
                super::Z80StackRegisterPair::DE => {
                    assert_eq!(cpu.registers().de, expected_pair);
                    assert_eq!(cpu.architectural_state().f, initial_flags);
                }
                super::Z80StackRegisterPair::HL => {
                    assert_eq!(cpu.registers().hl, expected_pair);
                    assert_eq!(cpu.architectural_state().f, initial_flags);
                }
                super::Z80StackRegisterPair::AF => {
                    assert_eq!(cpu.registers().a, high_byte);
                    assert_eq!(cpu.architectural_state().f, low_byte);
                }
            }
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                })
            );
            let boundary = cpu.snapshot();
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn push_high_write_wait_is_resumable_without_repeating_sp_decrement() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            bc: 0x1234,
            sp: 0xD000,
            ..Z80Registers::default()
        });
        complete_instruction_m1(&mut cpu, 0xC5);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        let write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected PUSH high stack write, got {other:?}"),
        };
        assert_eq!(cpu.registers().sp, 0xCFFF);
        cpu.complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_write_tstate(write_wait(
            write.transaction_id,
            write.address,
            write.data,
            0,
            true,
        ))
        .unwrap();
        let waiting = cpu.snapshot();
        assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
        cpu = Z80::restore(waiting).unwrap();
        assert_eq!(cpu.registers().sp, 0xCFFF);
        cpu.complete_memory_write_tstate(write_wait(
            write.transaction_id,
            write.address,
            write.data,
            1,
            false,
        ))
        .unwrap();
        cpu.complete_memory_write_tstate(memory_write_receipt(
            write.transaction_id,
            write.address,
            write.data,
        ))
        .unwrap();
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::MemoryWrite(pins)) if pins.address == 0xCFFE && pins.data == 0x34
        ));
    }

    #[test]
    fn pop_high_read_wait_is_resumable_without_repeating_sp_increment() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            sp: 0xCFFE,
            ..Z80Registers::default()
        });
        complete_instruction_m1(&mut cpu, 0xC1);
        let low = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected POP low stack read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low.transaction_id, 0x34);
        assert_eq!(cpu.registers().sp, 0xCFFF);
        let high = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins,
            other => panic!("expected POP high stack read, got {other:?}"),
        };
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_read_tstate(wait(
            high.transaction_id,
            0,
            WaitBoundary::T2Falling,
            true,
        ))
        .unwrap();
        let waiting = cpu.snapshot();
        assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
        cpu = Z80::restore(waiting).unwrap();
        assert_eq!(cpu.registers().sp, 0xCFFF);
        cpu.complete_memory_read_tstate(wait(
            high.transaction_id,
            1,
            WaitBoundary::TwFalling,
            false,
        ))
        .unwrap();
        cpu.complete_memory_read_tstate(memory(high.transaction_id, 0x12))
            .unwrap();
        assert_eq!(cpu.registers().sp, 0xD000);
        assert_eq!(cpu.registers().bc, 0x1234);
    }

    #[test]
    fn ret_cc_taken_pops_stack_and_uses_eleven_tstates() {
        // RET Z (0xC8) with Z set -> taken: M1(4) + internal(1) + read low(3) + read high(3) = 11T.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x40, // Z set
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        complete_instruction_m1(&mut cpu, 0xC8);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xC8,
                phase: InternalTStatePhase::T5
            })
        ));
        let snap = cpu.snapshot();
        assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected RET cc low read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x34);
        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected RET cc high read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, high_id, 0x12);
        assert_eq!(cpu.registers().pc, 0x1234);
        assert_eq!(cpu.registers().sp, 0xD002);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC8));
    }

    #[test]
    fn ret_cc_not_taken_uses_five_tstates_and_preserves_sp() {
        // RET Z (0xC8) with Z clear -> not taken: M1(4) + 1 internal T = 5T, SP unchanged.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x00,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        complete_instruction_m1(&mut cpu, 0xC8);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xC8,
                phase: InternalTStatePhase::T5
            })
        ));
        let snap = cpu.snapshot();
        assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.registers().sp, 0xD000);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC8));
    }

    #[test]
    fn call_cc_not_taken_reads_operands_without_pushing() {
        // CALL Z (0xCC) with Z clear -> not taken: M1(4)+read(3)+read(3)=10T, no stack writes, PC=+3.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x00,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        complete_instruction_m1(&mut cpu, 0xCC);
        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL cc low read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x34);
        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL cc high read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, high_id, 0x12);
        // T4 pending -> boundary, no MemoryWrite action.
        let snap = cpu.snapshot();
        assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(cpu.registers().pc, 0x4003);
        assert_eq!(cpu.registers().sp, 0xD000);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCC));
    }

    #[test]
    fn call_cc_taken_pushes_return_and_jumps() {
        // CALL Z (0xCC) with Z set -> taken: 17T like CALL nn, boundary opcode 0xCC.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x40,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        complete_instruction_m1(&mut cpu, 0xCC);
        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL cc low read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x34);
        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL cc high read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, high_id, 0x12);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        let hw = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL cc high write, got {other:?}"),
        };
        assert_eq!((hw.address, hw.data), (0xCFFF, 0x40));
        complete_memory_write_cycle(&mut cpu, hw.transaction_id, hw.address, hw.data);
        let lw = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL cc low write, got {other:?}"),
        };
        assert_eq!((lw.address, lw.data), (0xCFFE, 0x03));
        complete_memory_write_cycle(&mut cpu, lw.transaction_id, lw.address, lw.data);
        assert_eq!(cpu.registers().pc, 0x1234);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCC));
    }

    #[test]
    fn nmi_entry_is_eleven_tstates_and_pushes_current_pc_to_0066() {
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.f = 0xA5;
        architectural_state.iff1 = true;
        architectural_state.iff2 = true;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            architectural_state,
        );

        // The edge is published while an instruction boundary is pending.
        complete_instruction_m1(&mut cpu, 0x00);
        assert_eq!(cpu.registers().pc, 0x4001);
        cpu.set_interrupt_lines(true, true);
        assert_eq!(
            cpu.begin_instruction(),
            Err(Z80Error::InstructionBoundaryPending)
        );
        assert!(cpu.architectural_state().interrupt_lines.nmi_edge_pending);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));

        // NMI takes priority over asserted INT and is accepted at this boundary.
        let nmi_m1_id = cpu.begin_instruction().unwrap();
        assert!(!cpu.architectural_state().iff1);
        assert!(cpu.architectural_state().iff2);
        assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
        let ack_pins = match cpu.next_action().unwrap() {
            Z80Action::M1(pins) => pins,
            other => panic!("expected NMI acknowledge M1, got {other:?}"),
        };
        assert_eq!(ack_pins.transaction_id, nmi_m1_id);
        assert_eq!(ack_pins.address, 0x4001);

        let mut nmi_tstates = 0;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        nmi_tstates += 1;
        cpu.complete_m1_tstate(wait(
            nmi_m1_id,
            0,
            WaitBoundary::T2Falling,
            false,
        ))
        .unwrap();
        nmi_tstates += 1;
        // 0x76 is deliberately sampled: NMI acknowledge ignores the byte.
        cpu.complete_m1_tstate(opcode(nmi_m1_id, 0x76)).unwrap();
        nmi_tstates += 1;
        let m1_snapshot = cpu.snapshot();
        assert!(matches!(
            m1_snapshot.execution,
            Z80ExecutionSnapshot::M1(M1Snapshot {
                purpose: M1Purpose::NmiAcknowledge,
                ..
            })
        ));
        cpu = Z80::restore(m1_snapshot).unwrap();
        assert_eq!(cpu.snapshot(), m1_snapshot);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        nmi_tstates += 1;
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.registers().r, 0x82);

        let prewrite_snapshot = cpu.snapshot();
        assert!(matches!(
            prewrite_snapshot.execution,
            Z80ExecutionSnapshot::RstPreWrite(RstPreWriteSnapshot {
                is_nmi: true,
                return_pc: 0x4001,
                target_pc: 0x0066,
                ..
            })
        ));
        cpu = Z80::restore(prewrite_snapshot).unwrap();
        assert_eq!(cpu.snapshot(), prewrite_snapshot);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::NmiInternalTState {
                phase: InternalTStatePhase::T5
            })
        );
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        nmi_tstates += 1;

        let high = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected NMI return-PC high write, got {other:?}"),
        };
        assert_eq!((high.address, high.data), (0xCFFF, 0x40));
        let high_snapshot = cpu.snapshot();
        assert!(matches!(
            high_snapshot.execution,
            Z80ExecutionSnapshot::MemoryWrite(MemoryWriteSnapshot {
                purpose: MemoryWritePurpose::RstReturnHigh { is_nmi: true, .. },
                ..
            })
        ));
        cpu = Z80::restore(high_snapshot).unwrap();
        assert_eq!(cpu.snapshot(), high_snapshot);
        complete_memory_write_cycle(&mut cpu, high.transaction_id, high.address, high.data);
        nmi_tstates += 3;

        let low = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected NMI return-PC low write, got {other:?}"),
        };
        assert_eq!((low.address, low.data), (0xCFFE, 0x01));
        let low_snapshot = cpu.snapshot();
        assert!(matches!(
            low_snapshot.execution,
            Z80ExecutionSnapshot::MemoryWrite(MemoryWriteSnapshot {
                purpose: MemoryWritePurpose::RstReturnLow { is_nmi: true, .. },
                ..
            })
        ));
        cpu = Z80::restore(low_snapshot).unwrap();
        assert_eq!(cpu.snapshot(), low_snapshot);
        complete_memory_write_cycle(&mut cpu, low.transaction_id, low.address, low.data);
        nmi_tstates += 3;

        assert_eq!(nmi_tstates, 11);
        assert_eq!(cpu.registers().pc, 0x0066);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert_eq!(cpu.registers().r, 0x82);
        assert_eq!(cpu.architectural_state().f, 0xA5);
        assert!(!cpu.architectural_state().iff1);
        assert!(cpu.architectural_state().iff2);
        assert!(cpu.architectural_state().interrupt_lines.int_level);
        assert!(cpu.architectural_state().interrupt_lines.nmi_level);
        assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);

        // The NMI entry is not reported as an ordinary instruction boundary.
        let isr_m1_id = cpu.begin_instruction().unwrap();
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::M1(pins)) if pins.transaction_id == isr_m1_id && pins.address == 0x0066
        ));
    }

    #[test]
    fn nmi_is_accepted_even_when_iff1_is_clear() {
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.iff1 = false;
        architectural_state.iff2 = false;
        architectural_state.interrupt_lines.nmi_edge_pending = true;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x2345,
                ..Z80Registers::default()
            },
            architectural_state,
        );

        cpu.begin_instruction().unwrap();

        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::M1(pins)) if pins.address == 0x2345
        ));
        assert!(!cpu.architectural_state().iff1);
        assert!(!cpu.architectural_state().iff2);
        assert!(!cpu.architectural_state().interrupt_lines.nmi_edge_pending);
    }

    #[test]
    fn rst_pushes_return_high_then_low_and_jumps_to_vector() {
        // RST 0x18 (0xDF): M1(4)+internal(1)+write high(3)+write low(3)=11T; PC=0x0018.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0xA5,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        complete_instruction_m1(&mut cpu, 0xDF);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xDF,
                phase: InternalTStatePhase::T5
            })
        ));
        let snap = cpu.snapshot();
        assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        let hw = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected RST high write, got {other:?}"),
        };
        assert_eq!((hw.address, hw.data), (0xCFFF, 0x40));
        let wsnap = cpu.snapshot();
        assert_eq!(Z80::restore(wsnap).unwrap().snapshot(), wsnap);
        complete_memory_write_cycle(&mut cpu, hw.transaction_id, hw.address, hw.data);
        let lw = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected RST low write, got {other:?}"),
        };
        assert_eq!((lw.address, lw.data), (0xCFFE, 0x01));
        complete_memory_write_cycle(&mut cpu, lw.transaction_id, lw.address, lw.data);
        assert_eq!(cpu.registers().pc, 0x0018);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert_eq!(cpu.architectural_state().f, 0xA5);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xDF));
    }

    #[test]
    fn rst_vectors_cover_all_eight_encodings() {
        for opcode in [0xC7u8, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF] {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x4000,
                    r: 0x80,
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState::synthetic_zeroed(),
            );
            complete_instruction_m1(&mut cpu, opcode);
            cpu.complete_internal_tstate(Z80TStateInput::default())
                .unwrap();
            for _ in 0..2 {
                let w = match cpu.next_action().unwrap() {
                    Z80Action::MemoryWrite(pins) => pins,
                    other => panic!("expected RST write, got {other:?}"),
                };
                complete_memory_write_cycle(&mut cpu, w.transaction_id, w.address, w.data);
            }
            assert_eq!(
                cpu.registers().pc,
                u16::from(opcode & 0x38),
                "opcode {opcode:#04x}"
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode));
        }
    }

    #[test]
    fn accumulator_rotates_preserve_unknown_53_flags() {
        // Discriminating matrix: all four accumulator rotates, values that exercise
        // carry-in, preservation of S/Z/PV, and preservation of UNKNOWN F3/F5.
        // Contract: H=N=0; S/Z/PV and UNKNOWN F3/F5 preserved; C from the shifted-out bit.
        let accumulator_values = [0x00_u8, 0x01, 0x28, 0x80, 0xA5, 0xFF];
        let initial_flags = [0x00_u8, 0xC4, 0x28, 0xE5];

        for opcode in [0x07_u8, 0x0F, 0x17, 0x1F] {
            for accumulator in accumulator_values {
                for flags in initial_flags {
                    let carry_in = flags & 0x01;
                    let (expected_a, expected_carry) = match opcode {
                        0x07 => (accumulator.rotate_left(1), accumulator >> 7),
                        0x0F => (accumulator.rotate_right(1), accumulator & 0x01),
                        0x17 => ((accumulator << 1) | carry_in, accumulator >> 7),
                        0x1F => ((accumulator >> 1) | (carry_in << 7), accumulator & 0x01),
                        _ => unreachable!(),
                    };
                    let expected_flags = (flags & 0xEC) | expected_carry;
                    let mut cpu = Z80::new_with_architectural_state(
                        Z80Registers {
                            a: accumulator,
                            ..Z80Registers::default()
                        },
                        Z80ArchitecturalState {
                            f: flags,
                            ..Z80ArchitecturalState::synthetic_zeroed()
                        },
                    );

                    execute_single_m1_register_instruction(&mut cpu, opcode);

                    assert_eq!(
                        cpu.registers().a,
                        expected_a,
                        "opcode={opcode:02X}, A={accumulator:02X}, F={flags:02X}"
                    );
                    assert_eq!(
                        cpu.architectural_state().f,
                        expected_flags,
                        "opcode={opcode:02X}, A={accumulator:02X}, F={flags:02X}"
                    );
                }
            }
        }
    }

    #[test]
    fn ex_de_hl_swaps_de_and_hl_only() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                de: 0x1234,
                hl: 0x9ABC,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState::synthetic_zeroed(),
        );
        execute_single_m1_register_instruction(&mut cpu, 0xEB);
        assert_eq!(cpu.registers().de, 0x9ABC);
        assert_eq!(cpu.registers().hl, 0x1234);
        assert_eq!(cpu.registers().sp, 0xD000);
    }

    #[test]
    fn ld_sp_hl_uses_six_tstates_and_preserves_flags() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                hl: 0xC123,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0xA5,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        complete_instruction_m1(&mut cpu, 0xF9);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::InternalTState {
                opcode: 0xF9,
                phase: InternalTStatePhase::T5
            })
        ));
        let snap = cpu.snapshot();
        assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(cpu.registers().sp, 0xD000); // SP so muda ao fim do 2o T interno
        let snap = cpu.snapshot();
        assert_eq!(Z80::restore(snap).unwrap().snapshot(), snap);
        cpu.complete_internal_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(cpu.registers().sp, 0xC123);
        assert_eq!(cpu.architectural_state().f, 0xA5);
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xF9));
    }
    #[test]
    fn call_nn_pushes_return_pc_high_then_low_and_uses_seventeen_tstates() {
        let initial_flags = 0xA5;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x80,
                a: 0x5A,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                sp: 0xD000,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let mut elapsed_tstates = 0;
        complete_instruction_m1(&mut cpu, 0xCD);
        elapsed_tstates += 4;

        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0x4001);
                pins.transaction_id
            }
            other => panic!("expected CALL low-address read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x34);
        elapsed_tstates += 3;

        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0x4002);
                pins.transaction_id
            }
            other => panic!("expected CALL high-address read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, high_id, 0x12);
        elapsed_tstates += 3;

        let m3_t4 = cpu.snapshot();
        assert_eq!(Z80::restore(m3_t4).unwrap().snapshot(), m3_t4);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::MemoryRead(pins)) if pins.phase == MemoryReadPhase::T4
        ));
        cpu = Z80::restore(m3_t4).unwrap();
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        elapsed_tstates += 1;

        let high_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL high stack write, got {other:?}"),
        };
        assert_eq!(high_write.address, 0xCFFF);
        assert_eq!(high_write.data, 0x40);
        assert_eq!(cpu.registers().sp, 0xCFFF);
        let high_write_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_write_snapshot).unwrap().snapshot(),
            high_write_snapshot
        );
        cpu = Z80::restore(high_write_snapshot).unwrap();
        complete_memory_write_cycle(
            &mut cpu,
            high_write.transaction_id,
            high_write.address,
            high_write.data,
        );
        elapsed_tstates += 3;

        let low_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL low stack write, got {other:?}"),
        };
        assert_eq!(low_write.address, 0xCFFE);
        assert_eq!(low_write.data, 0x03);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        let low_write_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(low_write_snapshot).unwrap().snapshot(),
            low_write_snapshot
        );
        cpu = Z80::restore(low_write_snapshot).unwrap();
        complete_memory_write_cycle(
            &mut cpu,
            low_write.transaction_id,
            low_write.address,
            low_write.data,
        );
        elapsed_tstates += 3;

        assert_eq!(elapsed_tstates, 17);
        assert_eq!(cpu.registers().pc, 0x1234);
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert_eq!(cpu.registers().bc, 0x1234);
        assert_eq!(cpu.registers().de, 0x5678);
        assert_eq!(cpu.registers().hl, 0x9ABC);
        assert_eq!(cpu.registers().a, 0x5A);
        assert_eq!(cpu.registers().r, 0x81);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0xCD })
        );
        let boundary = cpu.snapshot();
        assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCD));
    }

    #[test]
    fn ret_pops_stack_low_then_high_and_uses_ten_tstates() {
        let initial_flags = 0x5A;
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                pc: 0x1234,
                r: 0x80,
                a: 0xA5,
                bc: 0x2345,
                de: 0x6789,
                hl: 0xABCD,
                sp: 0xCFFE,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: initial_flags,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let mut elapsed_tstates = 0;
        complete_instruction_m1(&mut cpu, 0xC9);
        elapsed_tstates += 4;

        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0xCFFE);
                pins.transaction_id
            }
            other => panic!("expected RET low stack read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x03);
        elapsed_tstates += 3;
        assert_eq!(cpu.registers().sp, 0xCFFF);

        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => {
                assert_eq!(pins.address, 0xCFFF);
                pins.transaction_id
            }
            other => panic!("expected RET high stack read, got {other:?}"),
        };
        let high_read_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(high_read_snapshot).unwrap().snapshot(),
            high_read_snapshot
        );
        cpu = Z80::restore(high_read_snapshot).unwrap();
        complete_memory_read_cycle(&mut cpu, high_id, 0x40);
        elapsed_tstates += 3;

        assert_eq!(elapsed_tstates, 10);
        assert_eq!(cpu.registers().pc, 0x4003);
        assert_eq!(cpu.registers().sp, 0xD000);
        assert_eq!(cpu.registers().bc, 0x2345);
        assert_eq!(cpu.registers().de, 0x6789);
        assert_eq!(cpu.registers().hl, 0xABCD);
        assert_eq!(cpu.registers().a, 0xA5);
        assert_eq!(cpu.registers().r, 0x81);
        assert_eq!(cpu.architectural_state().f, initial_flags);
        assert_eq!(
            cpu.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0xC9 })
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xC9));
    }

    #[test]
    fn ed_retn_restores_iff1_from_iff2_and_pops_stack_in_fourteen_tstates() {
        for iff2 in [false, true] {
            let initial_flags = 0xA5;
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x1234,
                    r: 0x80,
                    a: 0x5A,
                    bc: 0x2345,
                    de: 0x6789,
                    hl: 0xABCD,
                    sp: 0xCFFE,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    iff1: !iff2,
                    iff2,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let mut elapsed_tstates = 0;

            let prefix_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(prefix_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(prefix_id, 0xED)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 4;

            let subopcode_id = match cpu.next_action().unwrap() {
                Z80Action::M1(pins) => pins.transaction_id,
                other => panic!("expected ED subopcode M1, got {other:?}"),
            };
            assert_eq!(subopcode_id, prefix_id + 1);
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(subopcode_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(subopcode_id, 0x45)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            elapsed_tstates += 4;

            let low_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, 0xCFFE);
                    pins.transaction_id
                }
                other => panic!("expected RETN low stack read, got {other:?}"),
            };
            let low_snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(low_snapshot).unwrap().snapshot(), low_snapshot);
            cpu = Z80::restore(low_snapshot).unwrap();
            complete_memory_read_cycle(&mut cpu, low_id, 0x03);
            elapsed_tstates += 3;
            assert_eq!(cpu.registers().sp, 0xCFFF);

            let high_id = match cpu.next_action().unwrap() {
                Z80Action::MemoryRead(pins) => {
                    assert_eq!(pins.address, 0xCFFF);
                    pins.transaction_id
                }
                other => panic!("expected RETN high stack read, got {other:?}"),
            };
            let high_snapshot = cpu.snapshot();
            assert_eq!(
                Z80::restore(high_snapshot).unwrap().snapshot(),
                high_snapshot
            );
            cpu = Z80::restore(high_snapshot).unwrap();
            complete_memory_read_cycle(&mut cpu, high_id, 0x40);
            elapsed_tstates += 3;

            assert_eq!(elapsed_tstates, 14);
            assert_eq!(cpu.registers().pc, 0x4003);
            assert_eq!(cpu.registers().sp, 0xD000);
            assert_eq!(cpu.registers().r, 0x82);
            assert_eq!(cpu.registers().a, 0x5A);
            assert_eq!(cpu.registers().bc, 0x2345);
            assert_eq!(cpu.registers().de, 0x6789);
            assert_eq!(cpu.registers().hl, 0xABCD);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(cpu.architectural_state().iff1, iff2);
            assert_eq!(cpu.architectural_state().iff2, iff2);
            let boundary = cpu.snapshot();
            assert_eq!(
                boundary.execution,
                Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                    prefix: M1Prefix::Ed,
                    opcode: 0x45,
                }
            );
            assert_eq!(Z80::restore(boundary).unwrap().snapshot(), boundary);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary { opcode: 0x45 })
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x45));
        }
    }

    #[test]
    fn call_high_stack_write_wait_is_resumable_without_repeating_sp_decrement() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            sp: 0xD000,
            ..Z80Registers::default()
        });
        complete_instruction_m1(&mut cpu, 0xCD);
        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL low-address read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x34);
        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL high-address read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, high_id, 0x12);
        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();

        let write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL high stack write, got {other:?}"),
        };
        assert_eq!(cpu.registers().sp, 0xCFFF);
        cpu.complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        cpu.complete_memory_write_tstate(write_wait(
            write.transaction_id,
            write.address,
            write.data,
            0,
            true,
        ))
        .unwrap();
        let waiting = cpu.snapshot();
        assert_eq!(Z80::restore(waiting).unwrap().snapshot(), waiting);
        cpu = Z80::restore(waiting).unwrap();
        assert_eq!(cpu.registers().sp, 0xCFFF);
        cpu.complete_memory_write_tstate(write_wait(
            write.transaction_id,
            write.address,
            write.data,
            1,
            false,
        ))
        .unwrap();
        cpu.complete_memory_write_tstate(memory_write_receipt(
            write.transaction_id,
            write.address,
            write.data,
        ))
        .unwrap();
        assert_eq!(cpu.registers().sp, 0xCFFE);
        assert!(matches!(
            cpu.next_action(),
            Ok(Z80Action::MemoryWrite(pins))
                if pins.address == 0xCFFE && pins.data == 0x03
        ));
    }

    #[test]
    fn call_ret_snapshots_reject_mutated_operands_stack_addresses_and_ids() {
        let mut cpu = Z80::new(Z80Registers {
            pc: 0x4000,
            sp: 0xD000,
            ..Z80Registers::default()
        });
        complete_instruction_m1(&mut cpu, 0xCD);

        let mut malformed = cpu.snapshot();
        let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
            panic!("expected CALL low operand continuation");
        };
        read.address = read.address.wrapping_add(1);
        malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));

        let low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL low operand read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, low_id, 0x34);
        let mut malformed = cpu.snapshot();
        let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
            panic!("expected CALL high operand continuation");
        };
        read.address = read.address.wrapping_add(1);
        malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));

        let high_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected CALL high operand read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, high_id, 0x12);
        let mut malformed = cpu.snapshot();
        let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
            panic!("expected CALL M3 T4 continuation");
        };
        read.phase = MemoryReadPhase::T3;
        malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));

        cpu.complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        let high_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL high stack write, got {other:?}"),
        };
        let mut malformed = cpu.snapshot();
        let Z80ExecutionSnapshot::MemoryWrite(mut write) = malformed.execution else {
            panic!("expected CALL high stack-write continuation");
        };
        write.data ^= 0x01;
        malformed.execution = Z80ExecutionSnapshot::MemoryWrite(write);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));

        complete_memory_write_cycle(
            &mut cpu,
            high_write.transaction_id,
            high_write.address,
            high_write.data,
        );
        let mut malformed = cpu.snapshot();
        let Z80ExecutionSnapshot::MemoryWrite(mut write) = malformed.execution else {
            panic!("expected CALL low stack-write continuation");
        };
        write.address = write.address.wrapping_add(1);
        malformed.execution = Z80ExecutionSnapshot::MemoryWrite(write);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));

        let low_write = match cpu.next_action().unwrap() {
            Z80Action::MemoryWrite(pins) => pins,
            other => panic!("expected CALL low stack write, got {other:?}"),
        };
        complete_memory_write_cycle(
            &mut cpu,
            low_write.transaction_id,
            low_write.address,
            low_write.data,
        );
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0xCD));

        cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        let ret_m1_id = match cpu.snapshot().execution {
            Z80ExecutionSnapshot::M1(m1) => m1.transaction_id,
            other => panic!("expected RET M1, got {other:?}"),
        };
        cpu.complete_m1_tstate(wait(ret_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(ret_m1_id, 0xC9)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let mut malformed = cpu.snapshot();
        let Z80ExecutionSnapshot::MemoryRead(mut read) = malformed.execution else {
            panic!("expected RET low stack-read continuation");
        };
        read.address = read.address.wrapping_add(1);
        malformed.execution = Z80ExecutionSnapshot::MemoryRead(read);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));

        let ret_low_id = match cpu.next_action().unwrap() {
            Z80Action::MemoryRead(pins) => pins.transaction_id,
            other => panic!("expected RET low stack read, got {other:?}"),
        };
        complete_memory_read_cycle(&mut cpu, ret_low_id, 0x03);
        let mut malformed = cpu.snapshot();
        malformed.registers.sp = malformed.registers.sp.wrapping_add(1);
        assert!(matches!(
            Z80::restore(malformed),
            Err(Z80Error::InvalidSnapshot)
        ));
    }

    #[test]
    fn inc_dec_hl_use_three_mcycles_and_eleven_tstates() {
        let cases = [
            (0x34, 0x7F, 0x29, 0x80, 0xBD),
            (0x35, 0x80, 0x29, 0x7F, 0x3F),
            (0x34, 0xFF, 0x01, 0x00, 0x51),
            (0x35, 0x00, 0x28, 0xFF, 0xBA),
        ];

        for (opcode_byte, original, initial_flags, expected_data, expected_flags) in cases {
            let address = 0xC123;
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    hl: address,
                    a: 0xA5,
                    pc: 0x4000,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            let mut t_states = 0;
            let m1_id = cpu.begin_instruction().unwrap();

            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            t_states += 1;
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            t_states += 1;
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            t_states += 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            t_states += 1;

            let Z80Action::MemoryRead(read_t1) = cpu.next_action().unwrap() else {
                panic!("expected INC/DEC (HL) memory-read T1");
            };
            assert_eq!(
                (read_t1.phase, read_t1.address),
                (MemoryReadPhase::T1, address)
            );
            let read_id = read_t1.transaction_id;
            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;

            let Z80Action::MemoryRead(read_t2) = cpu.next_action().unwrap() else {
                panic!("expected INC/DEC (HL) memory-read T2");
            };
            assert!(read_t2.wait_sample);
            cpu.complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            t_states += 1;

            let Z80Action::MemoryRead(read_t3) = cpu.next_action().unwrap() else {
                panic!("expected INC/DEC (HL) memory-read T3");
            };
            assert!(read_t3.data_sample);
            assert!(!read_t3.transaction_complete);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            cpu.complete_memory_read_tstate(memory(read_id, original))
                .unwrap();
            t_states += 1;

            let Z80Action::MemoryRead(read_t4) = cpu.next_action().unwrap() else {
                panic!("expected INC/DEC (HL) internal T4");
            };
            assert_eq!(read_t4.phase, MemoryReadPhase::T4);
            assert!(read_t4.transaction_complete);
            assert!(!read_t4.data_sample && !read_t4.wait_sample);
            assert!(read_t4.mreq_n && read_t4.rd_n);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            cpu.complete_memory_read_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;

            assert_eq!(cpu.architectural_state().f, expected_flags);
            let Z80Action::MemoryWrite(write_t1) = cpu.next_action().unwrap() else {
                panic!("expected INC/DEC (HL) memory-write T1");
            };
            assert_eq!((write_t1.address, write_t1.data), (address, expected_data));
            let write_id = write_t1.transaction_id;
            cpu.complete_memory_write_tstate(Z80TStateInput::default())
                .unwrap();
            t_states += 1;
            cpu.complete_memory_write_tstate(write_wait(
                write_id,
                address,
                expected_data,
                0,
                false,
            ))
            .unwrap();
            t_states += 1;

            let Z80Action::MemoryWrite(write_t3) = cpu.next_action().unwrap() else {
                panic!("expected INC/DEC (HL) memory-write T3");
            };
            assert!(write_t3.commit_boundary);
            cpu.complete_memory_write_tstate(memory_write_receipt(
                write_id,
                address,
                expected_data,
            ))
            .unwrap();
            t_states += 1;

            assert_eq!(t_states, 11);
            assert_eq!(cpu.registers().hl, address);
            assert_eq!(cpu.registers().a, 0xA5);
            assert_eq!(cpu.registers().pc, 0x4001);
            assert_eq!(cpu.registers().r, 1);
            assert_eq!(cpu.architectural_state().f, expected_flags);
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                }
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn inc_dec_hl_multi_tw_wait_and_snapshot_restore_preserve_read_modify_write_continuation() {
        let address = 0xC234;
        let mut uninterrupted = Z80::new_with_architectural_state(
            Z80Registers {
                hl: address,
                pc: 0x4100,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0x29,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let m1_id = uninterrupted.begin_instruction().unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(opcode(m1_id, 0x34))
            .unwrap();
        uninterrupted
            .complete_m1_tstate(Z80TStateInput::default())
            .unwrap();

        let Z80Action::MemoryRead(read_t1) = uninterrupted.next_action().unwrap() else {
            panic!("expected INC (HL) read");
        };
        let read_id = read_t1.transaction_id;
        uninterrupted
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        uninterrupted
            .complete_memory_read_tstate(wait(read_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();

        let read_wait_snapshot = uninterrupted.snapshot();
        let mut restored = Z80::restore(read_wait_snapshot).unwrap();
        assert_eq!(restored.next_action(), uninterrupted.next_action());
        let hold_read_wait = wait(read_id, 1, WaitBoundary::TwFalling, true);
        uninterrupted
            .complete_memory_read_tstate(hold_read_wait)
            .unwrap();
        restored
            .complete_memory_read_tstate(hold_read_wait)
            .unwrap();
        let held_read_snapshot = uninterrupted.snapshot();
        restored = Z80::restore(held_read_snapshot).unwrap();
        assert_eq!(restored.next_action(), uninterrupted.next_action());
        let release_read_wait = wait(read_id, 2, WaitBoundary::TwFalling, false);
        uninterrupted
            .complete_memory_read_tstate(release_read_wait)
            .unwrap();
        restored
            .complete_memory_read_tstate(release_read_wait)
            .unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());

        let sample = memory(read_id, 0x7F);
        uninterrupted.complete_memory_read_tstate(sample).unwrap();
        restored.complete_memory_read_tstate(sample).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.architectural_state().f, 0x29);

        let pending_internal = uninterrupted.snapshot();
        let mut invalid_hl = pending_internal;
        invalid_hl.registers.hl ^= 1;
        assert_eq!(Z80::restore(invalid_hl), Err(Z80Error::InvalidSnapshot));
        let mut invalid_result = pending_internal;
        let Z80ExecutionSnapshot::MemoryRead(ref mut state) = invalid_result.execution else {
            panic!("expected pending INC (HL) internal T4");
        };
        let super::MemoryReadPurpose::IncDecIndirectHlPendingWrite { ref mut result, .. } =
            state.purpose
        else {
            panic!("expected pending INC (HL) write data");
        };
        *result ^= 1;
        assert_eq!(Z80::restore(invalid_result), Err(Z80Error::InvalidSnapshot));

        let mut restored = Z80::restore(pending_internal).unwrap();
        uninterrupted
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_memory_read_tstate(Z80TStateInput::default())
            .unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(restored.architectural_state().f, 0xBD);

        let Z80Action::MemoryWrite(write_t1) = uninterrupted.next_action().unwrap() else {
            panic!("expected INC (HL) write");
        };
        let write_id = write_t1.transaction_id;
        uninterrupted
            .complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        restored
            .complete_memory_write_tstate(Z80TStateInput::default())
            .unwrap();
        let wait_write = write_wait(write_id, address, 0x80, 0, true);
        uninterrupted
            .complete_memory_write_tstate(wait_write)
            .unwrap();
        restored.complete_memory_write_tstate(wait_write).unwrap();
        let hold_write_wait = write_wait(write_id, address, 0x80, 1, true);
        uninterrupted
            .complete_memory_write_tstate(hold_write_wait)
            .unwrap();
        restored
            .complete_memory_write_tstate(hold_write_wait)
            .unwrap();

        let pending_write_wait = uninterrupted.snapshot();
        let mut invalid_write_hl = pending_write_wait;
        invalid_write_hl.registers.hl ^= 1;
        assert_eq!(
            Z80::restore(invalid_write_hl),
            Err(Z80Error::InvalidSnapshot)
        );
        let mut restored = Z80::restore(pending_write_wait).unwrap();
        let release_write_wait = write_wait(write_id, address, 0x80, 2, false);
        uninterrupted
            .complete_memory_write_tstate(release_write_wait)
            .unwrap();
        restored
            .complete_memory_write_tstate(release_write_wait)
            .unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());

        let receipt = memory_write_receipt(write_id, address, 0x80);
        uninterrupted.complete_memory_write_tstate(receipt).unwrap();
        restored.complete_memory_write_tstate(receipt).unwrap();
        assert_eq!(restored.snapshot(), uninterrupted.snapshot());
        assert_eq!(
            restored.next_action(),
            Ok(Z80Action::InstructionBoundary { opcode: 0x34 })
        );
        assert_eq!(restored.acknowledge_instruction_boundary(), Ok(0x34));
    }

    #[test]
    fn absolute_data_transfer_requests_round_trip_snapshots() {
        let initial_flags = 0xA5;

        for opcode_byte in [0x22, 0x2A, 0x32, 0x3A] {
            let mut cpu = Z80::new_with_architectural_state(
                Z80Registers {
                    pc: 0x2000,
                    a: 0x56,
                    hl: 0x1234,
                    ..Z80Registers::default()
                },
                Z80ArchitecturalState {
                    f: initial_flags,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
            );

            let m1_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(m1_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(m1_id, opcode_byte)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

            // Both address bytes are separate memory transactions and each
            // pending request must survive a CPU-local snapshot round trip.
            for (address, value) in [(0x2001, 0x00), (0x2002, 0xC0)] {
                let pins = match cpu.next_action().unwrap() {
                    Z80Action::MemoryRead(pins) => pins,
                    other => panic!("expected absolute address read, got {other:?}"),
                };
                assert_eq!(pins.address, address);
                let snapshot = cpu.snapshot();
                assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                complete_memory_read_cycle(&mut cpu, pins.transaction_id, value);
            }

            match opcode_byte {
                0x22 => {
                    // LD (nn),HL captures HL before fetching nn and writes low/high.
                    for (address, data) in [(0xC000, 0x34), (0xC001, 0x12)] {
                        let pins = match cpu.next_action().unwrap() {
                            Z80Action::MemoryWrite(pins) => pins,
                            other => panic!("expected absolute HL write, got {other:?}"),
                        };
                        assert_eq!((pins.address, pins.data), (address, data));
                        let snapshot = cpu.snapshot();
                        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                        complete_memory_write_cycle(
                            &mut cpu,
                            pins.transaction_id,
                            pins.address,
                            pins.data,
                        );
                    }
                    assert_eq!(cpu.registers().hl, 0x1234);
                    assert_eq!(cpu.registers().a, 0x56);
                }
                0x2A => {
                    // LD HL,(nn) reads low/high and commits HL after the high sample.
                    for (address, value) in [(0xC000, 0xAB), (0xC001, 0xCD)] {
                        let pins = match cpu.next_action().unwrap() {
                            Z80Action::MemoryRead(pins) => pins,
                            other => panic!("expected absolute HL data read, got {other:?}"),
                        };
                        assert_eq!(pins.address, address);
                        let snapshot = cpu.snapshot();
                        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                        complete_memory_read_cycle(&mut cpu, pins.transaction_id, value);
                    }
                    assert_eq!(cpu.registers().hl, 0xCDAB);
                    assert_eq!(cpu.registers().a, 0x56);
                }
                0x32 => {
                    let pins = match cpu.next_action().unwrap() {
                        Z80Action::MemoryWrite(pins) => pins,
                        other => panic!("expected absolute A write, got {other:?}"),
                    };
                    assert_eq!((pins.address, pins.data), (0xC000, 0x56));
                    let snapshot = cpu.snapshot();
                    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                    complete_memory_write_cycle(
                        &mut cpu,
                        pins.transaction_id,
                        pins.address,
                        pins.data,
                    );
                    assert_eq!(cpu.registers().hl, 0x1234);
                    assert_eq!(cpu.registers().a, 0x56);
                }
                0x3A => {
                    let pins = match cpu.next_action().unwrap() {
                        Z80Action::MemoryRead(pins) => pins,
                        other => panic!("expected absolute A data read, got {other:?}"),
                    };
                    assert_eq!(pins.address, 0xC000);
                    let snapshot = cpu.snapshot();
                    assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
                    complete_memory_read_cycle(&mut cpu, pins.transaction_id, 0xAB);
                    assert_eq!(cpu.registers().hl, 0x1234);
                    assert_eq!(cpu.registers().a, 0xAB);
                }
                _ => unreachable!(),
            }

            assert_eq!(cpu.registers().pc, 0x2003);
            assert_eq!(cpu.registers().r, 1);
            assert_eq!(cpu.architectural_state().f, initial_flags);
            assert_eq!(
                cpu.next_action(),
                Ok(Z80Action::InstructionBoundary {
                    opcode: opcode_byte
                })
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(opcode_byte));
        }
    }

    #[test]
    fn ex_af_af_prime_swaps_only_a_and_f_banks() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0x12,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0xA5,
                alternate: Z80AlternateRegisters {
                    a: 0x34,
                    f: 0x5A,
                    bc: 0xCDEF,
                    de: 0x0123,
                    hl: 0x4567,
                },
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x08);
        assert_eq!(cpu.registers().a, 0x34);
        assert_eq!(cpu.architectural_state().f, 0x5A);
        assert_eq!(cpu.architectural_state().alternate.a, 0x12);
        assert_eq!(cpu.architectural_state().alternate.f, 0xA5);
        assert_eq!(
            (cpu.registers().bc, cpu.registers().de, cpu.registers().hl),
            (0x1234, 0x5678, 0x9ABC)
        );
        assert_eq!(
            (
                cpu.architectural_state().alternate.bc,
                cpu.architectural_state().alternate.de,
                cpu.architectural_state().alternate.hl,
            ),
            (0xCDEF, 0x0123, 0x4567)
        );
    }

    #[test]
    fn exx_swaps_only_the_bc_de_hl_register_banks() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                alternate: Z80AlternateRegisters {
                    bc: 0xCDEF,
                    de: 0x0123,
                    hl: 0x4567,
                    ..Z80AlternateRegisters::default()
                },
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );

        execute_single_m1_register_instruction(&mut cpu, 0xD9);

        assert_eq!(
            (cpu.registers().bc, cpu.registers().de, cpu.registers().hl),
            (0xCDEF, 0x0123, 0x4567)
        );
        assert_eq!(
            (
                cpu.architectural_state().alternate.bc,
                cpu.architectural_state().alternate.de,
                cpu.architectural_state().alternate.hl,
            ),
            (0x1234, 0x5678, 0x9ABC)
        );
        assert_eq!(cpu.registers().a, 0);
        assert_eq!(cpu.architectural_state().f, 0);
    }

    #[test]
    fn cpl_preserves_unknown_flag_bits() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0xD7,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0xED,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x2F);
        assert_eq!(cpu.registers().a, 0x28);
        assert_eq!(cpu.architectural_state().f, 0xFF);
    }

    #[test]
    fn cpl_complements_a_and_sets_h_and_n_preserving_szpv() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers {
                a: 0x0F,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState {
                f: 0xC5,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x2F);
        assert_eq!(cpu.registers().a, 0xF0);
        assert_eq!(cpu.architectural_state().f, 0xD7); // F3/F5 preserved as UNKNOWN
    }

    #[test]
    fn scf_sets_carry_and_clears_h_and_n() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers::default(),
            Z80ArchitecturalState {
                f: 0xD2,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x37);
        assert_eq!(cpu.architectural_state().f, 0xC1);
        // F3/F5 preserved verbatim (UNKNOWN policy), not cleared.
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers::default(),
            Z80ArchitecturalState {
                f: 0xFF,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x37);
        assert_eq!(cpu.architectural_state().f, 0xED);
    }

    #[test]
    fn ccf_toggles_carry_and_copies_previous_carry_to_h() {
        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers::default(),
            Z80ArchitecturalState {
                f: 0xC1,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x3F);
        assert_eq!(cpu.architectural_state().f, 0xD0);

        let mut cpu = Z80::new_with_architectural_state(
            Z80Registers::default(),
            Z80ArchitecturalState {
                f: 0xC4,
                ..Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        execute_single_m1_register_instruction(&mut cpu, 0x3F);
        assert_eq!(cpu.architectural_state().f, 0xC5);
    }

    fn execute_cb_register_instruction(cpu: &mut Z80, subopcode: u8) {
        let first_m1_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(first_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(first_m1_id, 0xCB)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();

        let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
            panic!("CB prefix must start a second M1 fetch");
        };
        assert_eq!(second_t1.phase, M1Phase::T1);
        assert_eq!(second_t1.transaction_id, first_m1_id + 1);
        let second_m1_id = second_t1.transaction_id;
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(second_m1_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(second_m1_id, subopcode))
            .unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
    }

    #[test]
    fn cb_rotate_shift_register_matrix_updates_result_and_flags() {
        // (subopcode, register, value_before, f_before, value_after, f_after)
        // F3/F5 (0x28) preserved verbatim; H=N=0; S/Z/PV from result; C = bit out.
        let cases: &[(u8, super::Z80Register8, u8, u8, u8, u8)] = &[
            // RLC B: 0x81 -> 0x03, C=1; PV: 0x03 has even parity (2 bits) -> 1
            (0x00, super::Z80Register8::B, 0x81, 0xEA, 0x03, 0x2D),
            // RLC C: 0x00 -> 0x00, C=0, Z=1, PV=1 (zero has even parity)
            (0x01, super::Z80Register8::C, 0x00, 0x28, 0x00, 0x6C),
            // RRC D: 0x81 -> 0xC0, C=1, S=1; 0xC0 has 2 bits -> PV=1
            (0x0A, super::Z80Register8::D, 0x81, 0x28, 0xC0, 0xAD),
            // RL E with C-in=1: 0x80 -> 0x01, C=1 (old bit7); 0x01 odd parity -> PV=0
            (0x13, super::Z80Register8::E, 0x80, 0x29, 0x01, 0x29),
            // RL H with C-in=0: 0x01 -> 0x02, C=0; 0x02 odd parity -> PV=0
            (0x14, super::Z80Register8::H, 0x01, 0x28, 0x02, 0x28),
            // RR L with C-in=1: 0x00 -> 0x80, C=0, S=1; 0x80 odd -> PV=0
            (0x1D, super::Z80Register8::L, 0x00, 0x29, 0x80, 0xA8),
            // RR A with C-in=0: 0x03 -> 0x01, C=1; 0x01 odd -> PV=0
            (0x1F, super::Z80Register8::A, 0x03, 0x28, 0x01, 0x29),
            // SLA B: 0x40 -> 0x80, C=0, S=1; odd -> PV=0
            (0x20, super::Z80Register8::B, 0x40, 0x28, 0x80, 0xA8),
            // SLA C: 0xFF -> 0xFE, C=1, S=1; 0xFE has 7 bits -> PV=0
            (0x21, super::Z80Register8::C, 0xFF, 0x28, 0xFE, 0xA9),
            // SRA D: 0x81 -> 0xC0, C=1, S=1 (bit7 preserved); 0xC0 even -> PV=1
            (0x2A, super::Z80Register8::D, 0x81, 0x28, 0xC0, 0xAD),
            // SRA E: 0x02 -> 0x01, C=0; odd -> PV=0
            (0x2B, super::Z80Register8::E, 0x02, 0x28, 0x01, 0x28),
            // SRL H: 0x03 -> 0x01, C=1; odd -> PV=0
            (0x3C, super::Z80Register8::H, 0x03, 0x28, 0x01, 0x29),
            // SRL L: 0x00 -> 0x00, C=0, Z=1, PV=1
            (0x3D, super::Z80Register8::L, 0x00, 0x28, 0x00, 0x6C),
        ];
        for &(subopcode, register, before, f_before, after, f_after) in cases {
            let mut registers = super::Z80Registers {
                pc: 0x4000,
                r: 0x80,
                ..super::Z80Registers::default()
            };
            registers.write_register8(register, before);
            let mut cpu = Z80::new_with_architectural_state(
                registers,
                super::Z80ArchitecturalState {
                    f: f_before,
                    ..super::Z80ArchitecturalState::synthetic_zeroed()
                },
            );
            execute_cb_register_instruction(&mut cpu, subopcode);
            assert_eq!(
                cpu.registers().read_register8(register),
                after,
                "CB {subopcode:#04x} result"
            );
            assert_eq!(
                cpu.architectural_state().f,
                f_after,
                "CB {subopcode:#04x} flags"
            );
            assert_eq!(cpu.registers().pc, 0x4002);
            assert_eq!(
                cpu.next_action().unwrap(),
                Z80Action::InstructionBoundary { opcode: subopcode }
            );
            assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
        }
    }

    #[test]
    fn cb_completed_boundary_snapshot_preserves_prefix_provenance() {
        let mut cpu = Z80::new_with_architectural_state(
            super::Z80Registers {
                pc: 0x4000,
                bc: 0x8100,
                ..super::Z80Registers::default()
            },
            super::Z80ArchitecturalState::synthetic_zeroed(),
        );
        execute_cb_register_instruction(&mut cpu, 0x00);
        let snapshot = cpu.snapshot();
        assert_eq!(
            snapshot.execution,
            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                prefix: M1Prefix::Cb,
                opcode: 0x00,
            }
        );
        assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
    }

    #[test]
    fn cb1_all_49_register_subopcodes_cover_result_and_flag_matrix() {
        let values = [0x00_u8, 0x01, 0x7F, 0x80, 0x81, 0xA5, 0xFF];
        let flag_inputs = [0x00_u8, 0x01, 0x28, 0x29, 0xC4, 0xE5];
        let operation_bases = [0x00_u8, 0x08, 0x10, 0x18, 0x20, 0x28, 0x38];

        for base in operation_bases {
            for register_field in 0_u8..8 {
                if register_field == 6 {
                    continue;
                }
                let subopcode = base | register_field;
                let register = super::Z80Register8::from_opcode_field(register_field).unwrap();
                for value in values {
                    for flags_before in flag_inputs {
                        let carry_in = flags_before & 0x01;
                        let (expected_value, carry_out) = match base {
                            0x00 => (value.rotate_left(1), value >> 7),
                            0x08 => (value.rotate_right(1), value & 0x01),
                            0x10 => ((value << 1) | carry_in, value >> 7),
                            0x18 => ((value >> 1) | (carry_in << 7), value & 0x01),
                            0x20 => (value << 1, value >> 7),
                            0x28 => ((value >> 1) | (value & 0x80), value & 0x01),
                            0x38 => (value >> 1, value & 0x01),
                            _ => unreachable!(),
                        };
                        let parity = expected_value.count_ones() % 2 == 0;
                        let mut expected_flags = flags_before & 0x28;
                        if expected_value & 0x80 != 0 {
                            expected_flags |= 0x80;
                        }
                        if expected_value == 0 {
                            expected_flags |= 0x40;
                        }
                        if parity {
                            expected_flags |= 0x04;
                        }
                        expected_flags |= carry_out;

                        let mut registers = super::Z80Registers {
                            pc: 0x4000,
                            r: 0x80,
                            ..super::Z80Registers::default()
                        };
                        registers.write_register8(register, value);
                        let mut cpu = Z80::new_with_architectural_state(
                            registers,
                            super::Z80ArchitecturalState {
                                f: flags_before,
                                ..super::Z80ArchitecturalState::synthetic_zeroed()
                            },
                        );
                        execute_cb_register_instruction(&mut cpu, subopcode);
                        assert_eq!(
                            cpu.registers().read_register8(register),
                            expected_value,
                            "CB {subopcode:02X}, value={value:02X}, F={flags_before:02X}"
                        );
                        assert_eq!(
                            cpu.architectural_state().f,
                            expected_flags,
                            "CB {subopcode:02X}, value={value:02X}, F={flags_before:02X}"
                        );
                        assert_eq!(
                            cpu.snapshot().execution,
                            Z80ExecutionSnapshot::PrefixedInstructionBoundary {
                                prefix: M1Prefix::Cb,
                                opcode: subopcode,
                            }
                        );
                        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(subopcode));
                    }
                }
            }
        }
    }

    #[test]
    fn cb_prefix_second_m1_snapshot_and_wait_extend_without_repeating_effect() {
        let mut cpu = Z80::new_with_architectural_state(
            super::Z80Registers {
                pc: 0x4000,
                r: 0x80,
                bc: 0x8100,
                ..super::Z80Registers::default()
            },
            super::Z80ArchitecturalState {
                f: 0xEA,
                ..super::Z80ArchitecturalState::synthetic_zeroed()
            },
        );
        let first_id = cpu.begin_instruction().unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        cpu.complete_m1_tstate(wait(first_id, 0, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(first_id, 0xCB)).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        assert_eq!(cpu.registers().pc, 0x4001);
        assert_eq!(cpu.registers().r, 0x81);

        let Z80Action::M1(second_t1) = cpu.next_action().unwrap() else {
            panic!("expected CB second M1 T1");
        };
        assert_eq!(second_t1.transaction_id, first_id + 1);
        assert_eq!(second_t1.address, 0x4001);
        let prefix_snapshot = cpu.snapshot();
        assert_eq!(
            Z80::restore(prefix_snapshot).unwrap().snapshot(),
            prefix_snapshot
        );
        let Z80ExecutionSnapshot::M1(prefix_state) = prefix_snapshot.execution else {
            panic!("expected CB prefix M1 snapshot");
        };
        assert_eq!(prefix_state.prefix, M1Prefix::Cb);

        let second_id = second_t1.transaction_id;
        let mut cpu = Z80::restore(prefix_snapshot).unwrap();
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        // WAIT on second M1 T2: extends without changing identity/effect.
        cpu.complete_m1_tstate(wait(second_id, 0, WaitBoundary::T2Falling, true))
            .unwrap();
        cpu.complete_m1_tstate(wait(second_id, 1, WaitBoundary::T2Falling, false))
            .unwrap();
        cpu.complete_m1_tstate(opcode(second_id, 0x00)).unwrap();
        let at_t4 = cpu.snapshot();
        assert_eq!(Z80::restore(at_t4).unwrap().snapshot(), at_t4);
        cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
        // RLC B 0x81 -> 0x03 exactly once despite WAIT + restore.
        assert_eq!(cpu.registers().read_register8(super::Z80Register8::B), 0x03);
        assert_eq!(cpu.architectural_state().f, 0x2D);
        assert_eq!(cpu.registers().pc, 0x4002);
        assert_eq!(cpu.acknowledge_instruction_boundary(), Ok(0x00));
    }

    #[test]
    fn cb_unsupported_subopcodes_fault_explicitly_after_second_m1() {
        // CB-1 scope only: (HL) field 6, SLL group, BIT/RES/SET; CB 76 is BIT 6,(HL), not HALT.
        for subopcode in [0x06u8, 0x30, 0x36, 0x76, 0x40, 0x80] {
            let mut cpu = Z80::new_with_architectural_state(
                super::Z80Registers {
                    pc: 0x4000,
                    hl: 0x9000,
                    ..super::Z80Registers::default()
                },
                super::Z80ArchitecturalState::synthetic_zeroed(),
            );
            let first_id = cpu.begin_instruction().unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(first_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(first_id, 0xCB)).unwrap();
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            let second_id = first_id + 1;
            cpu.complete_m1_tstate(Z80TStateInput::default()).unwrap();
            cpu.complete_m1_tstate(wait(second_id, 0, WaitBoundary::T2Falling, false))
                .unwrap();
            cpu.complete_m1_tstate(opcode(second_id, subopcode))
                .unwrap();
            assert_eq!(
                cpu.complete_m1_tstate(Z80TStateInput::default()),
                Err(Z80Error::UnsupportedOpcode {
                    opcode: subopcode,
                    address: 0x4001,
                }),
                "CB {subopcode:#04x} must fault explicitly"
            );
        }
    }
}
