//! Replay pinned ares v148 PSG trace records through the compiled SUN SMS PSG core.
//!
//! This is a disposable research example, not production emulation code.
//!
//! Run:
//! cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg --example ares-trace-compare -- <trace.bin> <expected-output-mismatches>

use std::env;
use std::error::Error;
use std::fs;

use sun_sms_psg::{
    NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
    ToneCounterWritePolicy,
};

const TRACE_MAGIC: &[u8; 8] = b"SUNPSG1\0";
const RECORD_SIZE: usize = 37;
const EXPECTED_TICKS: usize = 8_191;
const EXPECTED_FIRST_OUTPUT_MISMATCH_TICK: u64 = 479;

#[derive(Clone, Copy, Debug)]
struct TraceRecord {
    kind: u8,
    tick: u64,
    latch_type: u8,
    latch_channel: u8,
    tone0_counter: u16,
    tone0_pitch: u16,
    tone0_output: u8,
    tone0_volume: u8,
    tone2_counter: u16,
    tone2_pitch: u16,
    tone2_output: u8,
    tone2_volume: u8,
    noise_counter: u16,
    noise_lfsr: u16,
    noise_rate: u8,
    noise_enable: u8,
    noise_flip: u8,
    noise_output: u8,
    noise_volume: u8,
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

fn decode_record(bytes: &[u8]) -> TraceRecord {
    TraceRecord {
        kind: bytes[0],
        tick: read_u64(bytes, 1),
        latch_type: bytes[12],
        latch_channel: bytes[13],
        tone0_counter: read_u16(bytes, 14),
        tone0_pitch: read_u16(bytes, 16),
        tone0_output: bytes[18],
        tone0_volume: bytes[19],
        tone2_counter: read_u16(bytes, 20),
        tone2_pitch: read_u16(bytes, 22),
        tone2_output: bytes[24],
        tone2_volume: bytes[25],
        noise_counter: read_u16(bytes, 26),
        noise_lfsr: read_u16(bytes, 30),
        noise_rate: bytes[32],
        noise_enable: bytes[33],
        noise_flip: bytes[34],
        noise_output: bytes[35],
        noise_volume: bytes[36],
    }
}

fn load_trace(path: &str) -> Result<Vec<TraceRecord>, Box<dyn Error>> {
    let raw = fs::read(path)?;
    if raw.len() < TRACE_MAGIC.len() || &raw[..TRACE_MAGIC.len()] != TRACE_MAGIC {
        return Err(format!("{path}: invalid SUNPSG1 trace header").into());
    }
    let payload = &raw[TRACE_MAGIC.len()..];
    let (chunks, remainder) = payload.as_chunks::<RECORD_SIZE>();
    if !remainder.is_empty() {
        return Err(format!("{path}: truncated trace payload").into());
    }
    Ok(chunks.iter().map(|chunk| decode_record(chunk)).collect())
}

fn snapshot_from_ares(record: TraceRecord) -> Result<SmsPsgSnapshotV1, Box<dyn Error>> {
    let latched_register = record
        .latch_channel
        .checked_mul(2)
        .and_then(|value| value.checked_add(record.latch_type))
        .ok_or("invalid ares latch state")?;
    if latched_register > 7 {
        return Err(format!("invalid ares latch index: {latched_register}").into());
    }

    Ok(SmsPsgSnapshotV1 {
        tone_periods: [record.tone0_pitch, 1, record.tone2_pitch],
        attenuation: [
            record.tone0_volume,
            15,
            record.tone2_volume,
            record.noise_volume,
        ],
        noise_control: record.noise_rate | (record.noise_enable << 2),
        latched_register,
        input_divider_phase: 0,
        tone_counters: [record.tone0_counter, 1, record.tone2_counter],
        tone_outputs: [record.tone0_output != 0, true, record.tone2_output != 0],
        noise_counter: record.noise_counter,
        noise_counter_output: record.noise_flip != 0,
        lfsr: record.noise_lfsr,
        noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
        tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
        noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
        tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
    })
}

fn compare_trace(path: &str, expected_output_mismatches: usize) -> Result<(), Box<dyn Error>> {
    let records = load_trace(path)?;
    let post_writes: Vec<_> = records.iter().copied().filter(|r| r.kind == 2).collect();
    if post_writes.len() < 2 {
        return Err(format!("{path}: expected at least two post-write states").into());
    }

    // The second post-write state is the deterministic fixture state at PSG tick 1.
    // It includes the noise-control write and the following volume-latch write.
    let seed = post_writes[1];
    if seed.tick != 1 {
        return Err(format!("{path}: unexpected seed tick {}", seed.tick).into());
    }

    let initial = snapshot_from_ares(seed)?;
    let mut psg = SmsPsg::new(initial)?;
    let mut ticks_compared = 0usize;
    let mut internal_mismatches = 0usize;
    let mut output_mismatches = 0usize;
    let mut first_internal_mismatch = None;
    let mut first_output_mismatch = None;

    for record in records
        .iter()
        .copied()
        .filter(|r| r.kind == 3 && r.tick > seed.tick)
    {
        // One ares SMS PSG thread tick is one /16 internal clock supplied to SUN.
        psg.advance_input_clocks(16)?;
        let state = psg.snapshot();
        ticks_compared += 1;

        let internal_matches = state.noise_counter == record.noise_counter
            && u8::from(state.noise_counter_output) == record.noise_flip
            && state.lfsr == record.noise_lfsr;
        if !internal_matches {
            internal_mismatches += 1;
            if first_internal_mismatch.is_none() {
                first_internal_mismatch = Some((
                    record.tick,
                    state.noise_counter,
                    record.noise_counter,
                    state.noise_counter_output,
                    record.noise_flip,
                    state.lfsr,
                    record.noise_lfsr,
                ));
            }
        }

        let sun_output = u8::from(psg.channel_logic_levels()[3]);
        if sun_output != record.noise_output {
            output_mismatches += 1;
            if first_output_mismatch.is_none() {
                first_output_mismatch =
                    Some((record.tick, sun_output, record.noise_output, state.lfsr));
            }
        }
    }

    if ticks_compared != EXPECTED_TICKS {
        return Err(
            format!("{path}: compared {ticks_compared} ticks, expected {EXPECTED_TICKS}").into(),
        );
    }
    if internal_mismatches != 0 {
        return Err(format!(
            "{path}: internal state mismatch count {internal_mismatches}; first={first_internal_mismatch:?}"
        )
        .into());
    }
    if output_mismatches != expected_output_mismatches {
        return Err(format!(
            "{path}: output mismatch count {output_mismatches}, expected {expected_output_mismatches}; first={first_output_mismatch:?}"
        )
        .into());
    }
    let first_tick = first_output_mismatch.map(|m| m.0);
    if first_tick != Some(EXPECTED_FIRST_OUTPUT_MISMATCH_TICK) {
        return Err(format!(
            "{path}: first output mismatch tick {first_tick:?}, expected {EXPECTED_FIRST_OUTPUT_MISMATCH_TICK}"
        )
        .into());
    }

    println!(
        "PASS,{path},ticks={ticks_compared},internal_mismatches={internal_mismatches},output_mismatches={output_mismatches},first_output_mismatch_tick={}",
        first_tick.unwrap_or_default()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        return Err(format!(
            "usage: {} <ares-trace.bin> <expected-output-mismatches>",
            args.first()
                .map(String::as_str)
                .unwrap_or("ares-trace-compare")
        )
        .into());
    }
    let expected_output_mismatches: usize = args[2].parse()?;
    compare_trace(&args[1], expected_output_mismatches)
}
