#![forbid(unsafe_code)]

//! Independent SUN V2 YM2413 (OPLL) digital synthesis core.
//!
//! Ownership and temporal contract:
//! - CHRONOS (via the owning machine) is the sole temporal authority and supplies
//!   exact chip input-clock cycles (`advance_input_clocks` / `advance_input_clocks_into`).
//! - One YM2413 output sample is produced every `YM2413_INPUT_CLOCK_DIVIDER` (72)
//!   input clocks (18 operator slots × 4 input clocks).
//! - This crate performs zero heap allocations and zero floating-point math in
//!   the synthesis path. It does not own host audio APIs, resampling, or mixer gains.

pub mod tables;

use core::fmt;

use tables::{
    AM_LFO_PERIOD_SAMPLES, EG_INC_TABLE, EXP_TABLE, KSL1_TABLE, LOG_SINE_TABLE, ML_TABLE, PM_TABLE,
    PRESET_PATCHES, RHYTHM_PATCHES, am_lfo_attenuation,
};

/// Input clocks per completed 18-slot YM2413 output sample.
pub const YM2413_INPUT_CLOCK_DIVIDER: u8 = 72;
/// Number of FM channels on the YM2413.
pub const YM2413_CHANNEL_COUNT: usize = 9;
/// Number of addressable registers (6-bit address space 0x00..=0x3F).
pub const YM2413_REGISTER_COUNT: usize = 64;
/// Snapshot schema version for `SmsYm2413SnapshotV1`.
pub const SMS_YM2413_SNAPSHOT_VERSION: u16 = 1;

const PHASE_MASK: u32 = (1 << 19) - 1;
const PM_LFO_MASK: u16 = (1 << 13) - 1;
const EG_MAX_ATTENUATION: u8 = 127;
const EG_SILENCE_THRESHOLD: u8 = 124; // 0x7C — YM2413 mutes operator when (eg & 0x7C) == 0x7C
const LFSR_INITIAL_STATE: u32 = 1;

/// Errors returned by YM2413 snapshot restore or output-buffer operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ym2413Error {
    OutputBufferTooSmall { required: usize, provided: usize },
    UnsupportedSnapshotVersion { found: u16 },
    InvalidSnapshot,
}

impl fmt::Display for Ym2413Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutputBufferTooSmall { required, provided } => write!(
                f,
                "YM2413 output buffer too small: required {required}, provided {provided}"
            ),
            Self::UnsupportedSnapshotVersion { found } => {
                write!(f, "unsupported YM2413 snapshot version {found}")
            }
            Self::InvalidSnapshot => write!(f, "invalid YM2413 snapshot state"),
        }
    }
}

impl std::error::Error for Ym2413Error {}

/// Decoded per-operator patch parameters from an 8-byte instrument patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OperatorPatch {
    pub am: bool,
    pub pm: bool,
    pub sustained: bool,
    pub ksr: bool,
    pub mult: u8,
    pub ksl: u8,
    pub tl: u8,
    pub half_wave: bool,
    pub ar: u8,
    pub dr: u8,
    pub sl: u8,
    pub rr: u8,
}

/// Decoded two-operator instrument patch (modulator + carrier + feedback).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InstrumentPatch {
    pub modulator: OperatorPatch,
    pub carrier: OperatorPatch,
    pub feedback: u8,
}

impl InstrumentPatch {
    /// Decode an 8-byte YM2413 patch (registers 0x00..=0x07 format).
    #[inline]
    pub const fn from_bytes(bytes: [u8; 8]) -> Self {
        let modulator = OperatorPatch {
            am: bytes[0] & 0x80 != 0,
            pm: bytes[0] & 0x40 != 0,
            sustained: bytes[0] & 0x20 != 0,
            ksr: bytes[0] & 0x10 != 0,
            mult: bytes[0] & 0x0F,
            ksl: (bytes[2] >> 6) & 0x03,
            tl: bytes[2] & 0x3F,
            half_wave: bytes[3] & 0x08 != 0,
            ar: (bytes[4] >> 4) & 0x0F,
            dr: bytes[4] & 0x0F,
            sl: (bytes[6] >> 4) & 0x0F,
            rr: bytes[6] & 0x0F,
        };
        let carrier = OperatorPatch {
            am: bytes[1] & 0x80 != 0,
            pm: bytes[1] & 0x40 != 0,
            sustained: bytes[1] & 0x20 != 0,
            ksr: bytes[1] & 0x10 != 0,
            mult: bytes[1] & 0x0F,
            ksl: (bytes[3] >> 6) & 0x03,
            tl: 0,
            half_wave: bytes[3] & 0x10 != 0,
            ar: (bytes[5] >> 4) & 0x0F,
            dr: bytes[5] & 0x0F,
            sl: (bytes[7] >> 4) & 0x0F,
            rr: bytes[7] & 0x0F,
        };
        Self {
            modulator,
            carrier,
            feedback: bytes[3] & 0x07,
        }
    }
}

/// Envelope generator stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EnvelopeStage {
    Damp = 0,
    Attack = 1,
    Decay = 2,
    Sustain = 3,
    Release = 4,
}

/// Per-operator runtime state (PG + EG).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperatorState {
    pub phase: u32,
    pub eg_level: u8,
    pub eg_stage: EnvelopeStage,
}

impl Default for OperatorState {
    fn default() -> Self {
        Self {
            phase: 0,
            eg_level: EG_MAX_ATTENUATION,
            eg_stage: EnvelopeStage::Release,
        }
    }
}

/// Per-channel runtime state (2 operators + feedback history + cached params).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChannelState {
    pub modulator: OperatorState,
    pub carrier: OperatorState,
    pub fb_history: [i16; 2],
    pub fnum: u16,
    pub block: u8,
    pub key_on: bool,
    pub sustain_on: bool,
    pub instrument: u8,
    pub volume: u8,
}

/// Exact integer digital output produced at one YM2413 sample boundary (every 72 input clocks).
///
/// `melody_sum` is the signed sum of active melody carriers; `rhythm_sum` is the
/// signed sum of active rhythm percussion outputs (0 when rhythm mode is disabled).
/// `mixed_sum` is `melody_sum + rhythm_sum`, representing the combined digital DAC sum
/// before any downstream profile-selected gain or host resampling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ym2413DigitalOutput {
    pub melody_sum: i32,
    pub rhythm_sum: i32,
    pub mixed_sum: i32,
}

/// Complete, versioned, process-local snapshot of `SmsYm2413`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsYm2413SnapshotV1 {
    pub version: u16,
    pub address_latch: u8,
    pub registers: [u8; YM2413_REGISTER_COUNT],
    pub channels: [ChannelState; YM2413_CHANNEL_COUNT],
    pub rhythm_enabled: bool,
    pub rhythm_keys: u8,
    pub clock_divider_remainder: u8,
    pub eg_timer: u32,
    pub pm_lfo_counter: u16,
    pub am_lfo_phase: u16,
    pub noise_lfsr: u32,
    pub current_output: Ym2413DigitalOutput,
}

