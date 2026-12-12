use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};

#[test]
fn rational_instant_order_is_exact_at_maximum_u64_ratio_components() {
    let max = u64::MAX;
    let first_ratio = ClockRatio::new(max, max - 1).expect("positive reduced ratio");
    let second_ratio =
        ClockRatio::new(max - 1, max - 2).expect("positive reduced ratio");

    let first = ClockDomain::new(first_ratio, MachineTime::ZERO)
        .edge_time_after(1)
        .expect("first rational edge");
    let second = ClockDomain::new(second_ratio, MachineTime::ZERO)
        .edge_time_after(1)
        .expect("second rational edge");

    assert_eq!(first.whole_ticks(), MachineTime::ZERO);
    assert_eq!(second.whole_ticks(), MachineTime::ZERO);
    assert_eq!(first.fractional_numerator(), max - 1);
    assert_eq!(first.fractional_denominator(), max);
    assert_eq!(second.fractional_numerator(), max - 2);
    assert_eq!(second.fractional_denominator(), max - 1);

    // (max - 1)^2 is exactly one greater than max * (max - 2).
    // Both cross-products fit in u128, even at the largest u64 components.
    assert!(first > second);
    assert!(second < first);
}

#[test]
fn machine_time_u128_max_is_representable_but_checked_add_never_wraps() {
    let max = MachineTime::from_ticks(u128::MAX);

    assert_eq!(max.ticks(), u128::MAX);
    assert_eq!(max.checked_add(0), Some(max));
    assert_eq!(max.checked_add(1), None);
    assert_eq!(
        max.checked_duration_since(MachineTime::ZERO),
        Some(u128::MAX)
    );
    assert_eq!(
        MachineTime::ZERO.checked_duration_since(max),
        None
    );
}
