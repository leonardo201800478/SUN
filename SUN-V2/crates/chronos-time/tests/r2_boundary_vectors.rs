use sun_chronos_time::{ClockDomain, ClockError, ClockRatio, MachineTime};

const R2_BOUNDARY_VECTORS: &str =
    include_str!("../../../verification/r2_reference/clock_domain_boundary_vectors.csv");

fn parse_u64(value: &str, line: usize, column: &str) -> u64 {
    value
        .parse()
        .unwrap_or_else(|error| panic!("invalid {column} at vector line {line}: {error}"))
}

fn parse_u128(value: &str, line: usize, column: &str) -> u128 {
    value
        .parse()
        .unwrap_or_else(|error| panic!("invalid {column} at vector line {line}: {error}"))
}

#[test]
fn candidate_clock_domain_matches_r2_u128_boundary_vectors() {
    let mut lines = R2_BOUNDARY_VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some(
            "name,numerator,denominator,initial_phase,start,target,advance_status,expected_cycles,expected_phase,edge_index,edge_status,edge_whole,edge_numerator,edge_denominator"
        )
    );

    let mut vector_count = 0_u64;
    for (index, line) in lines.enumerate() {
        let line_number = index + 2;
        let values: Vec<_> = line.split(',').collect();
        assert_eq!(values.len(), 14, "wrong vector width at line {line_number}");

        let numerator = parse_u64(values[1], line_number, "numerator");
        let denominator = parse_u64(values[2], line_number, "denominator");
        let initial_phase = parse_u64(values[3], line_number, "initial_phase");
        let start = parse_u128(values[4], line_number, "start");
        let target = parse_u128(values[5], line_number, "target");
        let edge_index = parse_u128(values[9], line_number, "edge_index");

        let ratio = ClockRatio::new(numerator, denominator).unwrap();
        let start_time = MachineTime::from_ticks(start);
        let target_time = MachineTime::from_ticks(target);
        let mut advance_domain =
            ClockDomain::with_phase(ratio, start_time, u128::from(initial_phase)).unwrap();
        let before = advance_domain.snapshot();

        match values[6] {
            "OK" => {
                let expected_cycles = parse_u128(values[7], line_number, "expected_cycles");
                let expected_phase = parse_u64(values[8], line_number, "expected_phase");
                assert_eq!(
                    advance_domain.advance_to(target_time),
                    Ok(expected_cycles),
                    "advance result diverged at vector line {line_number}"
                );
                assert_eq!(
                    advance_domain.phase(),
                    u128::from(expected_phase),
                    "phase diverged at vector line {line_number}"
                );
            }
            "OVERFLOW" => {
                assert_eq!(
                    advance_domain.advance_to(target_time),
                    Err(ClockError::ArithmeticOverflow),
                    "overflow result diverged at vector line {line_number}"
                );
                assert_eq!(
                    advance_domain.snapshot(),
                    before,
                    "overflow mutated clock state at vector line {line_number}"
                );
            }
            other => panic!("unknown advance status {other} at vector line {line_number}"),
        }

        let edge_domain =
            ClockDomain::with_phase(ratio, start_time, u128::from(initial_phase)).unwrap();
        match values[10] {
            "OK" => {
                let expected_whole = parse_u128(values[11], line_number, "edge_whole");
                let expected_numerator = parse_u64(values[12], line_number, "edge_numerator");
                let expected_denominator =
                    parse_u64(values[13], line_number, "edge_denominator");
                let edge = edge_domain.edge_time_after(edge_index).unwrap();
                assert_eq!(
                    edge.whole_ticks().ticks(),
                    expected_whole,
                    "edge whole coordinate diverged at vector line {line_number}"
                );
                assert_eq!(
                    edge.fractional_numerator(),
                    expected_numerator,
                    "edge numerator diverged at vector line {line_number}"
                );
                assert_eq!(
                    edge.fractional_denominator(),
                    expected_denominator,
                    "edge denominator diverged at vector line {line_number}"
                );
            }
            "OVERFLOW" => assert_eq!(
                edge_domain.edge_time_after(edge_index),
                Err(ClockError::ArithmeticOverflow),
                "edge overflow diverged at vector line {line_number}"
            ),
            other => panic!("unknown edge status {other} at vector line {line_number}"),
        }

        vector_count += 1;
    }

    assert_eq!(vector_count, 9, "R2 boundary fixture coverage changed");
}