/// SUN V2 YM2413 (OPLL) digital sound chip core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsYm2413 {
    address_latch: u8,
    registers: [u8; YM2413_REGISTER_COUNT],
    user_patch: InstrumentPatch,
    channels: [ChannelState; YM2413_CHANNEL_COUNT],
    rhythm_enabled: bool,
    rhythm_keys: u8,
    clock_divider_remainder: u8,
    eg_timer: u32,
    pm_lfo_counter: u16,
    am_lfo_phase: u16,
    noise_lfsr: u32,
    current_output: Ym2413DigitalOutput,
}

impl Default for SmsYm2413 {
    fn default() -> Self {
        Self::new()
    }
}

impl SmsYm2413 {
    /// Create a freshly reset YM2413 core.
    pub const fn new() -> Self {
        let mut registers = [0u8; YM2413_REGISTER_COUNT];
        // Initialize channel volumes to silent (0x0F) on reset so unconfigured channels stay silent.
        let mut ch = 0;
        while ch < YM2413_CHANNEL_COUNT {
            registers[0x30 + ch] = 0x0F;
            ch += 1;
        }
        let default_op = OperatorState {
            phase: 0,
            eg_level: EG_MAX_ATTENUATION,
            eg_stage: EnvelopeStage::Release,
        };
        let default_channel = ChannelState {
            modulator: default_op,
            carrier: default_op,
            fb_history: [0, 0],
            fnum: 0,
            block: 0,
            key_on: false,
            sustain_on: false,
            instrument: 0,
            volume: 0x0F,
        };
        Self {
            address_latch: 0,
            registers,
            user_patch: InstrumentPatch::from_bytes([0; 8]),
            channels: [default_channel; YM2413_CHANNEL_COUNT],
            rhythm_enabled: false,
            rhythm_keys: 0,
            clock_divider_remainder: 0,
            eg_timer: 0,
            pm_lfo_counter: 0,
            am_lfo_phase: 0,
            noise_lfsr: LFSR_INITIAL_STATE,
            current_output: Ym2413DigitalOutput {
                melody_sum: 0,
                rhythm_sum: 0,
                mixed_sum: 0,
            },
        }
    }

    /// Reset all registers, operators, envelopes, LFOs, LFSR, and divider phase.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Latch a 6-bit register address (SMS port `$F0`).
    #[inline]
    pub fn write_address(&mut self, value: u8) {
        self.address_latch = value & 0x3F;
    }

    /// Return the currently latched register address.
    #[inline]
    pub const fn address_latch(&self) -> u8 {
        self.address_latch
    }

    /// Write a data byte to the currently latched register (SMS port `$F1`).
    #[inline]
    pub fn write_data(&mut self, value: u8) {
        self.write_register(self.address_latch, value);
    }

    /// Direct register write (address masked to 6 bits `0x00..=0x3F`).
    pub fn write_register(&mut self, address: u8, value: u8) {
        let addr = (address & 0x3F) as usize;
        self.registers[addr] = value;

        match addr {
            0x00..=0x07 => {
                self.user_patch = InstrumentPatch::from_bytes([
                    self.registers[0x00],
                    self.registers[0x01],
                    self.registers[0x02],
                    self.registers[0x03],
                    self.registers[0x04],
                    self.registers[0x05],
                    self.registers[0x06],
                    self.registers[0x07],
                ]);
            }
            0x0E => {
                let prev_rhythm = self.rhythm_enabled;
                let prev_keys = self.rhythm_keys;
                self.rhythm_enabled = value & 0x20 != 0;
                self.rhythm_keys = value & 0x1F;

                if self.rhythm_enabled {
                    let newly_on = self.rhythm_keys & !prev_keys;
                    let newly_off = prev_keys & !self.rhythm_keys;
                    // Bit 4: BD (ch 6 mod+car)
                    if newly_on & 0x10 != 0 {
                        key_on_operator(&mut self.channels[6].modulator, true);
                        key_on_operator(&mut self.channels[6].carrier, true);
                    } else if newly_off & 0x10 != 0 {
                        key_off_operator(&mut self.channels[6].modulator);
                        key_off_operator(&mut self.channels[6].carrier);
                    }
                    // Bit 0: HH (ch 7 mod)
                    if newly_on & 0x01 != 0 {
                        key_on_operator(&mut self.channels[7].modulator, false);
                    } else if newly_off & 0x01 != 0 {
                        key_off_operator(&mut self.channels[7].modulator);
                    }
                    // Bit 3: SD (ch 7 car)
                    if newly_on & 0x08 != 0 {
                        key_on_operator(&mut self.channels[7].carrier, false);
                    } else if newly_off & 0x08 != 0 {
                        key_off_operator(&mut self.channels[7].carrier);
                    }
                    // Bit 2: TOM (ch 8 mod)
                    if newly_on & 0x04 != 0 {
                        key_on_operator(&mut self.channels[8].modulator, true);
                    } else if newly_off & 0x04 != 0 {
                        key_off_operator(&mut self.channels[8].modulator);
                    }
                    // Bit 1: TC (ch 8 car)
                    if newly_on & 0x02 != 0 {
                        key_on_operator(&mut self.channels[8].carrier, false);
                    } else if newly_off & 0x02 != 0 {
                        key_off_operator(&mut self.channels[8].carrier);
                    }
                } else if prev_rhythm {
                    // Leaving rhythm mode releases rhythm voices on channels 6..=8.
                    for channel in self.channels.iter_mut().skip(6) {
                        key_off_operator(&mut channel.modulator);
                        key_off_operator(&mut channel.carrier);
                    }
                }
            }
            0x10..=0x18 => {
                let ch = addr - 0x10;
                self.channels[ch].fnum = (self.channels[ch].fnum & 0x0100) | u16::from(value);
            }
            0x20..=0x28 => {
                let ch = addr - 0x20;
                let prev_key_on = self.channels[ch].key_on;
                let next_key_on = value & 0x10 != 0;
                self.channels[ch].fnum =
                    (self.channels[ch].fnum & 0x00FF) | (u16::from(value & 0x01) << 8);
                self.channels[ch].block = (value >> 1) & 0x07;
                self.channels[ch].key_on = next_key_on;
                self.channels[ch].sustain_on = value & 0x20 != 0;

                if !(self.rhythm_enabled && ch >= 6) {
                    if next_key_on && !prev_key_on {
                        let patch = self.channel_patch(ch);
                        // Enter DAMP if carrier is still audible, or jump directly to ATTACK
                        // when already silent (matches YM2413 damp-to-attack semantics).
                        start_melody_key_on(&mut self.channels[ch], patch);
                    } else if !next_key_on && prev_key_on {
                        key_off_operator(&mut self.channels[ch].modulator);
                        key_off_operator(&mut self.channels[ch].carrier);
                    }
                }
            }
            0x30..=0x38 => {
                let ch = addr - 0x30;
                self.channels[ch].instrument = (value >> 4) & 0x0F;
                self.channels[ch].volume = value & 0x0F;
            }
            _ => {}
        }
    }

