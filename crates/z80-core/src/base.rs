//! Specialized BASE-family dispatch for CPU-local ALU instructions.
//!
//! Opcode and operand sampling, bus continuations, and instruction-boundary
//! ownership remain in the Z80 sequencer. This module applies ALU operations
//! after the required operand is available and returns effects to the owner.

use crate::{
    Z80Registers,
    alu8::{Alu8Result, apply_accumulator, decrement, increment},
    base_decode::{
        add_hl_flags, add_hl_register_pair_operation, alu8_immediate_operation,
        alu8_indirect_hl_operation, alu8_register_operation, immediate_load_register,
        inc_dec_register_operation, inc_dec_register_pair_operation,
    },
};

/// Execute a register-source BASE ALU opcode after its M1 SAMPLE.
///
/// Returns the new flags when the opcode belongs to this subset. The
/// accumulator is updated here except for CP, whose ALU result is discarded.
/// PC, R, Q, timing, transaction identities and instruction boundaries remain
/// owned by the existing sequencer.
pub(crate) fn dispatch_register_alu(
    opcode: u8,
    registers: &mut Z80Registers,
    previous_flags: u8,
) -> Option<u8> {
    let (operation, source) = alu8_register_operation(opcode)?;
    let operand = registers.read_register8(source);
    let result = apply_accumulator(operation, registers.a, previous_flags, operand);
    if let Some(accumulator) = result.accumulator {
        registers.a = accumulator;
    }
    Some(result.flags)
}

/// Execute a BASE immediate ALU opcode after its operand SAMPLE.
///
/// The caller retains ownership of the memory-read continuation, PC/R updates,
/// flags publication and instruction boundary.
pub(crate) fn dispatch_immediate_alu(
    opcode: u8,
    accumulator: u8,
    previous_flags: u8,
    operand: u8,
) -> Option<Alu8Result> {
    let operation = alu8_immediate_operation(opcode)?;
    Some(apply_accumulator(
        operation,
        accumulator,
        previous_flags,
        operand,
    ))
}

/// Execute a BASE (HL) ALU opcode after its memory-read SAMPLE.
///
/// This helper is also used by the indexed-memory continuation after its
/// effective-address read has been sampled. Bus identity and continuation
/// ownership remain with the sequencer.
pub(crate) fn dispatch_indirect_hl_alu(
    opcode: u8,
    accumulator: u8,
    previous_flags: u8,
    operand: u8,
) -> Option<Alu8Result> {
    let operation = alu8_indirect_hl_operation(opcode)?;
    Some(apply_accumulator(
        operation,
        accumulator,
        previous_flags,
        operand,
    ))
}

/// Execute a BASE register INC/DEC opcode after its M1 SAMPLE.
///
/// The sequencer retains ownership of PC/R, flags publication, timing and the
/// instruction boundary. Memory-target opcodes are deliberately rejected here.
pub(crate) fn dispatch_inc_dec_register(
    opcode: u8,
    registers: &mut Z80Registers,
    previous_flags: u8,
) -> Option<u8> {
    let (register, is_increment) = inc_dec_register_operation(opcode)?;
    let value = registers.read_register8(register);
    let (result, flags) = if is_increment {
        increment(value, previous_flags)
    } else {
        decrement(value, previous_flags)
    };
    registers.write_register8(register, result);
    Some(flags)
}

/// Execute a BASE register-to-register LD opcode after its M1 SAMPLE.
///
/// The source is captured before the destination write because H/L share
/// storage with the HL pair. The sequencer retains ownership of PC, R,
/// timing, flags and the instruction boundary. HALT and memory operands
/// are rejected by the opcode classifier.
pub(crate) fn dispatch_register_transfer(opcode: u8, registers: &mut Z80Registers) -> bool {
    let Some((destination, source)) = crate::base_decode::register_transfer_fields(opcode) else {
        return false;
    };
    let value = registers.read_register8(source);
    registers.write_register8(destination, value);
    true
}

