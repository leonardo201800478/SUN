use crate::{
    CbBitResSetOperation, Execution, M1Prefix, M1State, MemoryReadPhase, MemoryReadPurpose,
    MemoryReadState, Z80, Z80Error, apply_cb_bit_res_set, apply_cb_rotate_shift,
    cb_bit_res_set_operation, cb_rotate_shift_flags, cb_rotate_shift_operation,
};

/// Dispatch one sampled CB subopcode at the end of its second M1 cycle.
///
/// The opcode has already crossed its authorized M1 SAMPLE boundary. This
/// function performs only the CPU-local register effects or allocates the
/// typed memory transaction that must continue through the existing bus path.
pub(crate) fn dispatch_m1_t4(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<(), Z80Error> {
    match (opcode >> 6, opcode & 0x07) {
        // BIT b,(HL): read-only memory cycle.
        (1, 6) => dispatch_bit_memory(cpu, m1, opcode, next_pc),
        // Rotate/shift, RES and SET on (HL): read followed by write.
        (0 | 2 | 3, 6) => dispatch_memory_rmw(cpu, m1, opcode, next_pc),
        // Register-only rotate/shift family.
        (0, _) => dispatch_register_rotate_shift(cpu, m1, opcode, next_pc),
        // Register-only BIT, RES and SET families.
        (1 | 2 | 3, _) => dispatch_register_bit_res_set(cpu, m1, opcode, next_pc),
        _ => unsupported_opcode(cpu, m1, opcode, next_pc),
    }
}

fn dispatch_bit_memory(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<(), Z80Error> {
    let read_transaction_id = m1.operand_transaction_id;
    if read_transaction_id.checked_add(1) != Some(cpu.next_transaction_id) {
        return Err(Z80Error::InvalidSnapshot);
    }

    let instruction_address = m1.address.wrapping_sub(1);
    let original_hl = cpu.registers.hl;
    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::MemoryRead(MemoryReadState {
        transaction_id: read_transaction_id,
        address: original_hl,
        phase: MemoryReadPhase::T1,
        purpose: MemoryReadPurpose::CbBit {
            instruction_address,
            subopcode: opcode,
            original_hl,
            previous_flags: cpu.architectural_state.f,
            second_m1_transaction_id: m1.transaction_id,
            refresh_after_m1: m1.refresh_after_m1,
        },
    });
    Ok(())
}

fn dispatch_memory_rmw(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<(), Z80Error> {
    let read_transaction_id = m1.operand_transaction_id;
    if read_transaction_id.checked_add(1) != Some(cpu.next_transaction_id) {
        return Err(Z80Error::InvalidSnapshot);
    }

    let write_transaction_id = cpu.next_transaction_id;
    let next_transaction_id = write_transaction_id
        .checked_add(1)
        .ok_or(Z80Error::RequestIdExhausted)?;
    cpu.next_transaction_id = next_transaction_id;

    let instruction_address = m1.address.wrapping_sub(1);
    let original_hl = cpu.registers.hl;
    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::MemoryRead(MemoryReadState {
        transaction_id: read_transaction_id,
        address: original_hl,
        phase: MemoryReadPhase::T1,
        purpose: MemoryReadPurpose::CbMemory {
            instruction_address,
            subopcode: opcode,
            original_hl,
            previous_flags: cpu.architectural_state.f,
            second_m1_transaction_id: m1.transaction_id,
            refresh_after_m1: m1.refresh_after_m1,
            write_transaction_id,
        },
    });
    Ok(())
}

fn dispatch_register_rotate_shift(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<(), Z80Error> {
    let Some((operation, register)) = cb_rotate_shift_operation(opcode) else {
        return unsupported_opcode(cpu, m1, opcode, next_pc);
    };

    let value = cpu.registers.read_register8(register);
    let carry_in = cpu.architectural_state.f & 0x01;
    let (result, carry_out) = apply_cb_rotate_shift(operation, value, carry_in);
    cpu.registers.write_register8(register, result);
    // S/Z/PV from result, C from shifted-out bit; OBSERVATION: V1 sources F3/F5 from result.
    let flags = cb_rotate_shift_flags(result, carry_out, cpu.architectural_state.f);
    cpu.write_flags(flags);
    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::PrefixedInstructionBoundary {
        prefix: M1Prefix::Cb,
        opcode,
    };
    Ok(())
}

fn dispatch_register_bit_res_set(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<(), Z80Error> {
    let Some((operation, register)) = cb_bit_res_set_operation(opcode) else {
        return unsupported_opcode(cpu, m1, opcode, next_pc);
    };

    let value = cpu.registers.read_register8(register);
    let (result, flags) =
        apply_cb_bit_res_set(operation, value, cpu.architectural_state.f, value);
    cpu.registers.write_register8(register, result);
    if matches!(operation, CbBitResSetOperation::Bit(_)) {
        cpu.write_flags(flags);
    }
    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::PrefixedInstructionBoundary {
        prefix: M1Prefix::Cb,
        opcode,
    };
    Ok(())
}

fn unsupported_opcode(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<(), Z80Error> {
    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::Fault {
        opcode,
        address: m1.address,
    };
    Err(Z80Error::UnsupportedOpcode {
        opcode,
        address: m1.address,
    })
}