    /// Read a raw register value (diagnostic/inspection only; YM2413 has no register read bus).
    #[inline]
    pub const fn register(&self, address: u8) -> u8 {
        self.registers[(address & 0x3F) as usize]
    }

    /// Return the decoded active instrument patch for melody channel `0..9`.
    #[inline]
    pub const fn channel_patch(&self, channel: usize) -> InstrumentPatch {
        let inst = self.channels[channel].instrument;
        if inst == 0 {
            self.user_patch
        } else {
            InstrumentPatch::from_bytes(PRESET_PATCHES[(inst - 1) as usize])
        }
    }

    /// Return immutable channel state for diagnostics/tests.
    #[inline]
    pub const fn channel_state(&self, channel: usize) -> ChannelState {
        self.channels[channel]
    }

    /// Return the latest committed integer digital output sample.
    #[inline]
    pub const fn current_output(&self) -> Ym2413DigitalOutput {
        self.current_output
    }

    /// Return the exact sub-sample input-clock remainder (`0..72`).
    #[inline]
    pub const fn clock_divider_remainder(&self) -> u8 {
        self.clock_divider_remainder
    }

    /// Advance the YM2413 by `input_clocks` chip input cycles (supplied by CHRONOS),
    /// returning the number of completed 72-clock output samples produced.
    #[inline]
    pub fn advance_input_clocks(&mut self, input_clocks: u128) -> u64 {
        let total = u128::from(self.clock_divider_remainder) + input_clocks;
        let divider = u128::from(YM2413_INPUT_CLOCK_DIVIDER);
        let samples = (total / divider) as u64;
        self.clock_divider_remainder = (total % divider) as u8;
        for _ in 0..samples {
            self.current_output = self.step_sample();
        }
        samples
    }

    /// Advance the YM2413 by `input_clocks` chip input cycles and write every
    /// completed 72-clock output sample into `output`.
    pub fn advance_input_clocks_into(
        &mut self,
        input_clocks: u128,
        output: &mut [Ym2413DigitalOutput],
    ) -> Result<usize, Ym2413Error> {
        let total = u128::from(self.clock_divider_remainder) + input_clocks;
        let divider = u128::from(YM2413_INPUT_CLOCK_DIVIDER);
        let samples = (total / divider) as usize;
        if samples > output.len() {
            return Err(Ym2413Error::OutputBufferTooSmall {
                required: samples,
                provided: output.len(),
            });
        }
        self.clock_divider_remainder = (total % divider) as u8;
        for slot in output.iter_mut().take(samples) {
            let sample = self.step_sample();
            self.current_output = sample;
            *slot = sample;
        }
        Ok(samples)
    }

    /// Generate exactly one YM2413 output sample (one 18-slot / 72-input-clock rotation).
    #[inline]
    pub fn step_sample(&mut self) -> Ym2413DigitalOutput {
        // 1. Advance global counters (EG timer, PM LFO, AM LFO, 23-bit rhythm LFSR).
        self.eg_timer = self.eg_timer.wrapping_add(1);
        self.pm_lfo_counter = self.pm_lfo_counter.wrapping_add(1) & PM_LFO_MASK;
        self.am_lfo_phase += 1;
        if self.am_lfo_phase >= AM_LFO_PERIOD_SAMPLES {
            self.am_lfo_phase = 0;
        }
        // Advance 23-bit LFSR (18 slot shifts per sample; when rhythm mode is active
        // we advance per-sample deterministically).
        let noise_bit = self.advance_lfsr();

        let pm_pos = (self.pm_lfo_counter >> 10) as usize;
        let am_val = am_lfo_attenuation(self.am_lfo_phase);
        let eg_timer = self.eg_timer;

        let melody_channels = if self.rhythm_enabled { 6 } else { 9 };
        let mut melody_sum: i32 = 0;

        // 2. Synthesize active melody channels (0..6 or 0..9).
        for ch_idx in 0..melody_channels {
            let patch = self.channel_patch(ch_idx);
            let ch = &mut self.channels[ch_idx];

            // Fast path: if both carrier and modulator are silent in Release and key_on is false,
            // skip operator synthesis (EG is already saturated at 127 and phase is unobservable
            // until next key-on resets it).
            if !ch.key_on
                && ch.carrier.eg_stage == EnvelopeStage::Release
                && ch.carrier.eg_level >= EG_MAX_ATTENUATION
                && ch.modulator.eg_stage == EnvelopeStage::Release
                && ch.modulator.eg_level >= EG_MAX_ATTENUATION
            {
                continue;
            }

            let ksl_base = KSL1_TABLE[ch.block as usize][((ch.fnum >> 5) & 0x0F) as usize];

            // Advance modulator PG & EG.
            let mod_phase_reset = step_envelope(
                &mut ch.modulator,
                &patch.modulator,
                ch.fnum,
                ch.block,
                ch.key_on,
                ch.sustain_on,
                false,
                eg_timer,
            );
            if mod_phase_reset {
                ch.modulator.phase = 0;
            }
            let mod_step = phase_step(
                ch.fnum,
                ch.block,
                patch.modulator.mult,
                patch.modulator.pm,
                pm_pos,
            );
            ch.modulator.phase = ch.modulator.phase.wrapping_add(mod_step) & PHASE_MASK;

            // Advance carrier PG & EG.
            let car_phase_reset = step_envelope(
                &mut ch.carrier,
                &patch.carrier,
                ch.fnum,
                ch.block,
                ch.key_on,
                ch.sustain_on,
                true,
                eg_timer,
            );
            if car_phase_reset {
                ch.carrier.phase = 0;
                ch.modulator.phase = 0;
            }
            let car_step = phase_step(
                ch.fnum,
                ch.block,
                patch.carrier.mult,
                patch.carrier.pm,
                pm_pos,
            );
            ch.carrier.phase = ch.carrier.phase.wrapping_add(car_step) & PHASE_MASK;

            // Evaluate modulator with self-feedback.
            let fb_offset = if patch.feedback == 0 {
                0i32
            } else {
                (i32::from(ch.fb_history[0]) + i32::from(ch.fb_history[1])) >> (8 - patch.feedback)
            };
            let mod_phase_idx =
                (((ch.modulator.phase >> 9) as i32).wrapping_add(fb_offset) & 0x03FF) as u16;
            let mod_ksl = ksl_scale(ksl_base, patch.modulator.ksl);
            let mod_am = if patch.modulator.am { am_val } else { 0 };
            let mod_atten = (u16::from(patch.modulator.tl) * 2
                + u16::from(mod_ksl)
                + u16::from(ch.modulator.eg_level)
                + u16::from(mod_am))
            .min(127) as u8;

            let mod_out = if ch.modulator.eg_level >= EG_SILENCE_THRESHOLD {
                0i16
            } else {
                evaluate_operator_raw(mod_phase_idx, mod_atten, patch.modulator.half_wave)
            };
            ch.fb_history[1] = ch.fb_history[0];
            ch.fb_history[0] = mod_out;

            // Evaluate carrier modulated by (mod_out << 1).
            if ch.carrier.eg_level < EG_SILENCE_THRESHOLD {
                let car_phase_idx = (((ch.carrier.phase >> 9) as i32)
                    .wrapping_add(i32::from(mod_out) << 1)
                    & 0x03FF) as u16;
                let car_ksl = ksl_scale(ksl_base, patch.carrier.ksl);
                let car_am = if patch.carrier.am { am_val } else { 0 };
                let car_atten = (u16::from(ch.volume) * 8
                    + u16::from(car_ksl)
                    + u16::from(ch.carrier.eg_level)
                    + u16::from(car_am))
                .min(127) as u8;
                let car_out =
                    evaluate_operator_raw(car_phase_idx, car_atten, patch.carrier.half_wave) >> 4;
                melody_sum += i32::from(car_out);
            }
        }

        // 3. Synthesize rhythm channels (6, 7, 8) when rhythm mode is active.
        let rhythm_sum = if self.rhythm_enabled {
            self.step_rhythm(pm_pos, am_val, eg_timer, noise_bit)
        } else {
            0
        };

        Ym2413DigitalOutput {
            melody_sum,
            rhythm_sum,
            mixed_sum: melody_sum + rhythm_sum,
        }
    }