/// Result staged by the sequencer for a BASE 16-bit register operation.
///
/// Register writes and flags publication remain deferred until the existing
/// internal-T-state completion point; this value only prepares CPU-local ALU
/// effects after the opcode SAMPLE.
pub(crate) struct PairArithmeticResult {
    pub(crate) register_pair: crate::Z80RegisterPair,
    pub(crate) original_value: u16,
    pub(crate) source_value: Option<u16>,
    pub(crate) result: u16,
    pub(crate) result_flags: u8,
}

/// Prepare INC rr / DEC rr without publishing the result before its
/// documented internal T-state has completed.
pub(crate) fn dispatch_inc_dec_register_pair(
    opcode: u8,
    registers: &Z80Registers,
    previous_flags: u8,
) -> Option<PairArithmeticResult> {
    let (register_pair, is_increment) = inc_dec_register_pair_operation(opcode)?;
    let original_value = registers.read_register_pair(register_pair);
    let result = if is_increment {
        original_value.wrapping_add(1)
    } else {
        original_value.wrapping_sub(1)
    };
    Some(PairArithmeticResult {
        register_pair,
        original_value,
        source_value: None,
        result,
        result_flags: previous_flags,
    })
}

/// Prepare ADD HL,rr after the opcode SAMPLE. The sequencer retains the
/// internal-T-state timing and commits HL/flags only at the existing boundary.
pub(crate) fn dispatch_add_hl_register_pair(
    opcode: u8,
    registers: &Z80Registers,
    previous_flags: u8,
) -> Option<PairArithmeticResult> {
    let register_pair = add_hl_register_pair_operation(opcode)?;
    let original_value = registers.hl;
    let source_value = registers.read_register_pair(register_pair);
    Some(PairArithmeticResult {
        register_pair,
        original_value,
        source_value: Some(source_value),
        result: original_value.wrapping_add(source_value),
        result_flags: add_hl_flags(previous_flags, original_value, source_value),
    })
}

/// Apply a sampled BASE immediate byte to its encoded 8-bit register.
pub(crate) fn dispatch_immediate_register_load(
    opcode: u8,
    operand: u8,
    registers: &mut Z80Registers,
) -> bool {
    let Some(register) = immediate_load_register(opcode) else {
        return false;
    };
    registers.write_register8(register, operand);
    true
}

/// Apply the two sampled bytes of a BASE 16-bit immediate register-pair load.
pub(crate) fn dispatch_immediate_register_pair_load(
    register: crate::Z80RegisterPair,
    low_byte: u8,
    high_byte: u8,
    registers: &mut Z80Registers,
) {
    registers.write_register_pair(register, u16::from_le_bytes([low_byte, high_byte]));
}

/// Relative control-flow decision prepared from the sampled opcode and flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelativeBranch {
    Always,
    Conditional { taken: bool },
}

impl RelativeBranch {
    pub(crate) const fn is_taken(self) -> bool {
        match self {
            Self::Always => true,
            Self::Conditional { taken } => taken,
        }
    }
}

/// Classify JR e and JR cc after M1 SAMPLE without changing architectural state.
/// Displacement sampling and the internal T-state branch completion remain in
/// the sequencer; the captured flags are supplied again when validating a
/// suspended continuation or snapshot.
pub(crate) fn dispatch_relative_branch(opcode: u8, flags: u8) -> Option<RelativeBranch> {
    if opcode == 0x18 {
        return Some(RelativeBranch::Always);
    }
    crate::base_decode::relative_jump_condition(opcode, flags)
        .map(|taken| RelativeBranch::Conditional { taken })
}

/// Prepared BASE accumulator transfer through the BC or DE indirect address.
///
/// The sequencer still owns the real memory cycle, transaction identity,
/// WAIT/SAMPLE/COMMIT, PC/R updates and instruction boundary.
#[cfg(test)]
pub(crate) enum IndirectAccumulatorTransfer {
    LoadA { address: u16 },
    StoreA { address: u16, data: u8 },
}

