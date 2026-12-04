//! Replay the event-level pinned Ares v148 output-latch trace through compiled SUN SMS PSG.
//!
//! Research-only differential harness. It does not modify production PSG code.
//!
//! Run:
//! cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-sms-psg --example ares-output-events-compare -- <events.bin>

use std::{collections::BTreeMap, env, error::Error, fs, io};

use sun_sms_psg::{
    NoiseClockModel, NoiseDividerWritePolicy, SmsPsg, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
    ToneCounterWritePolicy,
};

const MAGIC: &[u8; 8] = b"SUNPSGE1";
const HEADER_SIZE: usize = 16;
const RECORD_SIZE: usize = 31;

#[derive(Clone, Copy, Debug)]
struct Event {
    sequence: u64,
    tick: u64,
    kind: u8,
    data: u8,
    latch_type: u8,
    latch_channel: u8,
    counter: u16,
    pitch: u16,
    lfsr: u16,
    rate: u8,
    enable: u8,
    flip: u8,
    output: u8,
    volume: u8,
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn u64_at(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("8-byte field"))
}

fn decode(bytes: &[u8]) -> Event {
    Event {
        sequence: u64_at(bytes, 0),
        tick: u64_at(bytes, 8),
        kind: bytes[16],
        data: bytes[17],
        latch_type: bytes[18],
        latch_channel: bytes[19],
        counter: u16_at(bytes, 20),
        pitch: u16_at(bytes, 22),
        lfsr: u16_at(bytes, 24),
        rate: bytes[26],
        enable: bytes[27],
        flip: bytes[28],
        output: bytes[29],
        volume: bytes[30],
    }
}

fn load(path: &str) -> Result<Vec<Event>, Box<dyn Error>> {
    let bytes = fs::read(path)?;
    if bytes.len() < HEADER_SIZE || &bytes[..8] != MAGIC {
        return Err(format!("{path}: invalid SUNPSGE1 header").into());
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into()?);
    let record_size = u32::from_le_bytes(bytes[12..16].try_into()?);
    if version != 1 || record_size as usize != RECORD_SIZE {
        return Err(format!(
            "{path}: unsupported event trace version={version}, record_size={record_size}"
        )
        .into());
    }
    let payload = &bytes[HEADER_SIZE..];
    let (chunks, remainder) = payload.as_chunks::<RECORD_SIZE>();
    if !remainder.is_empty() {
        return Err(format!("{path}: truncated event payload").into());
    }
    let events: Vec<_> = chunks.iter().map(|chunk| decode(chunk)).collect();
    for (index, event) in events.iter().enumerate() {
        if event.sequence != index as u64 + 1 {
            return Err(format!(
                "{path}: event sequence discontinuity at index {index}: {}",
                event.sequence
            )
            .into());
        }
        if event.kind == 0 || event.kind > 11 {
            return Err(format!("{path}: unknown event kind {}", event.kind).into());
        }
    }
    Ok(events)
}

fn snapshot_from_event(event: Event) -> Result<SmsPsgSnapshotV1, Box<dyn Error>> {
    let latched_register = event
        .latch_channel
        .checked_mul(2)
        .and_then(|value| value.checked_add(event.latch_type))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid Ares latch index"))?;
    if latched_register > 7 {
        return Err(format!("invalid Ares latch index {latched_register}").into());
    }
    if event.lfsr == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Ares LFSR state is zero").into());
    }
    Ok(SmsPsgSnapshotV1 {
        // Tone channels are held at inert defaults by this fixture. The event
        // trace intentionally records only the noise state and its latch.
        tone_periods: [1, 1, 1],
        attenuation: [15, 15, 15, event.volume],
        noise_control: event.rate | (event.enable << 2),
        latched_register,
        input_divider_phase: 0,
        tone_counters: [1, 1, 1],
        tone_outputs: [true; 3],
        noise_counter: event.counter,
        noise_counter_output: event.flip != 0,
        lfsr: event.lfsr,
        noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
        tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
        noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
        tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
    })
}