    #[inline]
    fn advance_lfsr(&mut self) -> u32 {
        let bit = self.noise_lfsr & 1;
        if bit != 0 {
            self.noise_lfsr ^= 0x0080_0302;
        }
        self.noise_lfsr >>= 1;
        if self.noise_lfsr == 0 {
            self.noise_lfsr = LFSR_INITIAL_STATE;
        }
        bit
    }

    #[inline]
    fn step_rhythm(&mut self, pm_pos: usize, am_val: u8, eg_timer: u32, noise_bit: u32) -> i32 {
        let mut sum: i32 = 0;

        // --- Bass Drum (Channel 6: 2-op modulator + carrier) ---
        {
            let patch = InstrumentPatch::from_bytes(RHYTHM_PATCHES[0]);
            let ch = &mut self.channels[6];
            let key_on = self.rhythm_keys & 0x10 != 0;
            let ksl_base = KSL1_TABLE[ch.block as usize][((ch.fnum >> 5) & 0x0F) as usize];

            if step_envelope(
                &mut ch.modulator,
                &patch.modulator,
                ch.fnum,
                ch.block,
                key_on,
                false,
                false,
                eg_timer,
            ) {
                ch.modulator.phase = 0;
            }
            if step_envelope(
                &mut ch.carrier,
                &patch.carrier,
                ch.fnum,
                ch.block,
                key_on,
                false,
                true,
                eg_timer,
            ) {
                ch.carrier.phase = 0;
                ch.modulator.phase = 0;
            }
            ch.modulator.phase = ch.modulator.phase.wrapping_add(phase_step(
                ch.fnum,
                ch.block,
                patch.modulator.mult,
                patch.modulator.pm,
                pm_pos,
            )) & PHASE_MASK;
            ch.carrier.phase = ch.carrier.phase.wrapping_add(phase_step(
                ch.fnum,
                ch.block,
                patch.carrier.mult,
                patch.carrier.pm,
                pm_pos,
            )) & PHASE_MASK;

            let fb_offset = if patch.feedback == 0 {
                0
            } else {
                (i32::from(ch.fb_history[0]) + i32::from(ch.fb_history[1])) >> (8 - patch.feedback)
            };
            let mod_phase =
                (((ch.modulator.phase >> 9) as i32).wrapping_add(fb_offset) & 0x03FF) as u16;
            let mod_atten = (u16::from(patch.modulator.tl) * 2
                + u16::from(ksl_scale(ksl_base, patch.modulator.ksl))
                + u16::from(ch.modulator.eg_level)
                + u16::from(if patch.modulator.am { am_val } else { 0 }))
            .min(127) as u8;
            let mod_out = if ch.modulator.eg_level >= EG_SILENCE_THRESHOLD {
                0
            } else {
                evaluate_operator_raw(mod_phase, mod_atten, patch.modulator.half_wave)
            };
            ch.fb_history[1] = ch.fb_history[0];
            ch.fb_history[0] = mod_out;

            if ch.carrier.eg_level < EG_SILENCE_THRESHOLD {
                let car_phase = (((ch.carrier.phase >> 9) as i32)
                    .wrapping_add(i32::from(mod_out) << 1)
                    & 0x03FF) as u16;
                let car_atten = (u16::from(ch.volume) * 8
                    + u16::from(ksl_scale(ksl_base, patch.carrier.ksl))
                    + u16::from(ch.carrier.eg_level)
                    + u16::from(if patch.carrier.am { am_val } else { 0 }))
                .min(127) as u8;
                // BD is doubled on the RO output path (2x carrier weight).
                sum += i32::from(
                    evaluate_operator_raw(car_phase, car_atten, patch.carrier.half_wave) >> 4,
                ) * 2;
            }
        }

        // Shared rhythm phase bits from ch7 modulator (HH) and ch8 carrier (TC).
        let hh_patch = InstrumentPatch::from_bytes(RHYTHM_PATCHES[1]).modulator;
        let sd_patch = InstrumentPatch::from_bytes(RHYTHM_PATCHES[2]).carrier;
        let tom_patch = InstrumentPatch::from_bytes(RHYTHM_PATCHES[3]).modulator;
        let tc_patch = InstrumentPatch::from_bytes(RHYTHM_PATCHES[4]).carrier;

        let ch7_fnum = self.channels[7].fnum;
        let ch7_block = self.channels[7].block;
        let ch8_fnum = self.channels[8].fnum;
        let ch8_block = self.channels[8].block;

        self.channels[7].modulator.phase = self.channels[7].modulator.phase.wrapping_add(
            phase_step(ch7_fnum, ch7_block, hh_patch.mult, false, pm_pos),
        ) & PHASE_MASK;
        self.channels[7].carrier.phase = self.channels[7].carrier.phase.wrapping_add(phase_step(
            ch7_fnum,
            ch7_block,
            sd_patch.mult,
            false,
            pm_pos,
        )) & PHASE_MASK;
        self.channels[8].modulator.phase = self.channels[8].modulator.phase.wrapping_add(
            phase_step(ch8_fnum, ch8_block, tom_patch.mult, false, pm_pos),
        ) & PHASE_MASK;
        self.channels[8].carrier.phase = self.channels[8].carrier.phase.wrapping_add(phase_step(
            ch8_fnum,
            ch8_block,
            tc_patch.mult,
            false,
            pm_pos,
        )) & PHASE_MASK;

        let hh_p = self.channels[7].modulator.phase >> 9;
        let tc_p = self.channels[8].carrier.phase >> 9;
        let rm_bit = (((hh_p >> 2) ^ (hh_p >> 7)) & 1)
            | ((hh_p >> 3) & 1)
            | (((tc_p >> 5) ^ (tc_p >> 3)) & 1);

        // --- Hi-Hat (Ch 7 modulator, volume = reg 0x37 high nibble) ---
        {
            let hh_vol = (self.registers[0x37] >> 4) & 0x0F;
            let hh_on = self.rhythm_keys & 0x01 != 0;
            step_envelope(
                &mut self.channels[7].modulator,
                &hh_patch,
                ch7_fnum,
                ch7_block,
                hh_on,
                false,
                true,
                eg_timer,
            );
            if self.channels[7].modulator.eg_level < EG_SILENCE_THRESHOLD {
                let hh_phase: u16 = match (rm_bit != 0, noise_bit != 0) {
                    (true, true) => 0x02D0,
                    (true, false) => 0x0234,
                    (false, true) => 0x0034,
                    (false, false) => 0x00D0,
                };
                let atten = (u16::from(hh_vol) * 8 + u16::from(self.channels[7].modulator.eg_level))
                    .min(127) as u8;
                sum += i32::from(evaluate_operator_raw(hh_phase, atten, false) >> 4) * 2;
            }
        }

        // --- Snare Drum (Ch 7 carrier, volume = reg 0x37 low nibble) ---
        {
            let sd_vol = self.registers[0x37] & 0x0F;
            let sd_on = self.rhythm_keys & 0x08 != 0;
            step_envelope(
                &mut self.channels[7].carrier,
                &sd_patch,
                ch7_fnum,
                ch7_block,
                sd_on,
                false,
                true,
                eg_timer,
            );
            if self.channels[7].carrier.eg_level < EG_SILENCE_THRESHOLD {
                let sd_bit = (hh_p >> 8) & 1;
                let sd_phase: u16 = (((sd_bit ^ noise_bit) << 8) | (sd_bit << 9)) as u16;
                let atten = (u16::from(sd_vol) * 8 + u16::from(self.channels[7].carrier.eg_level))
                    .min(127) as u8;
                sum += i32::from(evaluate_operator_raw(sd_phase, atten, false) >> 4) * 2;
            }
        }

        // --- Tom-Tom (Ch 8 modulator, volume = reg 0x38 high nibble) ---
        {
            let tom_vol = (self.registers[0x38] >> 4) & 0x0F;
            let tom_on = self.rhythm_keys & 0x04 != 0;
            if step_envelope(
                &mut self.channels[8].modulator,
                &tom_patch,
                ch8_fnum,
                ch8_block,
                tom_on,
                false,
                true,
                eg_timer,
            ) {
                self.channels[8].modulator.phase = 0;
            }
            if self.channels[8].modulator.eg_level < EG_SILENCE_THRESHOLD {
                let tom_phase = ((self.channels[8].modulator.phase >> 9) & 0x03FF) as u16;
                let atten = (u16::from(tom_vol) * 8
                    + u16::from(self.channels[8].modulator.eg_level))
                .min(127) as u8;
                sum += i32::from(evaluate_operator_raw(tom_phase, atten, false) >> 4) * 2;
            }
        }

        // --- Top Cymbal (Ch 8 carrier, volume = reg 0x38 low nibble) ---
        {
            let tc_vol = self.registers[0x38] & 0x0F;
            let tc_on = self.rhythm_keys & 0x02 != 0;
            step_envelope(
                &mut self.channels[8].carrier,
                &tc_patch,
                ch8_fnum,
                ch8_block,
                tc_on,
                false,
                true,
                eg_timer,
            );
            if self.channels[8].carrier.eg_level < EG_SILENCE_THRESHOLD {
                let tc_phase: u16 = if rm_bit != 0 { 0x0300 } else { 0x0100 };
                let atten = (u16::from(tc_vol) * 8 + u16::from(self.channels[8].carrier.eg_level))
                    .min(127) as u8;
                sum += i32::from(evaluate_operator_raw(tc_phase, atten, false) >> 4) * 2;
            }
        }

        sum
    }