/// Decode and prepare LD A,(BC)/(DE) and LD (BC)/(DE),A after opcode SAMPLE.
#[cfg(test)]
pub(crate) fn dispatch_indirect_accumulator_transfer(
    opcode: u8,
    registers: &Z80Registers,
) -> Option<IndirectAccumulatorTransfer> {
    match opcode {
        0x0A => Some(IndirectAccumulatorTransfer::LoadA {
            address: registers.bc,
        }),
        0x1A => Some(IndirectAccumulatorTransfer::LoadA {
            address: registers.de,
        }),
        0x02 => Some(IndirectAccumulatorTransfer::StoreA {
            address: registers.bc,
            data: registers.a,
        }),
        0x12 => Some(IndirectAccumulatorTransfer::StoreA {
            address: registers.de,
            data: registers.a,
        }),
        _ => None,
    }
}

/// Prepared BASE accumulator transfer using the 16-bit immediate address.
///
/// The dispatcher captures the accumulator for stores at opcode SAMPLE; the
/// sequencer retains both operand-fetch and effective-address memory cycles.
pub(crate) enum AbsoluteAccumulatorTransfer {
    LoadA,
    StoreA { data: u8 },
}

/// Prepared BASE transfer between HL and an absolute 16-bit address.
pub(crate) enum AbsoluteHlTransfer {
    LoadHl,
    StoreHl { data: u16 },
}

/// Decode LD HL,(nn) and LD (nn),HL after opcode SAMPLE.
/// Store data is captured here so a suspended operand fetch cannot observe a
/// later accumulator-pair mutation.
pub(crate) fn dispatch_absolute_hl_transfer(
    opcode: u8,
    registers: &Z80Registers,
) -> Option<AbsoluteHlTransfer> {
    match opcode {
        0x2A => Some(AbsoluteHlTransfer::LoadHl),
        0x22 => Some(AbsoluteHlTransfer::StoreHl { data: registers.hl }),
        _ => None,
    }
}

