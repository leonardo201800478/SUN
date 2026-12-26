use std::hint::black_box;
use std::time::{Duration, Instant};

use sun_sms_ym2413::{
    AttackRate15Transition, DampTransitionConfig, DampTransitionCoordination, EnvelopeStage,
    Ym2413ChannelInitialState, Ym2413Core, Ym2413PgSerialService, Ym2413SynthesisInitialState,
};

const CLOCKS_PER_ROTATION: u64 = 72;
const WARMUP_ROTATIONS: u64 = 2_000;
const MEASURED_ROTATIONS: u64 = 25_000;
const REPEATS: usize = 7;

#[derive(Clone, Copy)]
enum AdvancePath {
    Transactional,
    InPlace,
}

impl AdvancePath {
    const fn name(self) -> &'static str {
        match self {
            Self::Transactional => "transactional-clone",
            Self::InPlace => "in-place-serial",
        }
    }
}

fn candidate_service() -> Ym2413PgSerialService {
    let initial = Ym2413SynthesisInitialState {
        channels: std::array::from_fn(|channel| Ym2413ChannelInitialState {
            phase: [0x1000 * channel as u32, 0x1800 * channel as u32],
            envelope_level: [127; 2],
            envelope_stage: [EnvelopeStage::Damp; 2],
            envelope_key_on: [false; 2],
            feedback_history: [0; 2],
            previous_modulator_phase_index: None,
        }),
        pm_lfo_counter: 0,
        am_lfo_phase: 0,
        damp_config: DampTransitionConfig::new(
            124,
            DampTransitionCoordination::IndependentPerOperator,
            AttackRate15Transition::SkipAttackToDecay,
        )
        .expect("benchmark DAMP policy must be valid"),
    };

    Ym2413PgSerialService::with_initial_state(initial)
        .expect("explicit synthetic initial state must be valid")
}

fn advance(
    core: &mut Ym2413Core,
    service: &mut Ym2413PgSerialService,
    path: AdvancePath,
    clocks: u64,
) {
    match path {
        AdvancePath::Transactional => core
            .advance_input_clocks_with_pg_service(clocks, service)
            .expect("fixed benchmark trace must remain valid"),
        AdvancePath::InPlace => core
            .advance_input_clocks_with_pg_service_in_place(clocks, service)
            .expect("fixed benchmark trace must remain valid"),
    };
}

fn seeded_device(path: AdvancePath) -> (Ym2413Core, Ym2413PgSerialService) {
    let mut core = Ym2413Core::new();
    let mut service = candidate_service();

    // Fixed register-write trace: three writes for each of nine channels.
    // Values characterize software work only; they are not a game, hardware
    // reset profile, or claim about physical YM2413 presets/timing.
    for channel in 0_u8..9 {
        for (base, value) in [
            (0x10, channel.wrapping_mul(29).wrapping_add(0x31)),
            (0x20, channel.wrapping_mul(11).wrapping_add(0x25)),
            (0x30, channel.wrapping_mul(17).wrapping_add(0x42)),
        ] {
            core.write_address(base + channel);
            advance(&mut core, &mut service, path, CLOCKS_PER_ROTATION);
            core.write_data(value);
            advance(&mut core, &mut service, path, CLOCKS_PER_ROTATION);
        }
    }

    (core, service)
}

fn run_rotations(
    path: AdvancePath,
    rotations: u64,
) -> (Duration, Ym2413Core, Ym2413PgSerialService) {
    let (mut core, mut service) = seeded_device(path);
    for _ in 0..WARMUP_ROTATIONS {
        advance(&mut core, &mut service, path, CLOCKS_PER_ROTATION);
    }

    let start = Instant::now();
    for _ in 0..rotations {
        advance(&mut core, &mut service, path, CLOCKS_PER_ROTATION);
    }
    let elapsed = start.elapsed();
    black_box((&core, &service));
    (elapsed, core, service)
}

fn validate_paths_match() {
    let (mut transactional_core, mut transactional_service) =
        seeded_device(AdvancePath::Transactional);
    let (mut inplace_core, mut inplace_service) = seeded_device(AdvancePath::InPlace);

    for _ in 0..2_000 {
        advance(
            &mut transactional_core,
            &mut transactional_service,
            AdvancePath::Transactional,
            CLOCKS_PER_ROTATION,
        );
        advance(
            &mut inplace_core,
            &mut inplace_service,
            AdvancePath::InPlace,
            CLOCKS_PER_ROTATION,
        );
    }

    assert_eq!(transactional_core, inplace_core);
    assert_eq!(transactional_service, inplace_service);
}

fn summarize(name: &str, samples: &mut [Duration]) {
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
    let ns_per_rotation = median.as_nanos() / u128::from(MEASURED_ROTATIONS);
    let rotations_per_second = (u128::from(MEASURED_ROTATIONS) * 1_000_000_000) / median.as_nanos();

    println!(
        "path={name} samples={} rotations_per_sample={} p50_ns_per_rotation={ns_per_rotation} p95_ns={}",
        samples.len(),
        MEASURED_ROTATIONS,
        p95.as_nanos()
    );
    println!("path={name} p50_rotations_per_second={rotations_per_second}");
}

fn main() {
    validate_paths_match();

    for path in [AdvancePath::Transactional, AdvancePath::InPlace] {
        let _ = run_rotations(path, 1);
        let mut samples = Vec::with_capacity(REPEATS);
        for _ in 0..REPEATS {
            let (elapsed, core, service) = run_rotations(path, MEASURED_ROTATIONS);
            black_box((core.export_state(), service));
            samples.push(elapsed);
        }
        summarize(path.name(), &mut samples);
    }

    println!(
        "scope=software-slot-service-only input_clocks_per_rotation={CLOCKS_PER_ROTATION} warmup_rotations={WARMUP_ROTATIONS} workload=3_register_writes_per_channel_for_9_channels; synthetic_initial_state=true; not_gameplay_or_hardware_evidence"
    );
}
