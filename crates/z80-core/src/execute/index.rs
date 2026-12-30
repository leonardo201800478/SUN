//! Direct dispatch for CPU-local DD/FD half-register operations.
//!
//! Indexed memory operands remain owned by the existing typed displacement,
//! WAIT, SAMPLE/COMMIT and bus continuation path.

use crate::{Execution, M1Phase, M1Prefix, M1Purpose, M1State, Z80, Z80Error};

/// Dispatch register-only DD/FD half-register transfer, ALU and INC/DEC
/// operations after the terminal opcode M1 SAMPLE.
///
/// Returns false without mutation when the opcode belongs to another family.
pub(crate) fn dispatch_half_register_m1_t4(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<bool, Z80Error> {
    let transfer = crate::indexed_half_register_transfer_fields(opcode);
    let alu = crate::indexed_half_alu_operation(opcode);
    let inc_dec = matches!(opcode, 0x24 | 0x25 | 0x2C | 0x2D);
    if transfer.is_none() && alu.is_none() && !inc_dec {
        return Ok(false);
    }

    if !matches!(m1.prefix, M1Prefix::IndexIx | M1Prefix::IndexIy)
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

    if let Some((destination, source)) = transfer {
        let value = crate::read_indexed_half_register(
            source,
            m1.prefix,
            &cpu.registers,
            &cpu.architectural_state,
        );
        crate::write_indexed_half_register(
            destination,
            value,
            m1.prefix,
            &mut cpu.registers,
            &mut cpu.architectural_state,
        );
    } else if let Some((operation, _)) = alu {
        let operand = crate::read_indexed_half_register(
            opcode & 0x07,
            m1.prefix,
            &cpu.registers,
            &cpu.architectural_state,
        );
        let result = crate::apply_accumulator(
            operation,
            cpu.registers.a,
            cpu.architectural_state.f,
            operand,
        );
        if let Some(accumulator) = result.accumulator {
            cpu.registers.a = accumulator;
        }
        cpu.write_flags(result.flags);
    } else {
        let field = if opcode & 0x08 == 0 { 4 } else { 5 };
        let is_increment = matches!(opcode, 0x24 | 0x2C);
        let value = crate::read_indexed_half_register(
            field,
            m1.prefix,
            &cpu.registers,
            &cpu.architectural_state,
        );
        let (result, flags) = if is_increment {
            crate::increment(value, cpu.architectural_state.f)
        } else {
            crate::decrement(value, cpu.architectural_state.f)
        };
        crate::write_indexed_half_register(
            field,
            result,
            m1.prefix,
            &mut cpu.registers,
            &mut cpu.architectural_state,
        );
        cpu.write_flags(flags);
    }

    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::PrefixedInstructionBoundary {
        prefix: m1.prefix,
        opcode,
    };
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::dispatch_half_register_m1_t4;
    use crate::{
        Execution, M1Phase, M1Prefix, M1Purpose, M1State, Z80, Z80ArchitecturalState, Z80Error,
        Z80Registers,
    };

    fn sampled_index_m1(prefix: M1Prefix, opcode: u8) -> M1State {
        M1State {
            transaction_id: 1,
            operand_transaction_id: 2,
            address: 0x4001,
            refresh_address: 0x4082,
            refresh_after_m1: 0x82,
            phase: M1Phase::T4,
            opcode: Some(opcode),
            prefix,
            purpose: M1Purpose::OpcodeFetch,
        }
    }

    fn make_cpu() -> Z80 {
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x4001,
                a: 0x20,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState::synthetic_zeroed(),
            7,
            3,
        );
        cpu.next_transaction_id = 3;
        cpu
    }

    #[test]
    fn indexed_half_register_transfer_is_dispatched_for_ix_and_iy() {
        for prefix in [M1Prefix::IndexIx, M1Prefix::IndexIy] {
            let mut cpu = make_cpu();
            if prefix == M1Prefix::IndexIx {
                cpu.architectural_state.ix = 0x1234;
            } else {
                cpu.architectural_state.iy = 0x5678;
            }
            assert_eq!(
                dispatch_half_register_m1_t4(
                    &mut cpu,
                    sampled_index_m1(prefix, 0x44),
                    0x44,
                    0x4002
                ),
                Ok(true)
            );
            assert_eq!(
                cpu.registers.bc >> 8,
                if prefix == M1Prefix::IndexIx {
                    0x12
                } else {
                    0x56
                }
            );
            assert_eq!(cpu.registers.pc, 0x4002);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(
                cpu.execution,
                Execution::PrefixedInstructionBoundary {
                    prefix,
                    opcode: 0x44
                }
            );
        }
    }

    #[test]
    fn indexed_half_alu_and_inc_dec_are_dispatched_with_existing_flag_logic() {
        let mut cpu = make_cpu();
        cpu.architectural_state.ix = 0x0101;
        assert_eq!(
            dispatch_half_register_m1_t4(
                &mut cpu,
                sampled_index_m1(M1Prefix::IndexIx, 0x84),
                0x84,
                0x4002
            ),
            Ok(true)
        );
        assert_eq!(cpu.registers.a, 0x21);

        let mut cpu = make_cpu();
        cpu.architectural_state.ix = 0x7FFF;
        assert_eq!(
            dispatch_half_register_m1_t4(
                &mut cpu,
                sampled_index_m1(M1Prefix::IndexIx, 0x24),
                0x24,
                0x4002
            ),
            Ok(true)
        );
        assert_eq!(cpu.architectural_state.ix, 0x80FF);
        assert_eq!(cpu.architectural_state.f & 0x04, 0x04);
    }

    #[test]
    fn indexed_half_dispatch_rejects_invalid_context_atomically_and_ignores_other_families() {
        let mut cpu = make_cpu();
        let before = cpu;
        assert_eq!(
            dispatch_half_register_m1_t4(
                &mut cpu,
                sampled_index_m1(M1Prefix::IndexIx, 0x21),
                0x21,
                0x4002
            ),
            Ok(false)
        );
        assert_eq!(cpu, before);
        let mut invalid = sampled_index_m1(M1Prefix::IndexIx, 0x44);
        invalid.phase = M1Phase::T3;
        assert_eq!(
            dispatch_half_register_m1_t4(&mut cpu, invalid, 0x44, 0x4002),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu, before);
    }
}