/// Decode LD A,(nn) and LD (nn),A after opcode SAMPLE.
pub(crate) fn dispatch_absolute_accumulator_transfer(
    opcode: u8,
    registers: &Z80Registers,
) -> Option<AbsoluteAccumulatorTransfer> {
    match opcode {
        0x3A => Some(AbsoluteAccumulatorTransfer::LoadA),
        0x32 => Some(AbsoluteAccumulatorTransfer::StoreA { data: registers.a }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AbsoluteAccumulatorTransfer, AbsoluteHlTransfer, dispatch_absolute_accumulator_transfer,
        dispatch_absolute_hl_transfer, dispatch_add_hl_register_pair, dispatch_immediate_alu,
        dispatch_immediate_register_load, dispatch_immediate_register_pair_load,
        dispatch_inc_dec_register, dispatch_inc_dec_register_pair, dispatch_indirect_hl_alu,
        dispatch_register_alu, dispatch_register_transfer,
    };
    use crate::Z80Registers;

    #[test]
    fn relative_branch_dispatch_covers_jr_and_all_four_conditions_without_mutation() {
        use super::{RelativeBranch, dispatch_relative_branch};

        let cases = [
            (0x20, 0x00, true),
            (0x20, 0x40, false),
            (0x28, 0x40, true),
            (0x28, 0x00, false),
            (0x30, 0x00, true),
            (0x30, 0x01, false),
            (0x38, 0x01, true),
            (0x38, 0x00, false),
        ];
        for (opcode, flags, expected_taken) in cases {
            let branch = dispatch_relative_branch(opcode, flags)
                .expect("conditional JR opcode must be classified");
            assert_eq!(
                branch,
                RelativeBranch::Conditional {
                    taken: expected_taken
                },
                "opcode={opcode:#04X} flags={flags:#04X}"
            );
            assert_eq!(branch.is_taken(), expected_taken);
        }
        for flags in [0x00, 0xFF] {
            assert_eq!(
                dispatch_relative_branch(0x18, flags),
                Some(RelativeBranch::Always),
                "unconditional JR ignores flags"
            );
        }
        for opcode in [0x00, 0x10, 0xC3, 0xC2, 0xE9] {
            assert!(
                dispatch_relative_branch(opcode, 0xFF).is_none(),
                "opcode {opcode:#04X} is outside the JR subset"
            );
        }
    }

    #[test]
    fn absolute_accumulator_dispatch_captures_store_data_and_rejects_other_opcodes() {
        let registers = Z80Registers {
            a: 0xA6,
            ..Z80Registers::default()
        };
        assert!(matches!(
            dispatch_absolute_accumulator_transfer(0x3A, &registers),
            Some(AbsoluteAccumulatorTransfer::LoadA)
        ));
        assert!(matches!(
            dispatch_absolute_accumulator_transfer(0x32, &registers),
            Some(AbsoluteAccumulatorTransfer::StoreA { data: 0xA6 })
        ));
        for opcode in [0x00, 0x02, 0x22, 0x2A, 0x77] {
            assert!(
                dispatch_absolute_accumulator_transfer(opcode, &registers).is_none(),
                "opcode {opcode:#04X} is outside the absolute accumulator subset"
            );
        }
        assert_eq!(registers.a, 0xA6, "dispatch must not mutate registers");
    }

    #[test]
    fn absolute_hl_dispatch_captures_store_data_and_rejects_other_opcodes() {
        let registers = Z80Registers {
            hl: 0xBEEF,
            ..Z80Registers::default()
        };
        assert!(matches!(
            dispatch_absolute_hl_transfer(0x2A, &registers),
            Some(AbsoluteHlTransfer::LoadHl)
        ));
        assert!(matches!(
            dispatch_absolute_hl_transfer(0x22, &registers),
            Some(AbsoluteHlTransfer::StoreHl { data: 0xBEEF })
        ));
        for opcode in [0x00, 0x02, 0x21, 0x32, 0x3A, 0x77] {
            assert!(
                dispatch_absolute_hl_transfer(opcode, &registers).is_none(),
                "opcode {opcode:#04X} is outside the absolute HL subset"
            );
        }
        assert_eq!(registers.hl, 0xBEEF, "dispatch must not mutate registers");
    }

    #[test]
    fn pair_inc_dec_dispatch_prepares_all_pairs_without_mutating_state() {
        let cases = [
            (0x03, crate::Z80RegisterPair::BC, 0xFFFF, 0x0000),
            (0x13, crate::Z80RegisterPair::DE, 0x1234, 0x1235),
            (0x23, crate::Z80RegisterPair::HL, 0x0000, 0x0001),
            (0x33, crate::Z80RegisterPair::SP, 0xFFFF, 0x0000),
            (0x0B, crate::Z80RegisterPair::BC, 0x0000, 0xFFFF),
            (0x1B, crate::Z80RegisterPair::DE, 0x1235, 0x1234),
            (0x2B, crate::Z80RegisterPair::HL, 0xFFFF, 0xFFFE),
            (0x3B, crate::Z80RegisterPair::SP, 0x0000, 0xFFFF),
        ];
        for (opcode, pair, original, expected) in cases {
            let mut registers = Z80Registers::default();
            registers.write_register_pair(pair, original);
            let before = registers;
            let prepared = dispatch_inc_dec_register_pair(opcode, &registers, 0xD7)
                .expect("opcode belongs to pair INC/DEC subset");
            assert_eq!(prepared.register_pair, pair, "{opcode:02X}");
            assert_eq!(prepared.original_value, original, "{opcode:02X}");
            assert_eq!(prepared.source_value, None, "{opcode:02X}");
            assert_eq!(prepared.result, expected, "{opcode:02X}");
            assert_eq!(prepared.result_flags, 0xD7, "flags are preserved");
            assert_eq!(registers, before, "dispatch must not commit early");
        }
        let registers = Z80Registers::default();
        assert!(dispatch_inc_dec_register_pair(0x09, &registers, 0).is_none());
    }

    #[test]
    fn add_hl_pair_dispatch_prepares_result_flags_and_preserves_registers() {
        let cases = [
            (
                0x09,
                crate::Z80RegisterPair::BC,
                0x0FFF,
                0x0001,
                0x1000,
                0x10,
            ),
            (
                0x19,
                crate::Z80RegisterPair::DE,
                0xFFFF,
                0x0001,
                0x0000,
                0x11,
            ),
            (
                0x29,
                crate::Z80RegisterPair::HL,
                0x1234,
                0x1234,
                0x2468,
                0x00,
            ),
            (
                0x39,
                crate::Z80RegisterPair::SP,
                0x7FFF,
                0x0001,
                0x8000,
                0x10,
            ),
        ];
        for (opcode, pair, lhs, rhs, expected, expected_flags) in cases {
            let mut registers = Z80Registers {
                hl: lhs,
                ..Z80Registers::default()
            };
            registers.write_register_pair(pair, rhs);
            let before = registers;
            let prepared = dispatch_add_hl_register_pair(opcode, &registers, 0xC4)
                .expect("opcode belongs to ADD HL,rr subset");
            assert_eq!(prepared.register_pair, pair, "{opcode:02X}");
            assert_eq!(prepared.original_value, lhs, "{opcode:02X}");
            assert_eq!(prepared.source_value, Some(rhs), "{opcode:02X}");
            assert_eq!(prepared.result, expected, "{opcode:02X}");
            assert_eq!(
                prepared.result_flags,
                expected_flags | 0xC4 | (((expected >> 8) as u8) & 0x28),
                "{opcode:02X}"
            );
            assert_eq!(registers, before, "dispatch must not commit early");
        }
        assert!(dispatch_add_hl_register_pair(0x08, &Z80Registers::default(), 0).is_none());
    }

    #[test]
    fn immediate_register_load_dispatch_covers_all_targets() {
        let cases = [
            (0x06, crate::Z80Register8::B),
            (0x0E, crate::Z80Register8::C),
            (0x16, crate::Z80Register8::D),
            (0x1E, crate::Z80Register8::E),
            (0x26, crate::Z80Register8::H),
            (0x2E, crate::Z80Register8::L),
            (0x3E, crate::Z80Register8::A),
        ];
        for (opcode, register) in cases {
            let mut registers = Z80Registers::default();
            assert!(dispatch_immediate_register_load(
                opcode,
                0xA5,
                &mut registers
            ));
            assert_eq!(registers.read_register8(register), 0xA5, "{opcode:02X}");
        }
        let mut registers = Z80Registers::default();
        let before = registers;
        assert!(!dispatch_immediate_register_load(
            0x36,
            0xA5,
            &mut registers
        ));
        assert_eq!(registers, before);
    }

    #[test]
    fn immediate_register_pair_load_dispatch_uses_little_endian_sample_order() {
        let cases = [
            (crate::Z80RegisterPair::BC, 0x1234),
            (crate::Z80RegisterPair::DE, 0x5678),
            (crate::Z80RegisterPair::HL, 0x9ABC),
            (crate::Z80RegisterPair::SP, 0xDEF0),
        ];
        for (pair, expected) in cases {
            let mut registers = Z80Registers::default();
            dispatch_immediate_register_pair_load(
                pair,
                expected as u8,
                (expected >> 8) as u8,
                &mut registers,
            );
            assert_eq!(registers.read_register_pair(pair), expected);
        }
    }

    #[test]
    fn indirect_accumulator_dispatch_prepares_bc_de_loads_and_stores_without_mutation() {
        use super::{IndirectAccumulatorTransfer, dispatch_indirect_accumulator_transfer};

        let registers = Z80Registers {
            a: 0xA6,
            bc: 0x1234,
            de: 0x5678,
            ..Z80Registers::default()
        };
        for (opcode, expected_address) in [(0x0A, 0x1234), (0x1A, 0x5678)] {
            match dispatch_indirect_accumulator_transfer(opcode, &registers)
                .expect("supported indirect load")
            {
                IndirectAccumulatorTransfer::LoadA { address } => {
                    assert_eq!(address, expected_address, "{opcode:02X}");
                }
                IndirectAccumulatorTransfer::StoreA { .. } => {
                    panic!("load opcode decoded as store: {opcode:02X}");
                }
            }
        }
        for (opcode, expected_address) in [(0x02, 0x1234), (0x12, 0x5678)] {
            match dispatch_indirect_accumulator_transfer(opcode, &registers)
                .expect("supported indirect store")
            {
                IndirectAccumulatorTransfer::StoreA { address, data } => {
                    assert_eq!(address, expected_address, "{opcode:02X}");
                    assert_eq!(data, 0xA6, "{opcode:02X}");
                }
                IndirectAccumulatorTransfer::LoadA { .. } => {
                    panic!("store opcode decoded as load: {opcode:02X}");
                }
            }
        }
        for opcode in [0x00, 0x22, 0x32, 0x77, 0x7E] {
            assert!(dispatch_indirect_accumulator_transfer(opcode, &registers).is_none());
        }
        assert_eq!(registers.a, 0xA6);
        assert_eq!(registers.bc, 0x1234);
        assert_eq!(registers.de, 0x5678);
    }

    #[test]
    fn register_transfer_dispatch_covers_all_register_pairs() {
        let fields = [0_u8, 1, 2, 3, 4, 5, 7];
        for destination in fields {
            for source in fields {
                let opcode = 0x40 | (destination << 3) | source;
                let mut registers = Z80Registers {
                    a: 0xA7,
                    bc: 0x1234,
                    de: 0x5678,
                    hl: 0x9ABC,
                    ..Z80Registers::default()
                };
                let original_pc = registers.pc;
                let source_value = registers.read_register8(
                    crate::Z80Register8::from_opcode_field(source).expect("register source"),
                );
                assert!(
                    dispatch_register_transfer(opcode, &mut registers),
                    "{opcode:02X}"
                );
                assert_eq!(
                    registers.read_register8(
                        crate::Z80Register8::from_opcode_field(destination)
                            .expect("register destination"),
                    ),
                    source_value,
                    "{opcode:02X}"
                );
                assert_eq!(registers.pc, original_pc, "sequencer owns PC");
            }
        }
    }

    #[test]
    fn register_transfer_dispatch_rejects_halt_and_memory_operands() {
        for opcode in [0x46, 0x70, 0x76, 0x7E] {
            let mut registers = Z80Registers {
                a: 0xA5,
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                ..Z80Registers::default()
            };
            let before = registers;
            assert!(
                !dispatch_register_transfer(opcode, &mut registers),
                "{opcode:02X}"
            );
            assert_eq!(registers, before, "{opcode:02X}");
        }
    }

    #[test]
    fn register_alu_dispatch_matches_all_eight_operation_groups() {
        let cases = [
            (0x80, 0x42), // ADD A,B
            (0x88, 0x43), // ADC A,B
            (0x90, 0x24), // SUB B
            (0x98, 0x23), // SBC A,B
            (0xA0, 0x03), // AND B
            (0xA8, 0x3C), // XOR B
            (0xB0, 0x3F), // OR B
            (0xB8, 0x33), // CP B preserves A
        ];

        for (opcode, expected_a) in cases {
            let mut registers = Z80Registers {
                a: 0x33,
                bc: 0x0F00,
                ..Z80Registers::default()
            };
            let flags = dispatch_register_alu(opcode, &mut registers, 0x01)
                .expect("opcode belongs to register ALU subset");

            assert_eq!(registers.a, expected_a, "opcode {opcode:#04X}");
            if opcode == 0xB8 {
                assert_ne!(flags & 0x02, 0, "CP must set N");
            }
        }
    }

    #[test]
    fn immediate_and_indirect_alu_dispatch_cover_all_eight_operation_groups() {
        let cases = [
            (0xC6, 0x86, 0x42), // ADD
            (0xCE, 0x8E, 0x43), // ADC
            (0xD6, 0x96, 0x24), // SUB
            (0xDE, 0x9E, 0x23), // SBC
            (0xE6, 0xA6, 0x03), // AND
            (0xEE, 0xAE, 0x3C), // XOR
            (0xF6, 0xB6, 0x3F), // OR
            (0xFE, 0xBE, 0x33), // CP preserves A
        ];

        for (immediate_opcode, indirect_opcode, expected_a) in cases {
            let immediate = dispatch_immediate_alu(immediate_opcode, 0x33, 0x01, 0x0F)
                .expect("immediate opcode belongs to ALU subset");
            let indirect = dispatch_indirect_hl_alu(indirect_opcode, 0x33, 0x01, 0x0F)
                .expect("(HL) opcode belongs to ALU subset");

            assert_eq!(immediate.accumulator.unwrap_or(0x33), expected_a);
            assert_eq!(indirect.accumulator.unwrap_or(0x33), expected_a);
            assert_eq!(immediate.flags, indirect.flags);

            if immediate_opcode == 0xFE {
                assert_eq!(immediate.accumulator, None);
                assert_ne!(immediate.flags & 0x02, 0, "CP must set N");
            }
        }
    }

    #[test]
    fn immediate_and_indirect_alu_dispatch_reject_other_opcodes() {
        assert_eq!(dispatch_immediate_alu(0xC5, 0x12, 0xA5, 0x34), None);
        assert_eq!(dispatch_indirect_hl_alu(0x85, 0x12, 0xA5, 0x34), None);
    }

    #[test]
    fn inc_dec_register_dispatch_covers_all_seven_registers_and_preserves_carry() {
        let increment_opcodes = [0x04, 0x0C, 0x14, 0x1C, 0x24, 0x2C, 0x3C];
        let decrement_opcodes = [0x05, 0x0D, 0x15, 0x1D, 0x25, 0x2D, 0x3D];

        for (inc_opcode, dec_opcode) in increment_opcodes.into_iter().zip(decrement_opcodes) {
            let register = crate::Z80Register8::from_opcode_field((inc_opcode >> 3) & 0x07)
                .expect("register opcode must not select (HL)");
            let mut registers = Z80Registers {
                pc: 0x1234,
                a: 0x7F,
                bc: 0x7F7F,
                de: 0x7F7F,
                hl: 0x7F7F,
                ..Z80Registers::default()
            };

            let inc_flags = dispatch_inc_dec_register(inc_opcode, &mut registers, 0x29)
                .expect("INC register opcode belongs to subset");
            assert_eq!(registers.read_register8(register), 0x80);
            assert_eq!(inc_flags & 0x01, 0x01, "INC preserves carry");
            assert_ne!(inc_flags & 0x04, 0, "INC 7F sets overflow");
            assert_eq!(inc_flags & 0x02, 0, "INC clears N");
            assert_eq!(registers.pc, 0x1234, "dispatch does not own PC");

            registers.write_register8(register, 0x80);
            let dec_flags = dispatch_inc_dec_register(dec_opcode, &mut registers, 0x29)
                .expect("DEC register opcode belongs to subset");
            assert_eq!(registers.read_register8(register), 0x7F);
            assert_eq!(dec_flags & 0x01, 0x01, "DEC preserves carry");
            assert_ne!(dec_flags & 0x04, 0, "DEC 80 sets overflow");
            assert_ne!(dec_flags & 0x02, 0, "DEC sets N");
            assert_eq!(registers.pc, 0x1234, "dispatch does not own PC");
        }
    }

    #[test]
    fn inc_dec_register_dispatch_rejects_memory_and_unrelated_opcodes() {
        let mut registers = Z80Registers {
            a: 0x5A,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
            ..Z80Registers::default()
        };
        let before = registers;
        for opcode in [0x34, 0x35, 0x03, 0xC5, 0x76] {
            assert_eq!(
                dispatch_inc_dec_register(opcode, &mut registers, 0xA5),
                None,
                "opcode {opcode:#04X} is outside register INC/DEC subset"
            );
            assert_eq!(registers, before);
        }
    }

    #[test]
    fn register_alu_dispatch_rejects_non_alu_opcodes_without_mutation() {
        let mut registers = Z80Registers {
            a: 0x5A,
            bc: 0x1234,
            ..Z80Registers::default()
        };
        let before = registers;
        assert_eq!(dispatch_register_alu(0x76, &mut registers, 0xA5), None);
        assert_eq!(registers, before);
    }
}
