use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};

const SESSION_SECONDS: u128 = 3_155_760_000; // 100 Julian years

#[derive(Clone, Copy)]
struct ProfileCandidate {
    name: &'static str,
    reference_hz: u64,
    cpu_hz: u64,
    vdp_hz: u64,
    psg_hz: Option<u64>,
}

// These are test-only mathematical candidates. Their provenance and limits are
// documented in docs/temporal-core/TIME_REP_002_PROFILE_RANGE_ANALYSIS.md.
// They do not establish electrical phase or select production machine profiles.
const CANDIDATES: &[ProfileCandidate] = &[
    ProfileCandidate {
        name: "sms_ntsc_service_nominal",
        reference_hz: 53_693_175,
        cpu_hz: 3_579_545,
        vdp_hz: 10_738_635,
        psg_hz: Some(3_579_545),
    },
    ProfileCandidate {
        name: "sms_pal_mame_nominal",
        reference_hz: 53_203_425,
        cpu_hz: 3_546_895,
        vdp_hz: 10_640_685,
        psg_hz: None,
    },
    ProfileCandidate {
        name: "sms_pal_service_sms_power_nominal",
        reference_hz: 53_203_425,
        cpu_hz: 3_546_893,
        vdp_hz: 10_640_684,
        psg_hz: Some(3_546_893),
    },
    ProfileCandidate {
        name: "sms_pal_m_tectoy_mame_nominal",
        reference_hz: 10_726_833,
        cpu_hz: 3_575_611,
        vdp_hz: 10_726_833,
        psg_hz: None,
    },
];

fn assert_domain_covers_session(
    profile_name: &str,
    domain_name: &str,
    reference_hz: u64,
    local_hz: u64,
) {
    let ratio = ClockRatio::new(local_hz, reference_hz)
        .unwrap_or_else(|error| panic!("{profile_name}/{domain_name}: {error:?}"));
    let session_ticks = u128::from(reference_hz) * SESSION_SECONDS;
    let expected_cycles = u128::from(local_hz) * SESSION_SECONDS;

    assert!(
        session_ticks <= u128::from(u64::MAX),
        "{profile_name}/{domain_name}: 100-year timestamp no longer fits u64"
    );
    assert!(
        expected_cycles <= u128::from(u64::MAX),
        "{profile_name}/{domain_name}: 100-year cycle count no longer fits u64"
    );

    let mut domain = ClockDomain::new(ratio, MachineTime::ZERO);
    let cycles = domain
        .advance_to(MachineTime::from_ticks(session_ticks))
        .unwrap_or_else(|error| panic!("{profile_name}/{domain_name}: {error:?}"));

    assert_eq!(
        cycles, expected_cycles,
        "{profile_name}/{domain_name}: exact cycle conversion diverged"
    );
    assert_eq!(
        domain.phase(),
        0,
        "{profile_name}/{domain_name}: integral-second horizon left a remainder"
    );

    let snapshot = domain.snapshot();
    let restored = ClockDomain::restore(snapshot)
        .unwrap_or_else(|error| panic!("{profile_name}/{domain_name}: restore: {error:?}"));
    assert_eq!(
        restored.snapshot(),
        snapshot,
        "{profile_name}/{domain_name}: snapshot/restore changed state"
    );

    let next_edge = domain
        .edge_time_after(1)
        .unwrap_or_else(|error| panic!("{profile_name}/{domain_name}: next edge: {error:?}"));
    assert!(
        next_edge.whole_ticks().ticks() >= session_ticks
            && (next_edge.whole_ticks().ticks() > session_ticks
                || next_edge.fractional_numerator() > 0),
        "{profile_name}/{domain_name}: next edge is not after the session endpoint"
    );
}

#[test]
fn candidate_profiles_cover_one_hundred_year_session_without_u64_or_u128_overflow() {
    for candidate in CANDIDATES {
        assert_domain_covers_session(
            candidate.name,
            "z80",
            candidate.reference_hz,
            candidate.cpu_hz,
        );
        assert_domain_covers_session(
            candidate.name,
            "vdp",
            candidate.reference_hz,
            candidate.vdp_hz,
        );
        if let Some(psg_hz) = candidate.psg_hz {
            assert_domain_covers_session(
                candidate.name,
                "psg",
                candidate.reference_hz,
                psg_hz,
            );
        }
    }
}

#[test]
fn maximum_candidate_session_timestamp_is_below_u64_limit() {
    let max_ticks = CANDIDATES
        .iter()
        .map(|candidate| u128::from(candidate.reference_hz) * SESSION_SECONDS)
        .max()
        .unwrap();

    assert_eq!(max_ticks, 169_442_773_938_000_000);
    assert!(max_ticks < u128::from(u64::MAX));
}
