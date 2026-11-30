use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};

const R2_VECTORS: &str =
    include_str!("../../../verification/r2_reference/clock_domain_vectors.csv");

fn parse_u64(value: &str, line: usize, column: &str) -> u64 {
    value
        .parse()
        .unwrap_or_else(|error| panic!("invalid {column} at vector line {line}: {error}"))
}

#[test]
fn candidate_clock_domain_matches_independent_r2_fraction_vectors() {
    let mut lines = R2_VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some(
            "numerator,denominator,initial_phase,start,target,expected_cycles,expected_phase,edge_index,edge_whole,edge_numerator,edge_denominator"
        )
    );

    let mut vector_count = 0_u64;
    for (index, line) in lines.enumerate() {
        let line_number = index + 2;
        let values: Vec<_> = line.split(',').collect();
        assert_eq!(values.len(), 11, "wrong vector width at line {line_number}");

        let numerator = parse_u64(values[0], line_number, "numerator");
        let denominator = parse_u64(values[1], line_number, "denominator");
        let initial_phase = parse_u64(values[2], line_number, "initial_phase");
        let start = parse_u64(values[3], line_number, "start");
        let target = parse_u64(values[4], line_number, "target");
        let expected_cycles = parse_u64(values[5], line_number, "expected_cycles");
        let expected_phase = parse_u64(values[6], line_number, "expected_phase");
        let edge_index = parse_u64(values[7], line_number, "edge_index");
        let edge_whole = parse_u64(values[8], line_number, "edge_whole");
        let edge_numerator = parse_u64(values[9], line_number, "edge_numerator");
        let edge_denominator = parse_u64(values[10], line_number, "edge_denominator");

        let ratio = ClockRatio::new(numerator, denominator).unwrap();
        let start_time = MachineTime::from_ticks(u128::from(start));
        let target_time = MachineTime::from_ticks(u128::from(target));
        let mut whole = ClockDomain::with_phase(ratio, start_time, u128::from(initial_phase))
            .unwrap();
        let mut chunked = whole.clone();

        whole.advance_to(target_time).unwrap();
        let mut cursor = start;
        while cursor < target {
            cursor = (cursor + 7).min(target);
            chunked
                .advance_to(MachineTime::from_ticks(u128::from(cursor)))
                .unwrap();
        }

        let expected_snapshot = whole.snapshot();
        assert_eq!(
            expected_snapshot.total_cycles,
            u128::from(expected_cycles),
            "local cycle count diverged at vector line {line_number}"
        );
        assert_eq!(
            expected_snapshot.phase,
            u128::from(expected_phase),
            "phase remainder diverged at vector line {line_number}"
        );
        assert_eq!(
            chunked.snapshot(),
            expected_snapshot,
            "chunked advancement diverged at vector line {line_number}"
        );

        let edge = whole.edge_time_after(u128::from(edge_index)).unwrap();
        assert_eq!(
            edge.whole_ticks().ticks(),
            u128::from(edge_whole),
            "edge whole coordinate diverged at vector line {line_number}"
        );
        assert_eq!(
            edge.fractional_numerator(),
            edge_numerator,
            "edge numerator diverged at vector line {line_number}"
        );
        assert_eq!(
            edge.fractional_denominator(),
            edge_denominator,
            "edge denominator diverged at vector line {line_number}"
        );

        vector_count += 1;
    }

    assert_eq!(vector_count, 96, "R2 vector fixture coverage changed");
}