    /// Capture a complete, deterministic snapshot of the YM2413 state.
    pub const fn snapshot(&self) -> SmsYm2413SnapshotV1 {
        SmsYm2413SnapshotV1 {
            version: SMS_YM2413_SNAPSHOT_VERSION,
            address_latch: self.address_latch,
            registers: self.registers,
            channels: self.channels,
            rhythm_enabled: self.rhythm_enabled,
            rhythm_keys: self.rhythm_keys,
            clock_divider_remainder: self.clock_divider_remainder,
            eg_timer: self.eg_timer,
            pm_lfo_counter: self.pm_lfo_counter,
            am_lfo_phase: self.am_lfo_phase,
            noise_lfsr: self.noise_lfsr,
            current_output: self.current_output,
        }
    }

    /// Restore a YM2413 core from a validated snapshot.
    pub fn restore(snapshot: SmsYm2413SnapshotV1) -> Result<Self, Ym2413Error> {
        if snapshot.version != SMS_YM2413_SNAPSHOT_VERSION {
            return Err(Ym2413Error::UnsupportedSnapshotVersion {
                found: snapshot.version,
            });
        }
        if snapshot.address_latch > 0x3F
            || snapshot.clock_divider_remainder >= YM2413_INPUT_CLOCK_DIVIDER
            || snapshot.pm_lfo_counter > PM_LFO_MASK
            || snapshot.am_lfo_phase >= AM_LFO_PERIOD_SAMPLES
            || snapshot.rhythm_keys > 0x1F
            || snapshot.noise_lfsr == 0
        {
            return Err(Ym2413Error::InvalidSnapshot);
        }
        for ch in &snapshot.channels {
            if ch.fnum > 0x01FF
                || ch.block > 7
                || ch.instrument > 15
                || ch.volume > 15
                || ch.modulator.phase > PHASE_MASK
                || ch.carrier.phase > PHASE_MASK
                || ch.modulator.eg_level > EG_MAX_ATTENUATION
                || ch.carrier.eg_level > EG_MAX_ATTENUATION
            {
                return Err(Ym2413Error::InvalidSnapshot);
            }
        }
        let user_patch = InstrumentPatch::from_bytes([
            snapshot.registers[0x00],
            snapshot.registers[0x01],
            snapshot.registers[0x02],
            snapshot.registers[0x03],
            snapshot.registers[0x04],
            snapshot.registers[0x05],
            snapshot.registers[0x06],
            snapshot.registers[0x07],
        ]);
        Ok(Self {
            address_latch: snapshot.address_latch,
            registers: snapshot.registers,
            user_patch,
            channels: snapshot.channels,
            rhythm_enabled: snapshot.rhythm_enabled,
            rhythm_keys: snapshot.rhythm_keys,
            clock_divider_remainder: snapshot.clock_divider_remainder,
            eg_timer: snapshot.eg_timer,
            pm_lfo_counter: snapshot.pm_lfo_counter,
            am_lfo_phase: snapshot.am_lfo_phase,
            noise_lfsr: snapshot.noise_lfsr,
            current_output: snapshot.current_output,
        })
    }
}