fn run(path: &str) -> Result<(), Box<dyn Error>> {
    let events = load(path)?;
    let initial = events
        .iter()
        .copied()
        .find(|event| event.kind == 11)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "event trace has no power_after state",
            )
        })?;
    let initial_noise_pitch = initial.pitch;
    let mut psg = SmsPsg::new(snapshot_from_event(initial)?)?;

    let mut ticks = 0usize;
    let mut internal_mismatches = 0usize;
    let mut output_mismatches = 0usize;
    let mut first_internal = None;
    let mut first_output = None;
    // Candidate Ares-compatible output latch: reset low on power_after,
    // then sample the pre-shift LFSR bit on each noise shift. Writes and
    // mute state do not directly alter this latch.
    let mut latch_model_output = 0u8;
    let mut latch_model_initialized = false;
    let mut latch_model_mismatches = 0usize;
    let mut first_latch_model_mismatch = None;
    let mut power_reset_output_mismatches = 0usize;

    for event in events.iter().copied() {
        match event.kind {
            8 => {
                psg.write_data(event.data)?;
            }
            11 => {
                psg.restore(snapshot_from_event(event)?)?;
                latch_model_output = 0;
                latch_model_initialized = true;
                if event.output != 0 {
                    power_reset_output_mismatches += 1;
                }
            }
            5 => {
                if !latch_model_initialized {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "pre-shift event occurred before power_after initialization",
                    )
                    .into());
                }
                latch_model_output = (event.lfsr & 1) as u8;
            }
            1 => {
                psg.advance_input_clocks(16)?;
            }
            7 => {
                ticks += 1;
                if latch_model_initialized && latch_model_output != event.output {
                    latch_model_mismatches += 1;
                    if first_latch_model_mismatch.is_none() {
                        first_latch_model_mismatch = Some((
                            event.tick,
                            latch_model_output,
                            event.output,
                            event.lfsr,
                        ));
                    }
                }
                let state = psg.snapshot();
                let internal_match = state.noise_counter == event.counter
                    && u8::from(state.noise_counter_output) == event.flip
                    && state.lfsr == event.lfsr;
                if !internal_match {
                    internal_mismatches += 1;
                    if first_internal.is_none() {
                        first_internal = Some((
                            event.tick,
                            state.noise_counter,
                            event.counter,
                            u8::from(state.noise_counter_output),
                            event.flip,
                            state.lfsr,
                            event.lfsr,
                        ));
                    }
                }
                let sun_output = u8::from(psg.channel_logic_levels()[3]);
                if sun_output != event.output {
                    output_mismatches += 1;
                    if first_output.is_none() {
                        first_output = Some((event.tick, sun_output, event.output, state.lfsr));
                    }
                }
            }
            _ => {}
        }
    }

    let mut latch_after = BTreeMap::new();
    let mut lfsr_before = BTreeMap::new();
    let mut lfsr_after = BTreeMap::new();
    for event in events.iter().copied() {
        match event.kind {
            4 => {
                latch_after.insert(event.tick, event);
            }
            5 => {
                lfsr_before.insert(event.tick, event);
            }
            6 => {
                lfsr_after.insert(event.tick, event);
            }
            _ => {}
        }
    }
    if latch_after.len() != lfsr_before.len() || latch_after.len() != lfsr_after.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "latch and LFSR sub-event counts differ",
        )
        .into());
    }
    let mut pre_matches = 0usize;
    let mut post_matches = 0usize;
    for (tick, latch) in &latch_after {
        let before = lfsr_before.get(tick).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "missing pre-shift LFSR event")
        })?;
        let after = lfsr_after.get(tick).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "missing post-shift LFSR event")
        })?;
        if latch.output == (before.lfsr & 1) as u8 {
            pre_matches += 1;
        }
        if latch.output == (after.lfsr & 1) as u8 {
            post_matches += 1;
        }
    }

    if ticks == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no PSG clock exits were captured",
        )
        .into());
    }
    if internal_mismatches != 0 {
        return Err(format!(
            "SUN/Ares internal state mismatch count={internal_mismatches}, first={first_internal:?}"
        )
        .into());
    }
    if power_reset_output_mismatches != 0 || latch_model_mismatches != 0 {
        return Err(format!(
            "Ares pre-shift latch candidate mismatch: power_reset_output_mismatches={power_reset_output_mismatches}, clock_exit_mismatches={latch_model_mismatches}, first={first_latch_model_mismatch:?}"
        )
        .into());
    }

    println!(
        "PASS,{path},ticks={ticks},initial_noise_pitch={initial_noise_pitch},internal_mismatches={internal_mismatches},sun_output_mismatches={output_mismatches},first_sun_output_mismatch={first_output:?},ares_pre_shift_matches={pre_matches},ares_post_shift_matches={post_matches},ares_pre_shift_latch_model_mismatches={latch_model_mismatches},power_reset_output_mismatches={power_reset_output_mismatches}"
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: ares-output-events-compare <events.bin>",
        )
    })?;
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: ares-output-events-compare <events.bin>",
        )
        .into());
    }
    run(&path)
}
