//! Specialized BASE-family dispatch for CPU-local register ALU instructions.
//!
//! Opcode sampling and instruction-boundary ownership remain in the Z80
//! sequencer. This module performs only the register-source ALU effect and
//! returns the resulting flags to the owner for its normal boundary update.

use crate::{
    Z80Registers,
    alu8::apply_accumulator,
    base_decode::alu8_register_operation,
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

#[cfg(test)]
mod tests {
    use super::dispatch_register_alu;
    use crate::Z80Registers;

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
