//! Reproducible device-local SMS1 PSG microbenchmark.
//!
//! Measures the digital state core only. It excludes CHRONOS, machine/bus,
//! PCM generation, DSP, mixer, CPAL, GUI and wall-clock pacing.
//!
//! Run:
//! cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg --example psg-microbench

use std::hint::black_box;
use std::time::Instant;

use sun_sms_psg::{
    NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
    ToneCounterWritePolicy,
};

const INPUT_CLOCK_HZ: u128 = 3_579_545;
const INPUT_CLOCKS_PER_SAMPLE: u128 = 357_954;
const SAMPLES: usize = 40;
const BULK_CHUNK: u128 = INPUT_CLOCKS_PER_SAMPLE;
const MEDIUM_CHUNK: u128 = 256;
const TICK_CHUNK: u128 = 16;

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    noise_control: u8,
    noise_counter: u16,
}

fn initial_state(scenario: Scenario) -> SmsPsgSnapshotV1 {
    SmsPsgSnapshotV1 {
        tone_periods: [0x0123, 0x0234, 0x0345],
        attenuation: [0, 4, 8, 12],
        noise_control: scenario.noise_control,
        latched_register: 0,
        input_divider_phase: 0,
        tone_counters: [0x0123, 0x0234, 0x0345],
        tone_outputs: [true, false, true],
        noise_counter: scenario.noise_counter,
        noise_counter_output: false,
        lfsr: 0x8000,
        noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
        tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
        noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
        tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
    }
}

fn advance(psg: &mut SmsPsg, clocks: u128, chunk: u128) {
    let mut remaining = clocks;
    while remaining != 0 {
        let step = remaining.min(chunk);
        psg.advance_input_clocks(black_box(step))
            .expect("benchmark scenario must remain supported");
        remaining -= step;
    }
}

fn checksum(state: SmsPsgSnapshotV1) -> u64 {
    let tones = state
        .tone_periods
        .iter()
        .fold(0_u64, |a, v| a.rotate_left(7) ^ u64::from(*v));
    let counters = state
        .tone_counters
        .iter()
        .fold(0_u64, |a, v| a.rotate_left(11) ^ u64::from(*v));
    tones
        ^ counters
        ^ u64::from(state.lfsr)
        ^ u64::from(state.noise_counter)
        ^ u64::from(state.input_divider_phase)
        ^ (state.noise_counter_output as u64)
}

fn percentile(sorted: &[u128], percentile: usize) -> u128 {
    let index = ((sorted.len() - 1) * percentile).div_ceil(100);
    sorted[index]
}

fn run_scenario(scenario: Scenario, chunk: u128) {
    let initial = initial_state(scenario);
    let mut psg = SmsPsg::new(initial).expect("valid initial PSG state");
    let expected_ticks = INPUT_CLOCKS_PER_SAMPLE / 16;

    let mut samples = Vec::with_capacity(SAMPLES);
    let started = Instant::now();
    let mut final_checksum = 0_u64;

    for sample_index in 0..SAMPLES {
        psg.restore(initial).expect("restore benchmark state");
        let sample_started = Instant::now();
        advance(&mut psg, INPUT_CLOCKS_PER_SAMPLE, chunk);
        let elapsed = sample_started.elapsed();
        let snapshot = black_box(psg.snapshot());
        final_checksum = final_checksum.rotate_left(5) ^ checksum(snapshot) ^ sample_index as u64;
        samples.push(elapsed.as_nanos());
        debug_assert_eq!(
            snapshot.input_divider_phase,
            (INPUT_CLOCKS_PER_SAMPLE % 16) as u8
        );
        debug_assert!(expected_ticks > 0);
    }

    let total = started.elapsed();
    samples.sort_unstable();
    let sum: u128 = samples.iter().sum();
    let mean = sum / SAMPLES as u128;
    let p50 = percentile(&samples, 50);
    let p95 = percentile(&samples, 95);
    let p99 = percentile(&samples, 99);
    let max = *samples.last().expect("non-empty samples");
    let total_virtual_seconds =
        (INPUT_CLOCKS_PER_SAMPLE as f64 / INPUT_CLOCK_HZ as f64) * SAMPLES as f64;
    let measured_seconds = sum as f64 / 1_000_000_000.0;
    let throughput = total_virtual_seconds / measured_seconds;
    let ns_per_tick = p50 as f64 / expected_ticks as f64;

    println!(
        "{},{},{},{},{},{},{},{},{:.6},{:.6},{}",
        scenario.name,
        chunk,
        SAMPLES,
        INPUT_CLOCKS_PER_SAMPLE,
        expected_ticks,
        p50,
        p95,
        p99,
        throughput,
        ns_per_tick,
        final_checksum
    );
    println!(
        "# mean_ns={mean}, max_ns={max}, wall_total_ns={}",
        total.as_nanos()
    );
}

fn main() {
    let scenarios = [
        Scenario {
            name: "fixed_noise_div16",
            noise_control: 0,
            noise_counter: 0x10,
        },
        Scenario {
            name: "fixed_noise_div32",
            noise_control: 1,
            noise_counter: 0x20,
        },
        Scenario {
            name: "fixed_noise_div64",
            noise_control: 2,
            noise_counter: 0x40,
        },
    ];

    println!("# benchmark=sun-sms-psg-device-local-v1");
    println!("# scope=digital_state_core_only; no_CHRONOS_bus_PCM_DSP_mixer_CPAL_or_GUI");
    println!("# virtual_input_clock_hz={INPUT_CLOCK_HZ}");
    println!("# samples={SAMPLES}; virtual_duration_per_sample_ms=100");
    println!(
        "# p50_p95_p99 are per-sample elapsed nanoseconds; throughput is emulated_seconds_per_wall_second"
    );
    println!(
        "scenario,chunk_input_clocks,samples,input_clocks_per_sample,internal_ticks_per_sample,p50_ns,p95_ns,p99_ns,emulated_seconds_per_wall_second,p50_ns_per_internal_tick,state_checksum"
    );

    for scenario in scenarios {
        for chunk in [BULK_CHUNK, MEDIUM_CHUNK, TICK_CHUNK] {
            run_scenario(scenario, chunk);
        }
    }
}