#[inline]
const fn ksl_scale(base: u8, ksl: u8) -> u8 {
    match ksl {
        0 => 0,
        1 => base,
        2 => base << 1,
        _ => base << 2,
    }
}

#[inline]
const fn phase_step(fnum: u16, block: u8, mult: u8, pm_enabled: bool, pm_pos: usize) -> u32 {
    let base = (fnum as i32) * 2
        + if pm_enabled {
            PM_TABLE[(fnum >> 6) as usize][pm_pos] as i32
        } else {
            0
        };
    let shifted = (base as u32) << block;
    (shifted * (ML_TABLE[(mult & 0x0F) as usize] as u32)) >> 2
}

#[inline]
const fn evaluate_operator_raw(phase_index: u16, attenuation: u8, half_wave: bool) -> i16 {
    let sign = phase_index & 0x0200 != 0;
    let mirror = phase_index & 0x0100 != 0;
    let idx = (phase_index & 0x00FF) as usize;
    let table_idx = if mirror { idx ^ 0xFF } else { idx };
    let mut log_sin = LOG_SINE_TABLE[table_idx];
    if sign && half_wave {
        log_sin = 0x0FFF;
    }
    let total = log_sin.wrapping_add((attenuation as u16) << 4);
    let mantissa_idx = ((total & 0x00FF) ^ 0x00FF) as usize;
    let exponent = ((total & 0x7F00) >> 8) as u32;
    let base = ((EXP_TABLE[mantissa_idx] as u32) << 1) | 0x0800;
    let mag = if exponent >= 32 {
        0
    } else {
        (base >> exponent) as i16
    };
    if sign { -mag } else { mag }
}

#[inline]
fn start_melody_key_on(ch: &mut ChannelState, patch: InstrumentPatch) {
    // If carrier is already nearly silent, start attack immediately and reset phase;
    // otherwise enter DAMP first so rapid retriggers do not click.
    if ch.carrier.eg_level >= EG_SILENCE_THRESHOLD {
        ch.modulator.phase = 0;
        ch.carrier.phase = 0;
        ch.modulator.eg_level = EG_MAX_ATTENUATION;
        ch.carrier.eg_level = EG_MAX_ATTENUATION;
        ch.modulator.eg_stage = if patch.modulator.ar == 15 {
            ch.modulator.eg_level = 0;
            EnvelopeStage::Decay
        } else {
            EnvelopeStage::Attack
        };
        ch.carrier.eg_stage = if patch.carrier.ar == 15 {
            ch.carrier.eg_level = 0;
            EnvelopeStage::Decay
        } else {
            EnvelopeStage::Attack
        };
    } else {
        ch.modulator.eg_stage = EnvelopeStage::Damp;
        ch.carrier.eg_stage = EnvelopeStage::Damp;
    }
}

#[inline]
fn key_on_operator(op: &mut OperatorState, reset_phase: bool) {
    if reset_phase {
        op.phase = 0;
    }
    op.eg_stage = EnvelopeStage::Attack;
}

#[inline]
fn key_off_operator(op: &mut OperatorState) {
    if op.eg_stage != EnvelopeStage::Release {
        op.eg_stage = EnvelopeStage::Release;
    }
}

#[inline]
const fn effective_eg_rate(base_rate: u8, ksr: bool, fnum: u16, block: u8) -> u8 {
    if base_rate == 0 {
        return 0;
    }
    let key_code = (block << 1) | ((fnum >> 8) as u8);
    let rks = if ksr { key_code } else { key_code >> 2 };
    let rate = (base_rate as u16) * 4 + (rks as u16);
    if rate > 63 { 63 } else { rate as u8 }
}

#[inline]
const fn eg_rate_step(rate: u8, eg_timer: u32) -> u8 {
    if rate == 0 {
        return 0;
    }
    let rate_hi = rate >> 2;
    let rate_lo = (rate & 0x03) as usize;
    if rate_hi < 12 {
        let shift = 11 - rate_hi;
        let mask = (1u32 << shift) - 1;
        if (eg_timer & mask) != 0 {
            return 0;
        }
        let cycle = ((eg_timer >> shift) & 0x07) as usize;
        EG_INC_TABLE[rate_lo][cycle]
    } else if rate_hi == 12 {
        let cycle = (eg_timer & 0x07) as usize;
        EG_INC_TABLE[rate_lo][cycle]
    } else if rate_hi == 13 {
        let cycle = (eg_timer & 0x07) as usize;
        EG_INC_TABLE[rate_lo][cycle] + 1
    } else if rate_hi == 14 {
        let cycle = (eg_timer & 0x07) as usize;
        EG_INC_TABLE[rate_lo][cycle] * 2 + 2
    } else {
        4
    }
}

