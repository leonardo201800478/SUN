use sun_chronos_coordinator::{
    AdvanceConstraints, AdvanceOutcome, LimitSource, OwnedBoundary, StopReason, TemporalIdentity,
    plan_advance, validate_outcome,
};
use sun_chronos_time::MachineTime;

const R2_ADVANCE_VECTORS: &str =
    include_str!("../../../verification/r2_reference/advance_vectors.csv");

fn time(ticks: u128) -> MachineTime {
    MachineTime::from_ticks(ticks)
}

#[test]
fn shared_r2_advance_vectors_match_coordinator_plan_and_outcome() {
    let mut lines = R2_ADVANCE_VECTORS.lines();
    assert_eq!(
        lines.next(),
        Some(
            "case_id,current,target,horizon,obligation,expected_limit,expected_kind,expected_reason",
        )
    );

    let mut cases = 0;
    for line in lines.filter(|line| !line.trim().is_empty()) {
        let fields: Vec<_> = line.split(',').collect();
        assert_eq!(fields.len(), 8, "malformed R2 vector: {line}");

        let parse = |index: usize| {
            fields[index]
                .parse::<u128>()
                .unwrap_or_else(|error| panic!("invalid field {} in {line}: {error}", index))
        };
        let current = parse(1);
        let target = parse(2);
        let horizon = parse(3);
        let expected_limit = parse(5);

        let mut constraints = AdvanceConstraints::new(time(horizon));
        if !fields[4].is_empty() {
            let obligation_at = parse(4);
            constraints = constraints.with_causal_limit(OwnedBoundary {
                identity: TemporalIdentity {
                    owner: 1,
                    id: 1,
                    generation: 1,
                },
                at: time(obligation_at),
            });
        }

        let plan = plan_advance(time(current), time(target), constraints)
            .unwrap_or_else(|error| panic!("planner rejected {line}: {error}"));
        assert_eq!(plan.limit(), time(expected_limit), "limit mismatch: {line}");

        let outcome = match (fields[6], fields[7]) {
            ("Reached", "none") => AdvanceOutcome::Reached {
                at: time(expected_limit),
            },
            ("StoppedAt", "safe_horizon") => {
                assert!(
                    plan.limiting_sources().contains(LimitSource::SafeHorizon),
                    "{line}"
                );
                AdvanceOutcome::StoppedAt {
                    at: time(expected_limit),
                    reason: StopReason::SafeHorizon,
                }
            }
            ("StoppedAt", "causal") => {
                let identity = plan
                    .limiting_causal_boundary()
                    .unwrap_or_else(|| panic!("missing causal identity: {line}"));
                AdvanceOutcome::StoppedAt {
                    at: time(expected_limit),
                    reason: StopReason::CausalBoundary(identity),
                }
            }
            _ => panic!("unsupported expected outcome in {line}"),
        };

        if fields[6] == "StoppedAt" && expected_limit == target {
            assert_eq!(
                validate_outcome(
                    time(current),
                    plan,
                    AdvanceOutcome::Reached {
                        at: time(target),
                    },
                ),
                Err(sun_chronos_coordinator::OutcomeError::ReachedWhileConstrained),
                "coordinator accepted an invalid Reached result for {line}"
            );
        }

        validate_outcome(time(current), plan, outcome)
            .unwrap_or_else(|error| panic!("outcome rejected for {line}: {error}"));
        cases += 1;
    }

    assert_eq!(cases, 12, "unexpected number of shared R2 vectors");
}
