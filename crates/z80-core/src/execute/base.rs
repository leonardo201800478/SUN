//! Direct BASE-family instruction dispatch after the terminal opcode SAMPLE.
//!
//! The executor owns CPU-local instruction selection and effects for the
//! register-only slice and the relative-branch displacement request. The
//! sequencer/bus adapter continue to own the real memory transaction and
//! all granted T-state timing.

use crate::{
    Execution, InternalTStatePhase, InternalTStateState, M1Phase, M1Prefix, M1Purpose, M1State,
    MemoryReadPhase, MemoryReadPurpose, MemoryReadState, MemoryWritePhase, MemoryWritePurpose,
    MemoryWriteState, RetCcNotTakenState, RetCcTakenPreReadState, Z80, Z80Error,
};

/// Execute the direct BASE subset after M1 T4 SAMPLE.
///
/// The subset contains CPU-local register/ALU operations, accumulator flag
/// operations, control-flow dispatch, and preparation of existing typed memory
/// transactions. Other BASE instructions retain their established paths.
#[inline]
pub(crate) fn dispatch_m1_t4(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
    advance_pc: bool,
) -> Result<bool, Z80Error> {
    // IM 0 supplies an opcode during INTACK rather than a memory M1 fetch.
    // Keep every injected opcode on the established interrupt-handoff path.
    if !advance_pc {
        return Ok(false);
    }

    // Fast O(1) rejection for BASE opcodes handled outside this executor
    // (NOP, DJNZ, (HL) memory/ALU/INC/DEC, PUSH/POP/RST/EX(SP),HL/LD SP,HL/IN/OUT, prefixes).
    match opcode {
        0x00
        | 0x10
        | 0x34..=0x36
        | 0x46
        | 0x4E
        | 0x56
        | 0x5E
        | 0x66
        | 0x6E
        | 0x70..=0x77
        | 0x7E
        | 0x86
        | 0x8E
        | 0x96
        | 0x9E
        | 0xA6
        | 0xAE
        | 0xB6
        | 0xBE
        | 0xC1
        | 0xC5..=0xC7
        | 0xCB
        | 0xCE
        | 0xCF
        | 0xD1
        | 0xD3
        | 0xD5..=0xD7
        | 0xDB
        | 0xDD..=0xDF
        | 0xE1
        | 0xE3
        | 0xE5..=0xE7
        | 0xED..=0xEF
        | 0xF1
        | 0xF5..=0xF7
        | 0xF9
        | 0xFD..=0xFF => return Ok(false),
        _ => {}
    }

    if m1.prefix != M1Prefix::Base
        || m1.purpose != M1Purpose::OpcodeFetch
        || m1.phase != M1Phase::T4
        || m1.opcode != Some(opcode)
        || cpu.registers.pc != m1.address
        || next_pc != m1.address.wrapping_add(1)
        || m1.transaction_id.checked_add(1) != Some(m1.operand_transaction_id)
        || m1.transaction_id.checked_add(2) != Some(cpu.next_transaction_id)
    {
        return Err(Z80Error::InvalidSnapshot);
    }

    match opcode {
        // LD r,r' (register-only, excluding (HL) and HALT which were rejected above)
        0x40..=0x7F => {
            if !crate::base::dispatch_register_transfer(opcode, &mut cpu.registers) {
                return Err(Z80Error::InvalidSnapshot);
            }
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // ALU A,r (register-only, excluding (HL) which was rejected above)
        0x80..=0xBF => {
            let flags = crate::base::dispatch_register_alu(
                opcode,
                &mut cpu.registers,
                cpu.architectural_state.f,
            )
            .ok_or(Z80Error::InvalidSnapshot)?;
            cpu.write_flags(flags);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // INC/DEC r (register-only)
        0x04 | 0x05 | 0x0C | 0x0D | 0x14 | 0x15 | 0x1C | 0x1D | 0x24 | 0x25 | 0x2C | 0x2D
        | 0x3C | 0x3D => {
            let flags = crate::base::dispatch_inc_dec_register(
                opcode,
                &mut cpu.registers,
                cpu.architectural_state.f,
            )
            .ok_or(Z80Error::InvalidSnapshot)?;
            cpu.write_flags(flags);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // LD r,n (register-only)
        0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x3E => {
            let register = crate::base_decode::immediate_load_register(opcode)
                .ok_or(Z80Error::InvalidSnapshot)?;
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::LoadRegisterImmediate(register),
            });
            Ok(true)
        }
        // LD dd,nn
        0x01 | 0x11 | 0x21 | 0x31 => {
            let register = crate::base_decode::immediate_load_register_pair(opcode)
                .ok_or(Z80Error::InvalidSnapshot)?;
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::LoadRegisterPairImmediateLow(register),
            });
            Ok(true)
        }
        // JR e / JR cc,e
        0x18 | 0x20 | 0x28 | 0x30 | 0x38 => {
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::RelativeJumpDisplacement {
                    instruction_address: m1.address,
                    opcode,
                    previous_flags: cpu.architectural_state.f,
                    m1_transaction_id: m1.transaction_id,
                    refresh_after_m1: m1.refresh_after_m1,
                },
            });
            Ok(true)
        }
        // JP nn / JP cc,nn
        0xC3 | 0xC2 | 0xCA | 0xD2 | 0xDA | 0xE2 | 0xEA | 0xF2 | 0xFA => {
            let condition_taken = opcode == 0xC3
                || crate::base_decode::jump_condition(opcode, cpu.architectural_state.f)
                    == Some(true);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::JumpImmediateLow {
                    instruction_address: m1.address,
                    opcode,
                    condition_taken,
                },
            });
            Ok(true)
        }
        // CALL nn / CALL cc,nn
        0xCD | 0xC4 | 0xCC | 0xD4 | 0xDC | 0xE4 | 0xEC | 0xF4 | 0xFC => {
            let condition_taken = opcode == 0xCD
                || crate::base_decode::jump_condition(opcode, cpu.architectural_state.f)
                    == Some(true);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::CallAddressLow {
                    opcode,
                    condition_taken,
                    instruction_address: m1.address,
                    original_sp: cpu.registers.sp,
                    previous_flags: cpu.architectural_state.f,
                    m1_transaction_id: m1.transaction_id,
                    refresh_after_m1: m1.refresh_after_m1,
                },
            });
            Ok(true)
        }
        // RET / RET cc
        0xC9 | 0xC0 | 0xC8 | 0xD0 | 0xD8 | 0xE0 | 0xE8 | 0xF0 | 0xF8 => {
            let original_sp = cpu.registers.sp;
            let previous_flags = cpu.architectural_state.f;
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;

            if opcode != 0xC9 {
                let condition_taken = crate::base_decode::jump_condition(opcode, previous_flags)
                    .ok_or(Z80Error::InvalidSnapshot)?;
                cpu.execution = if condition_taken {
                    Execution::RetCcTakenPreRead(RetCcTakenPreReadState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        original_sp,
                        previous_flags,
                        refresh_after_m1: m1.refresh_after_m1,
                    })
                } else {
                    Execution::RetCcNotTaken(RetCcNotTakenState {
                        transaction_id: m1.transaction_id,
                        instruction_address: m1.address,
                        opcode,
                        original_sp,
                        previous_flags,
                        refresh_after_m1: m1.refresh_after_m1,
                    })
                };
                return Ok(true);
            }

            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: original_sp,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::ReturnLow {
                    opcode,
                    prefix: M1Prefix::Base,
                    instruction_address: m1.address,
                    original_sp,
                    previous_flags,
                    m1_transaction_id: m1.transaction_id,
                    refresh_after_m1: m1.refresh_after_m1,
                },
            });
            Ok(true)
        }
        // JP (HL)
        0xE9 => {
            cpu.registers.pc = cpu.registers.hl;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // INC/DEC ss and ADD HL,ss
        0x03 | 0x0B | 0x13 | 0x1B | 0x23 | 0x2B | 0x33 | 0x3B | 0x09 | 0x19 | 0x29 | 0x39 => {
            let previous_flags = cpu.architectural_state.f;
            let prepared =
                crate::base::dispatch_inc_dec_register_pair(opcode, &cpu.registers, previous_flags)
                    .or_else(|| {
                        crate::base::dispatch_add_hl_register_pair(
                            opcode,
                            &cpu.registers,
                            previous_flags,
                        )
                    })
                    .ok_or(Z80Error::InvalidSnapshot)?;
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InternalTState(InternalTStateState {
                transaction_id: m1.transaction_id,
                instruction_address: m1.address,
                opcode,
                register_pair: prepared.register_pair,
                index_target: None,
                source_is_index: false,
                original_value: prepared.original_value,
                source_value: prepared.source_value,
                result: prepared.result,
                previous_flags,
                result_flags: prepared.result_flags,
                refresh_after_m1: m1.refresh_after_m1,
                phase: InternalTStatePhase::T5,
            });
            Ok(true)
        }
        // RLCA / RRCA / RLA / RRA
        0x07 | 0x0F | 0x17 | 0x1F => {
            let carry_in = cpu.architectural_state.f & 0x01;
            let accumulator = cpu.registers.a;
            let (result, carry_out) = match opcode {
                0x07 => (accumulator.rotate_left(1), accumulator >> 7),
                0x0F => (accumulator.rotate_right(1), accumulator & 0x01),
                0x17 => ((accumulator << 1) | carry_in, accumulator >> 7),
                _ => ((accumulator >> 1) | (carry_in << 7), accumulator & 0x01),
            };
            cpu.registers.a = result;
            cpu.write_flags((cpu.architectural_state.f & 0xC4) | (result & 0x28) | carry_out);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // EX AF,AF' / EXX / EX DE,HL
        0x08 => {
            core::mem::swap(
                &mut cpu.registers.a,
                &mut cpu.architectural_state.alternate.a,
            );
            core::mem::swap(
                &mut cpu.architectural_state.f,
                &mut cpu.architectural_state.alternate.f,
            );
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        0xD9 => {
            core::mem::swap(
                &mut cpu.registers.bc,
                &mut cpu.architectural_state.alternate.bc,
            );
            core::mem::swap(
                &mut cpu.registers.de,
                &mut cpu.architectural_state.alternate.de,
            );
            core::mem::swap(
                &mut cpu.registers.hl,
                &mut cpu.architectural_state.alternate.hl,
            );
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        0xEB => {
            core::mem::swap(&mut cpu.registers.de, &mut cpu.registers.hl);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // DI / EI
        0xF3 | 0xFB => {
            let enabled = opcode == 0xFB;
            cpu.architectural_state.iff1 = enabled;
            cpu.architectural_state.iff2 = enabled;
            cpu.architectural_state.ei_delay = enabled;
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // DAA / CPL / SCF / CCF
        0x27 => {
            let previous_flags = cpu.architectural_state.f;
            let (accumulator, flags) = crate::alu8::decimal_adjust(cpu.registers.a, previous_flags);
            cpu.registers.a = accumulator;
            cpu.write_flags(flags);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        0x2F => {
            let previous_flags = cpu.architectural_state.f;
            let result = !cpu.registers.a;
            cpu.registers.a = result;
            cpu.write_flags((previous_flags & 0xC5) | (result & 0x28) | 0x12);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        0x37 | 0x3F => {
            let previous_flags = cpu.architectural_state.f;
            let undocumented_xy = cpu
                .architectural_state
                .q_previous
                .map_or(previous_flags & 0x28, |q_previous| {
                    (cpu.registers.a | (q_previous ^ previous_flags)) & 0x28
                });
            let flags = if opcode == 0x37 {
                (previous_flags & 0xC4) | undocumented_xy | 0x01
            } else {
                let previous_carry = previous_flags & 0x01;
                (previous_flags & 0xC4)
                    | undocumented_xy
                    | ((previous_carry ^ 0x01) | (previous_carry << 4))
            };
            cpu.write_flags(flags);
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::InstructionBoundary { opcode };
            Ok(true)
        }
        // LD A,(nn) / LD (nn),A
        0x32 | 0x3A => {
            let purpose = if opcode == 0x3A {
                MemoryReadPurpose::LoadAAbsoluteAddressLow
            } else {
                MemoryReadPurpose::StoreAAbsoluteAddressLow {
                    data: cpu.registers.a,
                }
            };
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose,
            });
            Ok(true)
        }
        // LD HL,(nn) / LD (nn),HL
        0x22 | 0x2A => {
            let purpose = if opcode == 0x2A {
                MemoryReadPurpose::LoadHlAbsoluteAddressLow
            } else {
                MemoryReadPurpose::StoreHlAbsoluteAddressLow {
                    data: cpu.registers.hl,
                }
            };
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address: next_pc,
                phase: MemoryReadPhase::T1,
                purpose,
            });
            Ok(true)
        }
        // LD A,(BC) / LD A,(DE)
        0x0A | 0x1A => {
            let (address, purpose) = if opcode == 0x0A {
                (cpu.registers.bc, MemoryReadPurpose::LoadAIndirectBc)
            } else {
                (cpu.registers.de, MemoryReadPurpose::LoadAIndirectDe)
            };
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryRead(MemoryReadState {
                transaction_id: m1.operand_transaction_id,
                address,
                phase: MemoryReadPhase::T1,
                purpose,
            });
            Ok(true)
        }
        // LD (BC),A / LD (DE),A
        0x02 | 0x12 => {
            let (address, purpose) = if opcode == 0x02 {
                (cpu.registers.bc, MemoryWritePurpose::StoreAIndirectBc)
            } else {
                (cpu.registers.de, MemoryWritePurpose::StoreAIndirectDe)
            };
            cpu.registers.pc = next_pc;
            cpu.registers.r = m1.refresh_after_m1;
            cpu.execution = Execution::MemoryWrite(MemoryWriteState {
                transaction_id: m1.operand_transaction_id,
                address,
                data: cpu.registers.a,
                phase: MemoryWritePhase::T1,
                purpose,
            });
            Ok(true)
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::dispatch_m1_t4;
    use crate::{
        Execution, InternalTStatePhase, M1Phase, M1Prefix, M1Purpose, M1State, MemoryReadPhase,
        MemoryReadPurpose, MemoryReadState, MemoryWritePhase, MemoryWritePurpose,
        RetCcNotTakenState, RetCcTakenPreReadState, Z80, Z80ArchitecturalState, Z80Error,
        Z80Registers,
    };

    fn sampled_base_m1(opcode: u8) -> M1State {
        M1State {
            transaction_id: 1,
            operand_transaction_id: 2,
            address: 0x4000,
            refresh_address: 0x4082,
            refresh_after_m1: 0x82,
            phase: M1Phase::T4,
            opcode: Some(opcode),
            prefix: M1Prefix::Base,
            purpose: M1Purpose::OpcodeFetch,
        }
    }

    fn cpu_with_registers(registers: Z80Registers, flags: u8) -> Z80 {
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.f = flags;
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x4000,
                r: 0x81,
                ..registers
            },
            architectural_state,
            7,
            3,
        );
        cpu.next_transaction_id = 3;
        cpu
    }

    #[test]
    fn base_register_executor_commits_ld_inc_and_alu_without_changing_timing() {
        let mut load = cpu_with_registers(
            Z80Registers {
                bc: 0x12A5,
                ..Z80Registers::default()
            },
            0xD3,
        );
        assert_eq!(
            dispatch_m1_t4(&mut load, sampled_base_m1(0x41), 0x41, 0x4001, true),
            Ok(true)
        );
        assert_eq!(load.registers.bc, 0xA5A5);
        assert_eq!(load.architectural_state.f, 0xD3);
        assert_eq!(load.registers.pc, 0x4001);
        assert_eq!(load.registers.r, 0x82);
        assert_eq!(load.next_transaction_id, 3);
        assert_eq!(
            load.execution,
            Execution::InstructionBoundary { opcode: 0x41 }
        );

        let mut increment = cpu_with_registers(
            Z80Registers {
                bc: 0x7F00,
                ..Z80Registers::default()
            },
            0x01,
        );
        assert_eq!(
            dispatch_m1_t4(&mut increment, sampled_base_m1(0x04), 0x04, 0x4001, true),
            Ok(true)
        );
        assert_eq!(increment.registers.bc, 0x8000);
        assert_eq!(increment.architectural_state.f, 0x95);
        assert_eq!(
            increment.execution,
            Execution::InstructionBoundary { opcode: 0x04 }
        );

        let mut add = cpu_with_registers(
            Z80Registers {
                a: 0x7F,
                bc: 0x0001,
                ..Z80Registers::default()
            },
            0xFF,
        );
        assert_eq!(
            dispatch_m1_t4(&mut add, sampled_base_m1(0x81), 0x81, 0x4001, true),
            Ok(true)
        );
        assert_eq!(add.registers.a, 0x80);
        // F3/F5 are copied from the ALU result (0x80).
        assert_eq!(add.architectural_state.f, 0x94);
        assert_eq!(
            add.execution,
            Execution::InstructionBoundary { opcode: 0x81 }
        );
    }

    #[test]
    fn base_immediate_register_load_dispatch_prepares_existing_operand_reads() {
        use crate::Z80Register8;

        let cases = [
            (0x06, Z80Register8::B),
            (0x0E, Z80Register8::C),
            (0x16, Z80Register8::D),
            (0x1E, Z80Register8::E),
            (0x26, Z80Register8::H),
            (0x2E, Z80Register8::L),
            (0x3E, Z80Register8::A),
        ];

        for (opcode, register) in cases {
            let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::MemoryRead(state) = cpu.execution else {
                panic!("LD r,n must prepare the existing operand read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.address, 0x4001);
            assert_eq!(state.phase, crate::MemoryReadPhase::T1);
            assert_eq!(
                state.purpose,
                crate::MemoryReadPurpose::LoadRegisterImmediate(register)
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, 0xA5);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_immediate_register_load_rejects_memory_form_and_invalid_context_atomically() {
        let mut cpu = cpu_with_registers(Z80Registers::default(), 0x5A);
        let before = cpu;
        assert_eq!(
            dispatch_m1_t4(&mut cpu, sampled_base_m1(0x36), 0x36, 0x4001, true),
            Ok(false)
        );
        assert_eq!(cpu, before);

        let mut invalid_m1 = sampled_base_m1(0x06);
        invalid_m1.phase = M1Phase::T3;
        assert_eq!(
            dispatch_m1_t4(&mut cpu, invalid_m1, 0x06, 0x4001, true),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu, before);
    }

    #[test]
    fn base_immediate_register_load_dispatch_leaves_im0_handoff_to_existing_path() {
        let mut cpu = cpu_with_registers(
            Z80Registers {
                pc: 0x4567,
                ..Z80Registers::default()
            },
            0xA5,
        );
        let before = cpu;
        let mut injected_m1 = sampled_base_m1(0x3E);
        injected_m1.address = 0x4566;

        assert_eq!(
            dispatch_m1_t4(&mut cpu, injected_m1, 0x3E, 0x4567, false),
            Ok(false)
        );
        assert_eq!(cpu, before);
    }

    #[test]
    fn base_bc_de_indirect_accumulator_transfers_prepare_real_bus_cycles() {
        let cases = [(0x0A, true), (0x1A, true), (0x02, false), (0x12, false)];

        for (opcode, is_load) in cases {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    a: 0xA6,
                    bc: 0x1234,
                    de: 0x5678,
                    ..Z80Registers::default()
                },
                0xD5,
            );
            let expected_address = match opcode {
                0x0A | 0x02 => 0x1234,
                _ => 0x5678,
            };
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            if is_load {
                let Execution::MemoryRead(state) = cpu.execution else {
                    panic!("LD A,(BC/DE) must prepare a real memory read");
                };
                assert_eq!(state.transaction_id, 2);
                assert_eq!(state.address, expected_address);
                assert_eq!(state.phase, MemoryReadPhase::T1);
                assert_eq!(
                    state.purpose,
                    if opcode == 0x0A {
                        MemoryReadPurpose::LoadAIndirectBc
                    } else {
                        MemoryReadPurpose::LoadAIndirectDe
                    }
                );
            } else {
                let Execution::MemoryWrite(state) = cpu.execution else {
                    panic!("LD (BC/DE),A must prepare a real memory write");
                };
                assert_eq!(state.transaction_id, 2);
                assert_eq!(state.address, expected_address);
                assert_eq!(state.data, 0xA6);
                assert_eq!(state.phase, MemoryWritePhase::T1);
                assert_eq!(
                    state.purpose,
                    if opcode == 0x02 {
                        MemoryWritePurpose::StoreAIndirectBc
                    } else {
                        MemoryWritePurpose::StoreAIndirectDe
                    }
                );
            }
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, 0xD5);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_absolute_accumulator_transfers_prepare_address_operand_reads() {
        let cases = [(0x3A, true), (0x32, false)];

        for (opcode, is_load) in cases {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    a: 0xA6,
                    ..Z80Registers::default()
                },
                0xD5,
            );
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::MemoryRead(state) = cpu.execution else {
                panic!("LD A,(nn) and LD (nn),A must begin with the low address-byte read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.address, 0x4001);
            assert_eq!(state.phase, MemoryReadPhase::T1);
            assert_eq!(
                state.purpose,
                if is_load {
                    MemoryReadPurpose::LoadAAbsoluteAddressLow
                } else {
                    MemoryReadPurpose::StoreAAbsoluteAddressLow { data: 0xA6 }
                }
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, 0xD5);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_absolute_hl_transfers_prepare_address_operand_reads() {
        let cases = [(0x2A, true), (0x22, false)];

        for (opcode, is_load) in cases {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    hl: 0xBEEF,
                    ..Z80Registers::default()
                },
                0xD5,
            );
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::MemoryRead(state) = cpu.execution else {
                panic!("LD HL,(nn) and LD (nn),HL must begin with the low address-byte read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.address, 0x4001);
            assert_eq!(state.phase, MemoryReadPhase::T1);
            assert_eq!(
                state.purpose,
                if is_load {
                    MemoryReadPurpose::LoadHlAbsoluteAddressLow
                } else {
                    MemoryReadPurpose::StoreHlAbsoluteAddressLow { data: 0xBEEF }
                }
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, 0xD5);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_absolute_hl_transfers_leave_im0_handoff_untouched() {
        for opcode in [0x2A, 0x22] {
            let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
            let before = cpu;
            let mut injected_m1 = sampled_base_m1(opcode);
            injected_m1.address = 0x4566;
            assert_eq!(
                dispatch_m1_t4(&mut cpu, injected_m1, opcode, 0x4567, false),
                Ok(false),
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu, before, "opcode {opcode:#04X}");
        }
    }

    #[test]
    fn base_absolute_accumulator_transfers_leave_im0_handoff_untouched() {
        for opcode in [0x3A, 0x32] {
            let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
            let before = cpu;
            let mut injected_m1 = sampled_base_m1(opcode);
            injected_m1.address = 0x4566;
            assert_eq!(
                dispatch_m1_t4(&mut cpu, injected_m1, opcode, 0x4567, false),
                Ok(false),
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu, before, "opcode {opcode:#04X}");
        }
    }

    #[test]
    fn base_bc_de_indirect_accumulator_transfers_leave_im0_handoff_untouched() {
        for opcode in [0x0A, 0x1A, 0x02, 0x12] {
            let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
            let before = cpu;
            let mut injected_m1 = sampled_base_m1(opcode);
            injected_m1.address = 0x4566;
            assert_eq!(
                dispatch_m1_t4(&mut cpu, injected_m1, opcode, 0x4567, false),
                Ok(false),
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu, before, "opcode {opcode:#04X}");
        }
    }

    #[test]
    fn base_immediate_register_pair_load_dispatch_prepares_existing_operand_reads() {
        use crate::Z80RegisterPair;

        let cases = [
            (0x01, Z80RegisterPair::BC),
            (0x11, Z80RegisterPair::DE),
            (0x21, Z80RegisterPair::HL),
            (0x31, Z80RegisterPair::SP),
        ];

        for (opcode, register) in cases {
            let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::MemoryRead(state) = cpu.execution else {
                panic!("LD rr,nn must prepare the existing low-byte operand read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.address, 0x4001);
            assert_eq!(state.phase, crate::MemoryReadPhase::T1);
            assert_eq!(
                state.purpose,
                crate::MemoryReadPurpose::LoadRegisterPairImmediateLow(register)
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, 0xA5);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_immediate_register_pair_load_dispatch_leaves_im0_handoff_to_existing_path() {
        let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
        let before = cpu;
        let mut injected_m1 = sampled_base_m1(0x21);
        injected_m1.address = 0x4566;

        assert_eq!(
            dispatch_m1_t4(&mut cpu, injected_m1, 0x21, 0x4567, false),
            Ok(false)
        );
        assert_eq!(cpu, before);
    }

    #[test]
    fn base_16bit_pair_executor_prepares_internal_tstate_and_snapshot_round_trips() {
        use crate::Z80RegisterPair;

        let cases = [
            (0x03, Z80RegisterPair::BC, 0xFFFF, None, 0x0000),
            (0x0B, Z80RegisterPair::BC, 0x0000, None, 0xFFFF),
            (0x13, Z80RegisterPair::DE, 0x7FFF, None, 0x8000),
            (0x1B, Z80RegisterPair::DE, 0x8000, None, 0x7FFF),
            (0x23, Z80RegisterPair::HL, 0xFFFF, None, 0x0000),
            (0x2B, Z80RegisterPair::HL, 0x0000, None, 0xFFFF),
            (0x33, Z80RegisterPair::SP, 0x1234, None, 0x1235),
            (0x3B, Z80RegisterPair::SP, 0x1234, None, 0x1233),
            (0x09, Z80RegisterPair::BC, 0x0FFF, Some(0x0001), 0x1000),
            (0x19, Z80RegisterPair::DE, 0xFFFF, Some(0x0001), 0x0000),
            (0x29, Z80RegisterPair::HL, 0x8000, Some(0x8000), 0x0000),
            (0x39, Z80RegisterPair::SP, 0x0001, Some(0x0001), 0x0002),
        ];
        for (opcode, pair, original, source, expected) in cases {
            let mut registers = Z80Registers::default();
            if let Some(source_value) = source {
                registers.hl = original;
                registers.write_register_pair(pair, source_value);
            } else {
                registers.write_register_pair(pair, original);
            }
            let mut cpu = cpu_with_registers(registers, 0xA5);
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::InternalTState(state) = cpu.execution else {
                panic!("16-bit pair operation must prepare an internal T-state");
            };
            assert_eq!(state.phase, InternalTStatePhase::T5);
            assert_eq!(state.result, expected, "opcode {opcode:#04X}");
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            let restored =
                Z80::restore(cpu.snapshot()).expect("internal T-state snapshot round-trip");
            assert_eq!(restored, cpu, "opcode {opcode:#04X}");
        }
    }

    #[test]
    fn base_absolute_jump_dispatch_prepares_existing_operand_read() {
        for (opcode, flags, taken) in [
            (0xC3, 0x00, true),
            (0xC2, 0x00, true),
            (0xC2, 0x40, false),
            (0xCA, 0x40, true),
            (0xCA, 0x00, false),
        ] {
            let mut cpu = cpu_with_registers(Z80Registers::default(), flags);
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::MemoryRead(state) = cpu.execution else {
                panic!("JP nn must prepare the existing low-byte operand read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.address, 0x4001);
            assert_eq!(state.phase, MemoryReadPhase::T1);
            assert_eq!(
                state.purpose,
                MemoryReadPurpose::JumpImmediateLow {
                    instruction_address: 0x4000,
                    opcode,
                    condition_taken: taken,
                }
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, flags);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_return_dispatch_preserves_existing_stack_read_and_conditional_paths() {
        for (opcode, flags, taken) in [
            (0xC0, 0x00, true),
            (0xC0, 0x40, false),
            (0xC8, 0x40, true),
            (0xC8, 0x00, false),
            (0xD0, 0x00, true),
            (0xD0, 0x01, false),
            (0xD8, 0x01, true),
            (0xD8, 0x00, false),
            (0xE0, 0x00, true),
            (0xE0, 0x04, false),
            (0xE8, 0x04, true),
            (0xE8, 0x00, false),
            (0xF0, 0x00, true),
            (0xF0, 0x80, false),
            (0xF8, 0x80, true),
            (0xF8, 0x00, false),
        ] {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                flags,
            );
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}, flags {flags:#04X}"
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.sp, 0xD000);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, flags);
            assert_eq!(cpu.next_transaction_id, 3);
            if taken {
                assert_eq!(
                    cpu.execution,
                    Execution::RetCcTakenPreRead(RetCcTakenPreReadState {
                        transaction_id: 1,
                        instruction_address: 0x4000,
                        opcode,
                        original_sp: 0xD000,
                        previous_flags: flags,
                        refresh_after_m1: 0x82,
                    })
                );
            } else {
                assert_eq!(
                    cpu.execution,
                    Execution::RetCcNotTaken(RetCcNotTakenState {
                        transaction_id: 1,
                        instruction_address: 0x4000,
                        opcode,
                        original_sp: 0xD000,
                        previous_flags: flags,
                        refresh_after_m1: 0x82,
                    })
                );
            }
        }

        let mut ret = cpu_with_registers(
            Z80Registers {
                sp: 0xD000,
                ..Z80Registers::default()
            },
            0xA5,
        );
        assert_eq!(
            dispatch_m1_t4(&mut ret, sampled_base_m1(0xC9), 0xC9, 0x4001, true),
            Ok(true)
        );
        assert_eq!(
            ret.execution,
            Execution::MemoryRead(MemoryReadState {
                transaction_id: 2,
                address: 0xD000,
                phase: MemoryReadPhase::T1,
                purpose: MemoryReadPurpose::ReturnLow {
                    opcode: 0xC9,
                    prefix: M1Prefix::Base,
                    instruction_address: 0x4000,
                    original_sp: 0xD000,
                    previous_flags: 0xA5,
                    m1_transaction_id: 1,
                    refresh_after_m1: 0x82,
                },
            })
        );
    }

    #[test]
    fn base_absolute_call_dispatch_prepares_existing_operand_read_for_all_conditions() {
        let cases = [
            (0xCD, 0x00, true),
            (0xC4, 0x00, true),
            (0xC4, 0x40, false),
            (0xCC, 0x40, true),
            (0xCC, 0x00, false),
            (0xD4, 0x00, true),
            (0xDC, 0x01, true),
            (0xE4, 0x00, true),
            (0xEC, 0x04, true),
            (0xF4, 0x00, true),
            (0xFC, 0x80, true),
        ];
        for (opcode, flags, taken) in cases {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    sp: 0xD000,
                    ..Z80Registers::default()
                },
                flags,
            );
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::MemoryRead(state) = cpu.execution else {
                panic!("CALL must prepare the existing low-byte operand read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.address, 0x4001);
            assert_eq!(state.phase, MemoryReadPhase::T1);
            assert_eq!(
                state.purpose,
                MemoryReadPurpose::CallAddressLow {
                    opcode,
                    condition_taken: taken,
                    instruction_address: 0x4000,
                    original_sp: 0xD000,
                    previous_flags: flags,
                    m1_transaction_id: 1,
                    refresh_after_m1: 0x82,
                }
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.sp, 0xD000);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.architectural_state.f, flags);
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_indirect_hl_jump_commits_target_without_operand_transaction() {
        let mut cpu = cpu_with_registers(
            Z80Registers {
                hl: 0xBEEF,
                ..Z80Registers::default()
            },
            0xA5,
        );
        assert_eq!(
            dispatch_m1_t4(&mut cpu, sampled_base_m1(0xE9), 0xE9, 0x4001, true),
            Ok(true)
        );
        assert_eq!(cpu.registers.pc, 0xBEEF);
        assert_eq!(cpu.registers.r, 0x82);
        assert_eq!(cpu.registers.hl, 0xBEEF);
        assert_eq!(cpu.architectural_state.f, 0xA5);
        assert_eq!(cpu.next_transaction_id, 3);
        assert_eq!(
            cpu.execution,
            Execution::InstructionBoundary { opcode: 0xE9 }
        );
    }

    #[test]
    fn base_relative_branch_executor_prepares_the_existing_displacement_read() {
        let mut cpu = cpu_with_registers(Z80Registers::default(), 0x00);
        assert_eq!(
            dispatch_m1_t4(&mut cpu, sampled_base_m1(0x20), 0x20, 0x4001, true),
            Ok(true)
        );
        let Execution::MemoryRead(state) = cpu.execution else {
            panic!("JR NZ must prepare the real displacement memory read");
        };
        assert_eq!(state.transaction_id, 2);
        assert_eq!(state.address, 0x4001);
        assert_eq!(state.phase, crate::MemoryReadPhase::T1);
        assert_eq!(
            state.purpose,
            crate::MemoryReadPurpose::RelativeJumpDisplacement {
                instruction_address: 0x4000,
                opcode: 0x20,
                previous_flags: 0x00,
                m1_transaction_id: 1,
                refresh_after_m1: 0x82,
            }
        );
        assert_eq!(cpu.registers.pc, 0x4001);
        assert_eq!(cpu.registers.r, 0x82);
        assert_eq!(cpu.next_transaction_id, 3);
    }

    #[test]
    fn base_accumulator_flag_dispatch_preserves_daa_cpl_scf_ccf_semantics() {
        for opcode in [0x27, 0x2F, 0x37, 0x3F] {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    a: 0x9A,
                    ..Z80Registers::default()
                },
                0x91,
            );
            cpu.architectural_state.q_previous = Some(0x28);
            let before_a = cpu.registers.a;
            let before_flags = cpu.architectural_state.f;
            let expected = match opcode {
                0x27 => {
                    let (a, f) = crate::alu8::decimal_adjust(before_a, before_flags);
                    (a, f)
                }
                0x2F => (
                    !before_a,
                    (before_flags & 0xC5) | ((!before_a) & 0x28) | 0x12,
                ),
                0x37 => {
                    let xy = (before_a | (0x28 ^ before_flags)) & 0x28;
                    (before_a, (before_flags & 0xC4) | xy | 0x01)
                }
                0x3F => {
                    let xy = (before_a | (0x28 ^ before_flags)) & 0x28;
                    let carry = before_flags & 0x01;
                    (
                        before_a,
                        (before_flags & 0xC4) | xy | ((carry ^ 1) | (carry << 4)),
                    )
                }
                _ => unreachable!(),
            };
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu.registers.a, expected.0, "opcode {opcode:#04X}");
            assert_eq!(
                cpu.architectural_state.f, expected.1,
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.execution, Execution::InstructionBoundary { opcode });
            assert_eq!(cpu.next_transaction_id, 3);
        }
    }

    #[test]
    fn base_rotate_exchange_and_interrupt_flip_dispatch_preserves_architectural_state() {
        for (opcode, accumulator, flags, expected_a, expected_flags) in [
            (0x07, 0x81, 0xD5, 0x03, 0xC5),
            (0x0F, 0x03, 0xD5, 0x81, 0xC5),
            (0x17, 0x80, 0xD5, 0x01, 0xC5),
            (0x1F, 0x01, 0xD5, 0x80, 0xC5),
        ] {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    a: accumulator,
                    ..Z80Registers::default()
                },
                flags,
            );
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true)
            );
            assert_eq!(cpu.registers.a, expected_a, "opcode {opcode:#04X}");
            assert_eq!(
                cpu.architectural_state.f, expected_flags,
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.execution, Execution::InstructionBoundary { opcode });
            assert_eq!(cpu.next_transaction_id, 3);
        }

        let mut ex_af = cpu_with_registers(
            Z80Registers {
                a: 0x12,
                ..Z80Registers::default()
            },
            0x34,
        );
        ex_af.architectural_state.alternate.a = 0x56;
        ex_af.architectural_state.alternate.f = 0x78;
        assert_eq!(
            dispatch_m1_t4(&mut ex_af, sampled_base_m1(0x08), 0x08, 0x4001, true),
            Ok(true)
        );
        assert_eq!(
            (ex_af.registers.a, ex_af.architectural_state.f),
            (0x56, 0x78)
        );
        assert_eq!(
            (
                ex_af.architectural_state.alternate.a,
                ex_af.architectural_state.alternate.f
            ),
            (0x12, 0x34)
        );

        let mut exx = cpu_with_registers(
            Z80Registers {
                bc: 0x1234,
                de: 0x5678,
                hl: 0x9ABC,
                ..Z80Registers::default()
            },
            0,
        );
        exx.architectural_state.alternate.bc = 0xDEF0;
        exx.architectural_state.alternate.de = 0x1357;
        exx.architectural_state.alternate.hl = 0x2468;
        assert_eq!(
            dispatch_m1_t4(&mut exx, sampled_base_m1(0xD9), 0xD9, 0x4001, true),
            Ok(true)
        );
        assert_eq!(
            (exx.registers.bc, exx.registers.de, exx.registers.hl),
            (0xDEF0, 0x1357, 0x2468)
        );
        assert_eq!(
            (
                exx.architectural_state.alternate.bc,
                exx.architectural_state.alternate.de,
                exx.architectural_state.alternate.hl
            ),
            (0x1234, 0x5678, 0x9ABC)
        );

        let mut ex_de_hl = cpu_with_registers(
            Z80Registers {
                de: 0x1234,
                hl: 0x5678,
                ..Z80Registers::default()
            },
            0xA5,
        );
        assert_eq!(
            dispatch_m1_t4(&mut ex_de_hl, sampled_base_m1(0xEB), 0xEB, 0x4001, true),
            Ok(true)
        );
        assert_eq!(
            (ex_de_hl.registers.de, ex_de_hl.registers.hl),
            (0x5678, 0x1234)
        );
        assert_eq!(ex_de_hl.architectural_state.f, 0xA5);

        for (opcode, enabled) in [(0xF3, false), (0xFB, true)] {
            let mut cpu = cpu_with_registers(Z80Registers::default(), 0xA5);
            cpu.architectural_state.iff1 = !enabled;
            cpu.architectural_state.iff2 = !enabled;
            cpu.architectural_state.ei_delay = false;
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true)
            );
            assert_eq!(cpu.architectural_state.iff1, enabled);
            assert_eq!(cpu.architectural_state.iff2, enabled);
            assert_eq!(cpu.architectural_state.ei_delay, enabled);
            assert_eq!(cpu.architectural_state.f, 0xA5);
            assert_eq!(cpu.registers.pc, 0x4001);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.execution, Execution::InstructionBoundary { opcode });
        }
    }

    #[test]
    fn accumulator_rotate_and_cpl_take_f3_f5_from_new_accumulator() {
        for (opcode, accumulator, initial_flags, expected_a, expected_flags) in [
            (0x07, 0x14, 0xC4, 0x28, 0xEC),
            (0x0F, 0x28, 0xC4, 0x14, 0xC4),
            (0x17, 0x94, 0xC4, 0x28, 0xED),
            (0x1F, 0x28, 0xC4, 0x14, 0xC4),
            (0x2F, 0xD7, 0xC4, 0x28, 0xFE),
        ] {
            let mut cpu = cpu_with_registers(
                Z80Registers {
                    a: accumulator,
                    ..Z80Registers::default()
                },
                initial_flags,
            );
            assert_eq!(
                dispatch_m1_t4(&mut cpu, sampled_base_m1(opcode), opcode, 0x4001, true),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            assert_eq!(cpu.registers.a, expected_a, "opcode {opcode:#04X}");
            assert_eq!(
                cpu.architectural_state.f, expected_flags,
                "opcode {opcode:#04X}"
            );
        }
    }

    #[test]
    fn base_executor_rejects_memory_operands_and_invalid_context_without_mutation() {
        let mut cpu = cpu_with_registers(
            Z80Registers {
                hl: 0x1234,
                ..Z80Registers::default()
            },
            0,
        );
        let before = cpu;
        assert_eq!(
            dispatch_m1_t4(&mut cpu, sampled_base_m1(0x86), 0x86, 0x4001, true),
            Ok(false)
        );
        assert_eq!(cpu, before);
        assert_eq!(
            dispatch_m1_t4(&mut cpu, sampled_base_m1(0x46), 0x46, 0x4001, true),
            Ok(false)
        );
        assert_eq!(cpu, before);

        let mut invalid_m1 = sampled_base_m1(0x41);
        invalid_m1.phase = M1Phase::T3;
        assert_eq!(
            dispatch_m1_t4(&mut cpu, invalid_m1, 0x41, 0x4001, true),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu, before);
    }
}
