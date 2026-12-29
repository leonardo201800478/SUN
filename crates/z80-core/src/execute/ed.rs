use crate::{
    Execution, InternalTStatePhase, InternalTStateState, M1Phase, M1Prefix, M1Purpose, M1State,
    Z80, Z80Error, Z80TStateInput, next_internal_tstate_phase,
};

/// Execute the ED ADC/SBC HL,rr family after the subopcode has crossed M1 SAMPLE.
///
/// The family computes its CPU-local result here and owns its ED-specific
/// continuation and final architectural commit. The sequencer remains the
/// authority for each granted T-state and instruction-boundary acknowledgement.
pub(crate) fn dispatch_adc_sbc_hl(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<bool, Z80Error> {
    let Some((register_pair, _)) = crate::ed_decode::ed_adc_sbc_hl_operation(opcode) else {
        return Ok(false);
    };

    if m1.prefix != M1Prefix::Ed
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

    let original_hl = cpu.registers.hl;
    let source_value = cpu.registers.read_register_pair(register_pair);
    let (result, result_flags) = crate::ed_decode::ed_adc_sbc_hl_result(
        opcode,
        original_hl,
        source_value,
        cpu.architectural_state.f,
    )
    .ok_or(Z80Error::InvalidSnapshot)?;

    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::InternalTState(InternalTStateState {
        transaction_id: m1.transaction_id,
        instruction_address: m1.address,
        opcode,
        register_pair,
        index_target: None,
        source_is_index: false,
        original_value: original_hl,
        source_value: Some(source_value),
        result,
        previous_flags: cpu.architectural_state.f,
        result_flags,
        refresh_after_m1: m1.refresh_after_m1,
        phase: InternalTStatePhase::T5,
    });
    Ok(true)
}

/// Dispatch ED IN r,(C) / OUT (C),r after the subopcode M1 SAMPLE.
pub(crate) fn dispatch_io_register(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<bool, Z80Error> {
    let output_register = match opcode {
        0x41 => Some(crate::Z80Register8::B),
        0x49 => Some(crate::Z80Register8::C),
        0x51 => Some(crate::Z80Register8::D),
        0x59 => Some(crate::Z80Register8::E),
        0x61 => Some(crate::Z80Register8::H),
        0x69 => Some(crate::Z80Register8::L),
        0x79 => Some(crate::Z80Register8::A),
        _ => None,
    };
    let input_register = crate::ed_in_register(opcode);
    let output_zero = opcode == 0x71;
    let input_discard = opcode == 0x70;
    if output_register.is_none()
        && input_register.is_none()
        && !output_zero
        && !input_discard
    {
        return Ok(false);
    }

    if m1.prefix != M1Prefix::Ed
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

    let port_address = cpu.registers.bc;
    if let Some(register) = output_register {
        let data = cpu.registers.read_register8(register);
        cpu.registers.pc = next_pc;
        cpu.registers.r = m1.refresh_after_m1;
        cpu.execution = Execution::IoWrite(crate::IoWriteState {
            transaction_id: m1.operand_transaction_id,
            port_address,
            data,
            phase: crate::IoCyclePhase::T1,
            source: crate::IoWriteSource::Register(register),
        });
    } else if output_zero {
        let context = ed_io_alias_context(cpu, m1);
        cpu.registers.pc = next_pc;
        cpu.registers.r = m1.refresh_after_m1;
        cpu.execution = Execution::IoWrite(crate::IoWriteState {
            transaction_id: m1.operand_transaction_id,
            port_address,
            data: 0,
            phase: crate::IoCyclePhase::T1,
            source: crate::IoWriteSource::EdZero(context),
        });
    } else if let Some(register) = input_register {
        cpu.registers.pc = next_pc;
        cpu.registers.r = m1.refresh_after_m1;
        cpu.execution = Execution::IoRead(crate::IoReadState {
            transaction_id: m1.operand_transaction_id,
            port_address,
            phase: crate::IoCyclePhase::T1,
            source: crate::IoReadSource::Register(register),
            previous_flags: cpu.architectural_state.f,
        });
    } else {
        let context = ed_io_alias_context(cpu, m1);
        cpu.registers.pc = next_pc;
        cpu.registers.r = m1.refresh_after_m1;
        cpu.execution = Execution::IoRead(crate::IoReadState {
            transaction_id: m1.operand_transaction_id,
            port_address,
            phase: crate::IoCyclePhase::T1,
            source: crate::IoReadSource::EdDiscard(context),
            previous_flags: context.previous_flags,
        });
    }
    Ok(true)
}

fn ed_io_alias_context(cpu: &Z80, m1: M1State) -> crate::EdIoAliasContext {
    crate::EdIoAliasContext {
        instruction_address: m1.address.wrapping_sub(1),
        second_m1_transaction_id: m1.transaction_id,
        refresh_after_m1: m1.refresh_after_m1,
        previous_flags: cpu.architectural_state.f,
        previous_q: cpu.architectural_state.q,
        previous_q_previous: cpu.architectural_state.q_previous,
        previous_wz: cpu.architectural_state.wz,
    }
}

/// Execute all documented ED NEG aliases after the subopcode M1 SAMPLE.
pub(crate) fn dispatch_neg_alias(
    cpu: &mut Z80,
    m1: M1State,
    opcode: u8,
    next_pc: u16,
) -> Result<bool, Z80Error> {
    if !crate::ed_neg_alias(opcode) {
        return Ok(false);
    }
    if m1.prefix != M1Prefix::Ed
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

    let result = crate::apply_accumulator(
        crate::Alu8Operation::Sub,
        0,
        cpu.architectural_state.f,
        cpu.registers.a,
    );
    cpu.registers.a = result.accumulator.ok_or(Z80Error::InvalidSnapshot)?;
    cpu.write_flags(result.flags);
    cpu.registers.pc = next_pc;
    cpu.registers.r = m1.refresh_after_m1;
    cpu.execution = Execution::PrefixedInstructionBoundary {
        prefix: M1Prefix::Ed,
        opcode,
    };
    Ok(true)
}

/// Advance the ED ADC/SBC HL,rr continuation and commit its architectural
/// effects on the final internal T-state. Returns false for other generic
/// internal-T-state instructions so their existing executor path is untouched.
pub(crate) fn complete_adc_sbc_hl_internal_tstate(
    cpu: &mut Z80,
    mut state: InternalTStateState,
    input: Z80TStateInput,
) -> Result<bool, Z80Error> {
    if state.index_target.is_some() || state.source_is_index {
        return Ok(false);
    }
    let Some((expected_pair, _)) = crate::ed_decode::ed_adc_sbc_hl_operation(state.opcode) else {
        return Ok(false);
    };
    let Some(source_value) = state.source_value else {
        return Err(Z80Error::InvalidSnapshot);
    };
    if input != Z80TStateInput::default() {
        return Err(Z80Error::UnexpectedInput);
    }

    let phase_is_valid = matches!(
        state.phase,
        InternalTStatePhase::T5
            | InternalTStatePhase::T6
            | InternalTStatePhase::T7
            | InternalTStatePhase::T8
            | InternalTStatePhase::T9
            | InternalTStatePhase::T10
            | InternalTStatePhase::T11
    );
    let expected_pc = state.instruction_address.wrapping_add(1);
    if !phase_is_valid
        || state.register_pair != expected_pair
        || cpu.registers.pc != expected_pc
        || cpu.registers.r != state.refresh_after_m1
        || state.transaction_id.checked_add(2) != Some(cpu.next_transaction_id)
        || cpu.registers.hl != state.original_value
        || cpu.registers.read_register_pair(expected_pair) != source_value
        || cpu.architectural_state.f != state.previous_flags
    {
        return Err(Z80Error::InvalidSnapshot);
    }

    if state.phase == InternalTStatePhase::T11 {
        cpu.registers.hl = state.result;
        // OBSERVATION: V1 updates WZ to the pre-operation destination + 1.
        cpu.architectural_state.wz = Some(state.original_value.wrapping_add(1));
        cpu.write_flags(state.result_flags);
        cpu.execution = Execution::InstructionBoundary {
            opcode: state.opcode,
        };
    } else {
        state.phase = next_internal_tstate_phase(state.phase).ok_or(Z80Error::InvalidSnapshot)?;
        cpu.execution = Execution::InternalTState(state);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{dispatch_adc_sbc_hl, dispatch_io_register, dispatch_neg_alias, ed_io_alias_context};
    use crate::{
        Execution, InternalTStatePhase, M1Phase, M1Prefix, M1Purpose, M1State, Z80,
        Z80ArchitecturalState, Z80Error, Z80RegisterPair, Z80Registers,
    };

    fn sampled_ed_m1(opcode: u8) -> M1State {
        M1State {
            transaction_id: 1,
            operand_transaction_id: 2,
            address: 0x4001,
            refresh_address: 0x4082,
            refresh_after_m1: 0x82,
            phase: M1Phase::T4,
            opcode: Some(opcode),
            prefix: M1Prefix::Ed,
            purpose: M1Purpose::OpcodeFetch,
        }
    }

    #[test]
    fn ed_io_register_direct_dispatch_covers_register_and_alias_encodings() {
        let registers = Z80Registers {
            pc: 0x4001,
            a: 0xDE,
            bc: 0xABCD,
            de: 0x5678,
            hl: 0x9ABC,
            r: 0x81,
            ..Z80Registers::default()
        };
        let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
        architectural_state.f = 0xD3;
        architectural_state.q = Some(0x12);
        architectural_state.q_previous = Some(0x34);
        architectural_state.wz = Some(0x5678);
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            registers,
            architectural_state,
            7,
            3,
        );
        cpu.next_transaction_id = 3;

        for (opcode, register, expected_data) in [
            (0x41, crate::Z80Register8::B, 0xAB),
            (0x49, crate::Z80Register8::C, 0xCD),
            (0x51, crate::Z80Register8::D, 0x56),
            (0x59, crate::Z80Register8::E, 0x78),
            (0x61, crate::Z80Register8::H, 0x9A),
            (0x69, crate::Z80Register8::L, 0xBC),
            (0x79, crate::Z80Register8::A, 0xDE),
        ] {
            assert_eq!(
                dispatch_io_register(&mut cpu, sampled_ed_m1(opcode), opcode, 0x4002),
                Ok(true)
            );
            let Execution::IoWrite(state) = cpu.execution else {
                panic!("ED OUT (C),r must create a typed I/O write");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.port_address, 0xABCD);
            assert_eq!(state.data, expected_data);
            assert_eq!(state.phase, crate::IoCyclePhase::T1);
            assert_eq!(state.source, crate::IoWriteSource::Register(register));
            assert_eq!(cpu.registers.pc, 0x4002);
            assert_eq!(cpu.registers.r, 0x82);
            cpu.execution = Execution::Ready;
            cpu.registers.pc = 0x4001;
            cpu.registers.r = 0x81;
        }

        for (opcode, register) in [
            (0x40, crate::Z80Register8::B),
            (0x48, crate::Z80Register8::C),
            (0x50, crate::Z80Register8::D),
            (0x58, crate::Z80Register8::E),
            (0x60, crate::Z80Register8::H),
            (0x68, crate::Z80Register8::L),
            (0x78, crate::Z80Register8::A),
        ] {
            assert_eq!(
                dispatch_io_register(&mut cpu, sampled_ed_m1(opcode), opcode, 0x4002),
                Ok(true)
            );
            let Execution::IoRead(state) = cpu.execution else {
                panic!("ED IN r,(C) must create a typed I/O read");
            };
            assert_eq!(state.transaction_id, 2);
            assert_eq!(state.port_address, 0xABCD);
            assert_eq!(state.phase, crate::IoCyclePhase::T1);
            assert_eq!(state.source, crate::IoReadSource::Register(register));
            assert_eq!(state.previous_flags, 0xD3);
            cpu.execution = Execution::Ready;
            cpu.registers.pc = 0x4001;
            cpu.registers.r = 0x81;
        }

        assert_eq!(
            dispatch_io_register(&mut cpu, sampled_ed_m1(0x71), 0x71, 0x4002),
            Ok(true)
        );
        let Execution::IoWrite(state) = cpu.execution else {
            panic!("ED OUT (C),0 must create a typed I/O write");
        };
        assert_eq!(state.data, 0);
        assert_eq!(state.port_address, 0xABCD);
        assert_eq!(
            state.source,
            crate::IoWriteSource::EdZero(crate::EdIoAliasContext {
                instruction_address: 0x4000,
                second_m1_transaction_id: 1,
                refresh_after_m1: 0x82,
                previous_flags: 0xD3,
                previous_q: Some(0x12),
                previous_q_previous: Some(0x34),
                previous_wz: Some(0x5678),
            })
        );
        cpu.execution = Execution::Ready;
        cpu.registers.pc = 0x4001;
        cpu.registers.r = 0x81;

        assert_eq!(
            dispatch_io_register(&mut cpu, sampled_ed_m1(0x70), 0x70, 0x4002),
            Ok(true)
        );
        let Execution::IoRead(state) = cpu.execution else {
            panic!("ED IN (C) must create a typed discard I/O read");
        };
        assert_eq!(state.port_address, 0xABCD);
        assert_eq!(state.previous_flags, 0xD3);
        assert_eq!(
            state.source,
            crate::IoReadSource::EdDiscard(crate::EdIoAliasContext {
                instruction_address: 0x4000,
                second_m1_transaction_id: 1,
                refresh_after_m1: 0x82,
                previous_flags: 0xD3,
                previous_q: Some(0x12),
                previous_q_previous: Some(0x34),
                previous_wz: Some(0x5678),
            })
        );
    }

    #[test]
    fn ed_io_register_direct_dispatch_rejects_unrelated_and_invalid_context_atomically() {
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x4001,
                bc: 0x1234,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState::synthetic_zeroed(),
            7,
            3,
        );
        cpu.next_transaction_id = 3;
        let before = cpu;
        assert_eq!(
            dispatch_io_register(&mut cpu, sampled_ed_m1(0x42), 0x42, 0x4002),
            Ok(false)
        );
        assert_eq!(cpu, before);

        let mut invalid_m1 = sampled_ed_m1(0x41);
        invalid_m1.operand_transaction_id = 99;
        assert_eq!(
            dispatch_io_register(&mut cpu, invalid_m1, 0x41, 0x4002),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu, before);
    }

    #[test]
    fn ed_neg_direct_dispatch_covers_all_aliases_and_accumulator_values() {
        const OPCODES: [u8; 8] = [0x44, 0x4C, 0x54, 0x5C, 0x64, 0x6C, 0x74, 0x7C];
        for opcode in OPCODES {
            for accumulator in 0_u16..=255 {
                let accumulator = accumulator as u8;
                let initial_flags = accumulator.rotate_left(1) ^ 0xA5;
                let registers = Z80Registers {
                    pc: 0x4001,
                    a: accumulator,
                    r: 0xFE,
                    ..Z80Registers::default()
                };
                let mut architectural_state = Z80ArchitecturalState::synthetic_zeroed();
                architectural_state.f = initial_flags;
                architectural_state.iff1 = true;
                architectural_state.iff2 = false;
                let mut cpu = Z80::new_with_identity_and_architectural_state(
                    registers,
                    architectural_state,
                    7,
                    3,
                );
                cpu.next_transaction_id = 3;

                assert_eq!(
                    dispatch_neg_alias(&mut cpu, sampled_ed_m1(opcode), opcode, 0x4002),
                    Ok(true),
                    "opcode {opcode:#04X}, A={accumulator:#04X}"
                );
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
                expected_flags |= 0x02;
                if accumulator == 0x80 {
                    expected_flags |= 0x04;
                }
                if accumulator != 0 {
                    expected_flags |= 0x01;
                }

                assert_eq!(cpu.registers.a, result);
                assert_eq!(cpu.architectural_state.f, expected_flags);
                assert_eq!(cpu.registers.pc, 0x4002);
                assert_eq!(cpu.registers.r, 0x82);
                assert!(cpu.architectural_state.iff1);
                assert!(!cpu.architectural_state.iff2);
                assert_eq!(
                    cpu.execution,
                    Execution::PrefixedInstructionBoundary {
                        prefix: M1Prefix::Ed,
                        opcode,
                    }
                );
            }
        }
    }

    #[test]
    fn ed_neg_direct_dispatch_rejects_non_family_and_invalid_context_atomically() {
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            Z80Registers {
                pc: 0x4001,
                a: 0x80,
                ..Z80Registers::default()
            },
            Z80ArchitecturalState::synthetic_zeroed(),
            7,
            3,
        );
        cpu.next_transaction_id = 3;
        let before = cpu;
        assert_eq!(
            dispatch_neg_alias(&mut cpu, sampled_ed_m1(0x43), 0x43, 0x4002),
            Ok(false)
        );
        assert_eq!(cpu, before);

        let mut invalid_m1 = sampled_ed_m1(0x44);
        invalid_m1.phase = M1Phase::T3;
        assert_eq!(
            dispatch_neg_alias(&mut cpu, invalid_m1, 0x44, 0x4002),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu, before);
    }

    #[test]
    fn ed_adc_sbc_direct_dispatch_covers_all_pairs_and_preserves_the_resumable_cursor() {
        let cases = [
            (0x4A, Z80RegisterPair::BC),
            (0x5A, Z80RegisterPair::DE),
            (0x6A, Z80RegisterPair::HL),
            (0x7A, Z80RegisterPair::SP),
            (0x42, Z80RegisterPair::BC),
            (0x52, Z80RegisterPair::DE),
            (0x62, Z80RegisterPair::HL),
            (0x72, Z80RegisterPair::SP),
        ];

        for (opcode, expected_pair) in cases {
            let registers = Z80Registers {
                pc: 0x4001,
                r: 0x81,
                hl: 0x7FFF,
                bc: 0x0001,
                de: 0x0002,
                sp: 0x0003,
                ..Z80Registers::default()
            };
            let mut cpu = Z80::new_with_identity_and_architectural_state(
                registers,
                Z80ArchitecturalState {
                    f: 0x01,
                    ..Z80ArchitecturalState::synthetic_zeroed()
                },
                7,
                3,
            );
            cpu.next_transaction_id = 3;

            assert_eq!(
                dispatch_adc_sbc_hl(&mut cpu, sampled_ed_m1(opcode), opcode, 0x4002),
                Ok(true),
                "opcode {opcode:#04X}"
            );
            let Execution::InternalTState(cursor) = cpu.execution else {
                panic!("ED arithmetic must enter the resumable internal-T-state cursor");
            };
            assert_eq!(cursor.transaction_id, 1);
            assert_eq!(cursor.instruction_address, 0x4001);
            assert_eq!(cursor.opcode, opcode);
            assert_eq!(cursor.register_pair, expected_pair);
            assert_eq!(cursor.index_target, None);
            assert!(!cursor.source_is_index);
            assert_eq!(cursor.original_value, 0x7FFF);
            assert_eq!(
                cursor.source_value,
                Some(cpu.registers.read_register_pair(expected_pair))
            );
            assert_eq!(cursor.previous_flags, 0x01);
            assert_eq!(cursor.phase, InternalTStatePhase::T5);
            assert_eq!(cpu.registers.pc, 0x4002);
            assert_eq!(cpu.registers.r, 0x82);
            assert_eq!(cpu.registers.hl, 0x7FFF, "HL publication remains deferred");
            assert_eq!(cpu.architectural_state.f, 0x01, "flags remain deferred");
            let snapshot = cpu.snapshot();
            assert_eq!(Z80::restore(snapshot).unwrap().snapshot(), snapshot);
        }
    }

    #[test]
    fn ed_direct_dispatch_rejects_non_family_opcodes_without_mutation() {
        let registers = Z80Registers {
            pc: 0x4001,
            hl: 0x1234,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            registers,
            Z80ArchitecturalState::synthetic_zeroed(),
            7,
            3,
        );
        cpu.next_transaction_id = 3;
        let before = cpu;
        assert_eq!(
            dispatch_adc_sbc_hl(&mut cpu, sampled_ed_m1(0x43), 0x43, 0x4002),
            Ok(false)
        );
        assert_eq!(cpu, before);
    }

    #[test]
    fn ed_direct_dispatch_rejects_mismatched_transaction_identity_atomically() {
        let registers = Z80Registers {
            pc: 0x4001,
            hl: 0x1234,
            ..Z80Registers::default()
        };
        let mut cpu = Z80::new_with_identity_and_architectural_state(
            registers,
            Z80ArchitecturalState::synthetic_zeroed(),
            7,
            3,
        );
        cpu.next_transaction_id = 3;
        let before = cpu;
        let mut m1 = sampled_ed_m1(0x4A);
        m1.operand_transaction_id = 99;
        assert_eq!(
            dispatch_adc_sbc_hl(&mut cpu, m1, 0x4A, 0x4002),
            Err(Z80Error::InvalidSnapshot)
        );
        assert_eq!(cpu, before);
    }
}