/// Advance one operator's envelope generator by one output sample.
/// Returns `true` when DAMP finishes and requests a phase reset.
#[allow(clippy::too_many_arguments)]
#[inline]
fn step_envelope(
    op: &mut OperatorState,
    patch: &OperatorPatch,
    fnum: u16,
    block: u8,
    key_on: bool,
    sustain_on: bool,
    is_carrier: bool,
    eg_timer: u32,
) -> bool {
    match op.eg_stage {
        EnvelopeStage::Damp => {
            // Fixed damp base rate = 12 (effective rate 48..=63).
            let rate = effective_eg_rate(12, patch.ksr, fnum, block);
            let inc = eg_rate_step(rate, eg_timer);
            op.eg_level = op.eg_level.saturating_add(inc).min(EG_MAX_ATTENUATION);
            if op.eg_level >= EG_SILENCE_THRESHOLD {
                if key_on {
                    if patch.ar == 15 {
                        op.eg_level = 0;
                        op.eg_stage = EnvelopeStage::Decay;
                    } else {
                        op.eg_level = EG_MAX_ATTENUATION;
                        op.eg_stage = EnvelopeStage::Attack;
                    }
                    return true;
                } else {
                    op.eg_stage = EnvelopeStage::Release;
                }
            }
            false
        }
        EnvelopeStage::Attack => {
            if patch.ar == 15 {
                op.eg_level = 0;
                op.eg_stage = EnvelopeStage::Decay;
                return false;
            }
            let rate = effective_eg_rate(patch.ar, patch.ksr, fnum, block);
            let inc = eg_rate_step(rate, eg_timer);
            if inc > 0 {
                // Exponential attack curve: delta = ((level * inc) >> 4) + 1
                let delta = ((u16::from(op.eg_level) * u16::from(inc)) >> 4) as u8 + 1;
                op.eg_level = op.eg_level.saturating_sub(delta);
                if op.eg_level == 0 {
                    op.eg_stage = EnvelopeStage::Decay;
                }
            }
            false
        }
        EnvelopeStage::Decay => {
            let sl_target = if patch.sl == 15 {
                EG_SILENCE_THRESHOLD
            } else {
                patch.sl << 3
            };
            if op.eg_level >= sl_target {
                op.eg_stage = EnvelopeStage::Sustain;
                return false;
            }
            let rate = effective_eg_rate(patch.dr, patch.ksr, fnum, block);
            let inc = eg_rate_step(rate, eg_timer);
            op.eg_level = op.eg_level.saturating_add(inc).min(EG_MAX_ATTENUATION);
            if op.eg_level >= sl_target {
                op.eg_stage = EnvelopeStage::Sustain;
            }
            false
        }
        EnvelopeStage::Sustain => {
            // Sustained tones hold at SL while key_on; percussive tones decay at RR.
            if !patch.sustained {
                let rate = effective_eg_rate(patch.rr, patch.ksr, fnum, block);
                let inc = eg_rate_step(rate, eg_timer);
                op.eg_level = op.eg_level.saturating_add(inc).min(EG_MAX_ATTENUATION);
            }
            false
        }
        EnvelopeStage::Release => {
            if op.eg_level >= EG_MAX_ATTENUATION {
                return false;
            }
            let base_rate = if is_carrier {
                if sustain_on {
                    5
                } else if patch.sustained {
                    patch.rr
                } else {
                    7
                }
            } else if patch.sustained {
                patch.rr
            } else {
                7
            };
            let rate = effective_eg_rate(base_rate, patch.ksr, fnum, block);
            let inc = eg_rate_step(rate, eg_timer);
            op.eg_level = op.eg_level.saturating_add(inc).min(EG_MAX_ATTENUATION);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger_note(chip: &mut SmsYm2413, ch: u8, inst: u8, vol: u8, block: u8, fnum: u16) {
        chip.write_register(0x30 + ch, (inst << 4) | (vol & 0x0F));
        chip.write_register(0x10 + ch, (fnum & 0xFF) as u8);
        chip.write_register(
            0x20 + ch,
            0x10 | ((block & 0x07) << 1) | ((fnum >> 8) as u8 & 1),
        );
    }

    #[test]
    fn reset_state_is_silent_and_deterministic() {
        let mut chip = SmsYm2413::new();
        let mut out = [Ym2413DigitalOutput::default(); 64];
        let count = chip
            .advance_input_clocks_into(64 * u128::from(YM2413_INPUT_CLOCK_DIVIDER), &mut out)
            .unwrap();
        assert_eq!(count, 64);
        assert!(out.iter().all(|s| s.mixed_sum == 0));
    }

    #[test]
    fn all_15_internal_presets_produce_distinct_audible_waveforms() {
        let mut digests = [0u64; 15];
        for inst in 1u8..=15 {
            let mut chip = SmsYm2413::new();
            trigger_note(&mut chip, 0, inst, 0, 4, 0x0110);
            let mut peak = 0i32;
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            for _ in 0..512 {
                let s = chip.step_sample();
                peak = peak.max(s.melody_sum.abs());
                hash ^= s.melody_sum as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            assert!(
                peak > 20,
                "preset {inst} produced silent output (peak={peak})"
            );
            digests[(inst - 1) as usize] = hash;
        }
        // Every preset must produce a unique waveform digest.
        for i in 0..15 {
            for j in (i + 1)..15 {
                assert_ne!(
                    digests[i],
                    digests[j],
                    "presets {} and {} produced identical output",
                    i + 1,
                    j + 1
                );
            }
        }
    }

    #[test]
    fn custom_user_instrument_modulation_and_feedback_alter_waveform() {
        // Pure sine carrier (modulator TL = 63 -> muted, feedback = 0).
        let run_custom = |mod_tl: u8, fb: u8, half_wave: bool| {
            let mut chip = SmsYm2413::new();
            chip.write_address(0x00);
            chip.write_data(0x21); // mod: sustained, mult=1
            chip.write_address(0x01);
            chip.write_data(0x21); // car: sustained, mult=1
            chip.write_address(0x02);
            chip.write_data(mod_tl & 0x3F);
            chip.write_address(0x03);
            chip.write_data((fb & 0x07) | if half_wave { 0x10 } else { 0x00 });
            chip.write_address(0x04);
            chip.write_data(0xF0); // mod AR=15, DR=0
            chip.write_address(0x05);
            chip.write_data(0xF0); // car AR=15, DR=0
            chip.write_address(0x06);
            chip.write_data(0x00);
            chip.write_address(0x07);
            chip.write_data(0x00);
            trigger_note(&mut chip, 0, 0, 0, 4, 0x0120);
            let mut buf = [0i32; 256];
            for slot in &mut buf {
                *slot = chip.step_sample().melody_sum;
            }
            buf
        };

        let pure_sine = run_custom(63, 0, false);
        let modulated = run_custom(0, 0, false);
        let feedback = run_custom(0, 6, false);
        let half_wave = run_custom(63, 0, true);

        assert!(pure_sine.iter().any(|&v| v > 100));
        assert!(pure_sine.iter().any(|&v| v < -100));
        assert_ne!(pure_sine, modulated, "FM modulation must change waveform");
        assert_ne!(modulated, feedback, "self-feedback must change waveform");
        assert!(
            half_wave.iter().all(|&v| v >= 0),
            "carrier half-wave rectification must suppress negative half-cycle"
        );
    }

    #[test]
    fn higher_block_and_fnum_produce_higher_zero_crossing_frequency() {
        let count_crossings = |block: u8, fnum: u16| {
            let mut chip = SmsYm2413::new();
            chip.write_register(0x01, 0x21); // sustained, mult=1
            chip.write_register(0x02, 0x3F); // mod muted
            chip.write_register(0x05, 0xF0); // instant attack
            trigger_note(&mut chip, 0, 0, 0, block, fnum);
            let mut prev = 0i32;
            let mut crossings = 0usize;
            for _ in 0..2048 {
                let s = chip.step_sample().melody_sum;
                if prev <= 0 && s > 0 {
                    crossings += 1;
                }
                prev = s;
            }
            crossings
        };

        let low = count_crossings(3, 0x0100);
        let mid = count_crossings(4, 0x0100);
        let high = count_crossings(5, 0x0100);
        assert!(low > 5);
        assert!(mid > low * 3 / 2 && mid < low * 5 / 2);
        assert!(high > mid * 3 / 2 && high < mid * 5 / 2);
    }

    #[test]
    fn adsr_envelope_progresses_through_attack_decay_sustain_and_release() {
        let mut chip = SmsYm2413::new();
        chip.write_register(0x01, 0x21); // sustained carrier, mult=1
        chip.write_register(0x02, 0x3F); // mod muted
        chip.write_register(0x05, 0xA8); // AR=10, DR=8
        chip.write_register(0x07, 0x48); // SL=4 (target=32), RR=8
        trigger_note(&mut chip, 0, 0, 0, 4, 0x0100);

        assert_eq!(
            chip.channel_state(0).carrier.eg_stage,
            EnvelopeStage::Attack
        );

        // Advance until Attack reaches 0 -> Decay.
        let mut saw_decay = false;
        let mut saw_sustain = false;
        for _ in 0..20_000 {
            chip.step_sample();
            match chip.channel_state(0).carrier.eg_stage {
                EnvelopeStage::Decay => saw_decay = true,
                EnvelopeStage::Sustain => {
                    saw_sustain = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(saw_decay, "envelope must enter Decay after Attack");
        assert!(saw_sustain, "envelope must reach Sustain at SL");
        let sustain_level = chip.channel_state(0).carrier.eg_level;
        assert!((32..40).contains(&sustain_level));

        // Key-off transitions to Release and decays to full silence (127).
        chip.write_register(0x20, 0x08); // key_on = 0, block = 4
        assert_eq!(
            chip.channel_state(0).carrier.eg_stage,
            EnvelopeStage::Release
        );
        for _ in 0..40_000 {
            chip.step_sample();
        }
        assert_eq!(chip.channel_state(0).carrier.eg_level, EG_MAX_ATTENUATION);
        assert_eq!(chip.current_output().mixed_sum, 0);
    }

    #[test]
    fn volume_attenuation_is_monotonically_non_increasing() {
        let mut peaks = [0i32; 16];
        for vol in 0u8..16 {
            let mut chip = SmsYm2413::new();
            chip.write_register(0x01, 0x21);
            chip.write_register(0x02, 0x3F);
            chip.write_register(0x05, 0xF0);
            trigger_note(&mut chip, 0, 0, vol, 4, 0x0100);
            let mut peak = 0i32;
            for _ in 0..512 {
                peak = peak.max(chip.step_sample().melody_sum.abs());
            }
            peaks[vol as usize] = peak;
        }
        assert!(peaks[0] > 200);
        assert!(peaks[15] < peaks[0] / 8);
        assert!(peaks.windows(2).all(|w| w[0] >= w[1]), "peaks={peaks:?}");
    }

    #[test]
    fn rhythm_mode_synthesizes_all_five_percussion_voices() {
        for (bit, name) in [
            (0x10u8, "BD"),
            (0x08, "SD"),
            (0x04, "TOM"),
            (0x02, "TC"),
            (0x01, "HH"),
        ] {
            let mut chip = SmsYm2413::new();
            chip.write_register(0x16, 0x20);
            chip.write_register(0x26, 0x05);
            chip.write_register(0x17, 0x50);
            chip.write_register(0x27, 0x05);
            chip.write_register(0x18, 0xC0);
            chip.write_register(0x28, 0x01);
            chip.write_register(0x36, 0x00);
            chip.write_register(0x37, 0x00);
            chip.write_register(0x38, 0x00);
            chip.write_register(0x0E, 0x20 | bit);

            let mut peak = 0i32;
            for _ in 0..256 {
                let out = chip.step_sample();
                peak = peak.max(out.rhythm_sum.abs());
            }
            assert!(peak > 0, "rhythm voice {name} produced silence");
        }
    }

    #[test]
    fn continuous_partitioned_and_snapshot_restore_are_bit_identical() {
        let mut continuous = SmsYm2413::new();
        for ch in 0u8..9 {
            trigger_note(
                &mut continuous,
                ch,
                (ch % 15) + 1,
                ch % 4,
                3 + (ch % 3),
                0x0100 + u16::from(ch) * 19,
            );
        }
        let mut partitioned = continuous;

        // Advance continuous by 3000 input clocks in one call.
        let mut cont_samples = [Ym2413DigitalOutput::default(); 64];
        let cont_n = continuous
            .advance_input_clocks_into(3000, &mut cont_samples)
            .unwrap();

        // Advance partitioned in irregular prime-sized chunks with mid-run snapshot/restore.
        let mut part_samples = Vec::new();
        let chunks = [13u128, 71, 1, 200, 37, 500, 999, 1179];
        assert_eq!(chunks.iter().sum::<u128>(), 3000);
        for (i, &clocks) in chunks.iter().enumerate() {
            let mut tmp = [Ym2413DigitalOutput::default(); 32];
            let n = partitioned
                .advance_input_clocks_into(clocks, &mut tmp)
                .unwrap();
            part_samples.extend_from_slice(&tmp[..n]);
            if i == 3 {
                let snap = partitioned.snapshot();
                partitioned = SmsYm2413::restore(snap).unwrap();
            }
        }

        assert_eq!(cont_n, part_samples.len());
        assert_eq!(&cont_samples[..cont_n], part_samples.as_slice());
        assert_eq!(continuous.snapshot(), partitioned.snapshot());
    }

    #[test]
    fn snapshot_restore_rejects_corrupted_state() {
        let chip = SmsYm2413::new();
        let mut bad_ver = chip.snapshot();
        bad_ver.version = 99;
        assert_eq!(
            SmsYm2413::restore(bad_ver),
            Err(Ym2413Error::UnsupportedSnapshotVersion { found: 99 })
        );

        let mut bad_div = chip.snapshot();
        bad_div.clock_divider_remainder = YM2413_INPUT_CLOCK_DIVIDER;
        assert_eq!(
            SmsYm2413::restore(bad_div),
            Err(Ym2413Error::InvalidSnapshot)
        );
    }
}
