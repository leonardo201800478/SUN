//! Documented 8-bit Z80 ALU flag behavior for register-source instructions.
//!
//! ZiLOG UM008001-1000 defines S/Z/H/P/V/N/C. F3/F5 follow the Z80's
//! undocumented result-source behavior: ALU results (or the CP operand) supply
//! these bits; they are not preserved from the previous flags register.

const FLAG_S: u8 = 0x80;
const FLAG_Z: u8 = 0x40;
const FLAG_5: u8 = 0x20;
const FLAG_H: u8 = 0x10;
const FLAG_3: u8 = 0x08;
const FLAG_PV: u8 = 0x04;
const FLAG_N: u8 = 0x02;
const FLAG_C: u8 = 0x01;
const UNDEFINED_FLAG_MASK: u8 = FLAG_5 | FLAG_3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alu8Operation {
    Add,
    Adc,
    Sub,
    Sbc,
    And,
    Xor,
    Or,
    Compare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Alu8Result {
    /// None means compare: A is not modified.
    pub accumulator: Option<u8>,
    pub flags: u8,
}

pub(crate) fn apply_accumulator(
    operation: Alu8Operation,
    accumulator: u8,
    previous_flags: u8,
    operand: u8,
) -> Alu8Result {
    match operation {
        Alu8Operation::Add | Alu8Operation::Adc => {
            let carry_in = if operation == Alu8Operation::Adc && previous_flags & FLAG_C != 0 {
                1_u16
            } else {
                0_u16
            };
            let sum = u16::from(accumulator) + u16::from(operand) + carry_in;
            let result = sum as u8;
            let half_carry =
                u16::from(accumulator & 0x0F) + u16::from(operand & 0x0F) + carry_in > 0x0F;
            let overflow = (!(accumulator ^ operand) & (accumulator ^ result) & FLAG_S) != 0;
            Alu8Result {
                accumulator: Some(result),
                flags: compose_flags(
                    result,
                    result,
                    half_carry,
                    overflow,
                    false,
                    sum > 0xFF,
                ),
            }
        }
        Alu8Operation::Sub | Alu8Operation::Sbc | Alu8Operation::Compare => {
            let borrow_in = if operation == Alu8Operation::Sbc && previous_flags & FLAG_C != 0 {
                1_u16
            } else {
                0_u16
            };
            let subtrahend = u16::from(operand) + borrow_in;
            let result = u16::from(accumulator).wrapping_sub(subtrahend) as u8;
            let half_borrow = u16::from(accumulator & 0x0F) < u16::from(operand & 0x0F) + borrow_in;
            let overflow = ((accumulator ^ operand) & (accumulator ^ result) & FLAG_S) != 0;
            Alu8Result {
                accumulator: (operation != Alu8Operation::Compare).then_some(result),
                flags: compose_flags(
                    result,
                    if operation == Alu8Operation::Compare { operand } else { result },
                    half_borrow,
                    overflow,
                    true,
                    u16::from(accumulator) < subtrahend,
                ),
            }
        }
        Alu8Operation::And | Alu8Operation::Xor | Alu8Operation::Or => {
            let result = match operation {
                Alu8Operation::And => accumulator & operand,
                Alu8Operation::Xor => accumulator ^ operand,
                Alu8Operation::Or => accumulator | operand,
                _ => unreachable!(),
            };
            Alu8Result {
                accumulator: Some(result),
                flags: compose_flags(
                    result,
                    result,
                    operation == Alu8Operation::And,
                    parity_even(result),
                    false,
                    false,
                ),
            }
        }
    }
}

pub(crate) fn decimal_adjust(accumulator: u8, previous_flags: u8) -> (u8, u8) {
    let subtract = previous_flags & FLAG_N != 0;
    let carry_in = previous_flags & FLAG_C != 0;
    let half_in = previous_flags & FLAG_H != 0;

    // For subtraction, the incoming H/C flags alone select the correction.
    // Value-based BCD range checks apply only to addition.
    let adjust_low = half_in || (!subtract && (accumulator & 0x0F) > 0x09);
    let adjust_high = carry_in || (!subtract && accumulator > 0x99);
    let correction = (if adjust_low { 0x06 } else { 0 })
        | (if adjust_high { 0x60 } else { 0 });

    let result = if subtract {
        accumulator.wrapping_sub(correction)
    } else {
        accumulator.wrapping_add(correction)
    };
    let carry_out = if subtract { carry_in } else { adjust_high };
    let half_out = (accumulator ^ result) & FLAG_H != 0;
    let flags = compose_flags(
        result,
        result,
        half_out,
        parity_even(result),
        subtract,
        carry_out,
    );
    (result, flags)
}

pub(crate) fn increment(value: u8, previous_flags: u8) -> (u8, u8) {
    let result = value.wrapping_add(1);
    let flags = compose_flags(
        result,
        result,
        value & 0x0F == 0x0F,
        value == 0x7F,
        false,
        false,
    ) | (previous_flags & FLAG_C);
    (result, flags)
}

pub(crate) fn decrement(value: u8, previous_flags: u8) -> (u8, u8) {
    let result = value.wrapping_sub(1);
    let flags = compose_flags(
        result,
        result,
        value & 0x0F == 0,
        value == 0x80,
        true,
        false,
    ) | (previous_flags & FLAG_C);
    (result, flags)
}

fn compose_flags(
    result: u8,
    xy_source: u8,
    half: bool,
    parity_or_overflow: bool,
    subtract: bool,
    carry: bool,
) -> u8 {
    let mut flags = xy_source & UNDEFINED_FLAG_MASK;
    if result & FLAG_S != 0 {
        flags |= FLAG_S;
    }
    if result == 0 {
        flags |= FLAG_Z;
    }
    if half {
        flags |= FLAG_H;
    }
    if parity_or_overflow {
        flags |= FLAG_PV;
    }
    if subtract {
        flags |= FLAG_N;
    }
    if carry {
        flags |= FLAG_C;
    }
    flags
}

fn parity_even(value: u8) -> bool {
    value.count_ones().is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daa_adjusts_documented_bcd_addition_and_takes_xy_from_result() {
        // ZiLOG UM008011-0816 p.174: 15 + 27 -> binary 3C -> packed BCD 42.
        let (a, flags) = decimal_adjust(0x3C, 0x38); // H=1, N=0, C=0, X/Y=1
        assert_eq!(a, 0x42);
        assert_eq!(flags, 0x14); // H and even parity; F3/F5 from result 0x42
    }

    #[test]
    fn daa_adjusts_bcd_subtraction_without_changing_n_or_c() {
        let (a, flags) = decimal_adjust(0x1B, 0x3A); // H=1, N=1, C=0, X/Y=1
        assert_eq!(a, 0x15);
        assert_eq!(flags, 0x02); // N retained; H cleared; F3/F5 from result
    }

    #[test]
    fn daa_addition_sets_decimal_carry_when_upper_adjustment_is_required() {
        let (a, flags) = decimal_adjust(0x9A, 0x00);
        assert_eq!(a, 0x00);
        assert_eq!(flags, 0x55); // Z, H, even parity and C
    }

    #[test]
    fn daa_subtraction_preserves_carry_and_subtract_flag() {
        let (a, flags) = decimal_adjust(0xFF, 0x3B); // H/N/C and X/Y
        assert_eq!(a, 0x99);
        assert_eq!(flags, 0x8F); // S, F3, P/V, N, C from result
    }

    #[test]
    fn add_sets_signed_overflow_and_half_carry_without_carry() {
        let result = apply_accumulator(Alu8Operation::Add, 0x7F, 0x28, 0x01);
        assert_eq!(result.accumulator, Some(0x80));
        assert_eq!(result.flags, 0x94);
    }

    #[test]
    fn add_sets_zero_half_carry_and_carry_on_unsigned_wrap() {
        let result = apply_accumulator(Alu8Operation::Add, 0xFF, 0x28, 0x01);
        assert_eq!(result.accumulator, Some(0x00));
        assert_eq!(result.flags, 0x55);
    }

    #[test]
    fn adc_consumes_carry_in_and_takes_xy_from_result() {
        let result = apply_accumulator(Alu8Operation::Adc, 0x7F, 0x29, 0x00);
        assert_eq!(result.accumulator, Some(0x80));
        assert_eq!(result.flags, 0x94);
    }

    #[test]
    fn sub_sets_half_borrow_and_signed_overflow() {
        let result = apply_accumulator(Alu8Operation::Sub, 0x80, 0x28, 0x01);
        assert_eq!(result.accumulator, Some(0x7F));
        assert_eq!(result.flags, 0x3E);
    }

    #[test]
    fn sbc_consumes_carry_as_borrow() {
        let result = apply_accumulator(Alu8Operation::Sbc, 0x00, 0x29, 0x00);
        assert_eq!(result.accumulator, Some(0xFF));
        assert_eq!(result.flags, 0xBB);
    }

    #[test]
    fn sbc_detects_signed_overflow_with_borrow_in() {
        let result = apply_accumulator(Alu8Operation::Sbc, 0x80, 0x29, 0x7F);
        assert_eq!(result.accumulator, Some(0x00));
        assert_eq!(result.flags, 0x56);
    }

    #[test]
    fn and_sets_half_carry_and_even_parity() {
        let result = apply_accumulator(Alu8Operation::And, 0xF0, 0x28, 0x0F);
        assert_eq!(result.accumulator, Some(0x00));
        assert_eq!(result.flags, 0x54);
    }

    #[test]
    fn xor_and_or_use_even_parity_and_clear_arithmetic_flags() {
        let xor = apply_accumulator(Alu8Operation::Xor, 0x0F, 0x28, 0x03);
        assert_eq!(xor.accumulator, Some(0x0C));
        assert_eq!(xor.flags, 0x0C);

        let or = apply_accumulator(Alu8Operation::Or, 0x01, 0x28, 0x02);
        assert_eq!(or.accumulator, Some(0x03));
        assert_eq!(or.flags, 0x00);

        let or_odd = apply_accumulator(Alu8Operation::Or, 0x01, 0x28, 0x00);
        assert_eq!(or_odd.accumulator, Some(0x01));
        assert_eq!(or_odd.flags, 0x00);
    }

    #[test]
    fn compare_updates_flags_without_writing_accumulator() {
        let result = apply_accumulator(Alu8Operation::Compare, 0x10, 0x28, 0x20);
        assert_eq!(result.accumulator, None);
        assert_eq!(result.flags, 0xA3);
    }

    #[test]
    fn increment_sets_overflow_and_preserves_carry_and_unused_bits() {
        assert_eq!(increment(0x7F, 0x29), (0x80, 0x95));
    }

    #[test]
    fn decrement_sets_overflow_and_preserves_carry_and_unused_bits() {
        assert_eq!(decrement(0x80, 0x29), (0x7F, 0x3F));
    }
    #[test]
    fn daa_subtraction_applies_non_bcd_low_adjust_without_half_carry() {
        let (a, flags) = decimal_adjust(0x1A, FLAG_N);
        assert_eq!(a, 0x1A);
        assert_eq!(flags & (FLAG_N | FLAG_H | FLAG_C), FLAG_N);
    }

    #[test]
    fn daa_subtraction_applies_non_bcd_high_adjust_without_carry_in() {
        let (a, flags) = decimal_adjust(0xA0, FLAG_N);
        assert_eq!(a, 0xA0);
        assert_eq!(flags & (FLAG_N | FLAG_C), FLAG_N);
    }

    #[test]
    fn compare_takes_undocumented_flags_from_operand_not_difference() {
        let result = apply_accumulator(Alu8Operation::Compare, 0x10, 0x00, 0x28);
        assert_eq!(result.accumulator, None);
        assert_eq!(result.flags & UNDEFINED_FLAG_MASK, 0x28);
    }

}
