#![forbid(unsafe_code)]

//! SMS1 integrated PSG digital state core.
//!
//! The caller owns time and supplies PSG input-clock cycles. This crate does not
//! create a clock, render PCM, mix analog levels, or access a host audio device.

use core::fmt;

pub const INPUT_CLOCK_DIVIDER: u8 = 16;
pub const TONE_PERIOD_MASK: u16 = 0x03ff;
pub const SMS_LFSR_INITIAL_STATE: u16 = 0x8000;
pub const SMS_WHITE_NOISE_TAPS: u16 = 0x0009;

/// Explicit model for the fixed-rate noise counter and its LFSR clock edge.
///
/// The current implementation follows the SMS Power reverse-engineering model:
/// reloads 0x10/0x20/0x40 in the /16 internal domain, with an LFSR shift on each
/// rising edge of the noise-counter output. The Mark III manual's Clock/2,/4,/8
/// labels are not yet reconciled with these derived input-clock rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseClockModel {
    SmsPowerCounterObservation,
}

/// Policy for how a tone-period register write affects the active countdown.
///
/// The source documents immediate register visibility but does not fully specify
/// whether the active countdown is reloaded. The choice is explicit in the
/// snapshot instead of being hidden in the device implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneCounterWritePolicy {
    PreserveCurrentCounter,
    ReloadOnEveryTonePeriodByte,
}

/// Policy for the noise divider when the noise-control register is written.
///
/// SMS Power documents LFSR reinitialization. Divider-phase behavior is not
/// closed, so the caller must select an explicit model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseDividerWritePolicy {
    PreserveCurrentPhase,
    ReloadOnNoiseRegisterWrite,
}

/// Policy for noise rate 3 (Tone Generator 2 in zero-based naming).
///
/// The independent-counter model is available for comparison, but the default
/// project policy should remain BlockUnresolved until its phase relation is
/// accepted by the SMS profile evidence ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone2NoiseClockPolicy {
    BlockUnresolved,
    IndependentCounterObservation,
    /// Software-compatibility mode: uses Tone 2's period, clamping 0/1 to 1
    /// so games that select Tone 2 noise before loading Tone 2 do not halt.
    SmsCompatibilityClampToOne,
}

/// PSG register selected by the latch/data protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsgRegister {
    Tone0,
    Volume0,
    Tone1,
    Volume1,
    Tone2,
    Volume2,
    Noise,
    Volume3,
}

impl PsgRegister {
    pub const fn index(self) -> u8 {
        match self {
            Self::Tone0 => 0,
            Self::Volume0 => 1,
            Self::Tone1 => 2,
            Self::Volume1 => 3,
            Self::Tone2 => 4,
            Self::Volume2 => 5,
            Self::Noise => 6,
            Self::Volume3 => 7,
        }
    }

    const fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::Tone0),
            1 => Some(Self::Volume0),
            2 => Some(Self::Tone1),
            3 => Some(Self::Volume1),
            4 => Some(Self::Tone2),
            5 => Some(Self::Volume2),
            6 => Some(Self::Noise),
            7 => Some(Self::Volume3),
            _ => None,
        }
    }

    const fn tone_channel(self) -> Option<usize> {
        match self {
            Self::Tone0 => Some(0),
            Self::Tone1 => Some(1),
            Self::Tone2 => Some(2),
            _ => None,
        }
    }

    const fn volume_channel(self) -> Option<usize> {
        match self {
            Self::Volume0 => Some(0),
            Self::Volume1 => Some(1),
            Self::Volume2 => Some(2),
            Self::Volume3 => Some(3),
            _ => None,
        }
    }
}

/// Complete, explicit and copyable PSG device state.
///
/// No universal SMS1 power-on phase is inferred. Callers must provide register
/// values, divider phases, counters, output flip-flops and model policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsPsgSnapshotV1 {
    pub tone_periods: [u16; 3],
    pub attenuation: [u8; 4],
    pub noise_control: u8,
    pub latched_register: u8,
    pub input_divider_phase: u8,
    pub tone_counters: [u16; 3],
    pub tone_outputs: [bool; 3],
    pub noise_counter: u16,
    pub noise_counter_output: bool,
    pub lfsr: u16,
    pub noise_clock_model: NoiseClockModel,
    pub tone_counter_write_policy: ToneCounterWritePolicy,
    pub noise_divider_write_policy: NoiseDividerWritePolicy,
    pub tone2_noise_clock_policy: Tone2NoiseClockPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsgError {
    InvalidTonePeriod { channel: usize, value: u16 },
    InvalidAttenuation { channel: usize, value: u8 },
    InvalidNoiseControl(u8),
    InvalidLatchedRegister(u8),
    InvalidInputDividerPhase(u8),
    InvalidToneCounter { channel: usize, value: u16 },
    InvalidNoiseCounter(u16),
    ZeroLfsr,
    ArithmeticOverflow,
    Tone2NoiseClockBlocked,
    Tone2PeriodTooSmall(u16),
    OutputBufferTooSmall { required: usize, available: usize },
    OutputCountOverflow,
}

impl fmt::Display for PsgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PsgError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsgWriteEffect {
    pub register: PsgRegister,
    pub previous_value: u16,
    pub new_value: u16,
    pub lfsr_reinitialized: bool,
    pub noise_divider_phase_changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsgAdvanceReport {
    pub input_clocks: u128,
    pub internal_ticks: u128,
    pub divider_phase_after: u8,
}

/// Digital PSG output state captured immediately after one internal /16 tick.
///
/// This is not a voltage, analog waveform, mixed sample, or PCM value. It
/// preserves the four logical channel levels and their current attenuation
/// registers so a separate, explicitly selected DSP stage can consume them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsgDigitalOutput {
    pub channel_logic_levels: [bool; 4],
    pub attenuation: [u8; 4],
}

/// SMS1 integrated PSG state machine. It has no independent time source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmsPsg {
    state: SmsPsgSnapshotV1,
}

impl SmsPsg {
    /// Construct from a complete caller-supplied state.
    pub fn new(state: SmsPsgSnapshotV1) -> Result<Self, PsgError> {
        validate_snapshot(&state)?;
        Ok(Self { state })
    }

    /// Return the full device state, including all divider/counter phases.
    pub const fn snapshot(&self) -> SmsPsgSnapshotV1 {
        self.state
    }

    /// Atomically restore a complete device state after validating every field.
    pub fn restore(&mut self, state: SmsPsgSnapshotV1) -> Result<(), PsgError> {
        validate_snapshot(&state)?;
        self.state = state;
        Ok(())
    }

    pub const fn tone_periods(&self) -> [u16; 3] {
        self.state.tone_periods
    }

    pub const fn attenuation(&self) -> [u8; 4] {
        self.state.attenuation
    }

    pub const fn noise_control(&self) -> u8 {
        self.state.noise_control
    }

    pub const fn latched_register(&self) -> u8 {
        self.state.latched_register
    }

    pub const fn input_divider_phase(&self) -> u8 {
        self.state.input_divider_phase
    }

    pub const fn lfsr(&self) -> u16 {
        self.state.lfsr
    }

    /// Return logical channel bits, not voltages or PCM samples.
    ///
    /// Tone periods 0 and 1 are represented as constant logic-high, following
    /// the current SMS Power observation. The noise bit is post-shift LFSR bit 0.
    pub const fn channel_logic_levels(&self) -> [bool; 4] {
        [
            if self.state.tone_periods[0] <= 1 {
                true
            } else {
                self.state.tone_outputs[0]
            },
            if self.state.tone_periods[1] <= 1 {
                true
            } else {
                self.state.tone_outputs[1]
            },
            if self.state.tone_periods[2] <= 1 {
                true
            } else {
                self.state.tone_outputs[2]
            },
            self.state.lfsr & 1 != 0,
        ]
    }

    /// Capture the current logical channel state and attenuation registers.
    ///
    /// This is a digital chip-state snapshot, not a voltage or PCM sample. The
    /// caller decides when a confirmed PSG internal tick is sampled.
    pub const fn digital_output(&self) -> PsgDigitalOutput {
        PsgDigitalOutput {
            channel_logic_levels: self.channel_logic_levels(),
            attenuation: self.state.attenuation,
        }
    }

    /// Process one byte using the SMS latch/data protocol.
    ///
    /// Register writes become visible immediately. Tone writes update the
    /// 10-bit period register per byte; the selected register remains latched.
    pub fn write_data(&mut self, byte: u8) -> Result<PsgWriteEffect, PsgError> {
        let is_latch = byte & 0x80 != 0;
        let register = if is_latch {
            let index = (byte >> 4) & 0x07;
            PsgRegister::from_index(index).ok_or(PsgError::InvalidLatchedRegister(index))?
        } else {
            PsgRegister::from_index(self.state.latched_register).ok_or(
                PsgError::InvalidLatchedRegister(self.state.latched_register),
            )?
        };

        let data = if is_latch { byte & 0x0f } else { byte & 0x3f };
        let mut next = self.state;
        if is_latch {
            next.latched_register = register.index();
        }

        let effect = apply_register_write(&mut next, register, data, is_latch)?;
        validate_snapshot(&next)?;
        self.state = next;
        Ok(effect)
    }

    /// Advance by PSG input-clock cycles supplied by the machine/CHRONOS owner.
    ///
    /// The /16 divider remainder is preserved exactly. A blocked Tone-2 noise
    /// mode returns before mutation, so a caller never receives a partial advance.
    pub fn advance_input_clocks(
        &mut self,
        input_clocks: u128,
    ) -> Result<PsgAdvanceReport, PsgError> {
        if input_clocks == 0 {
            return Ok(PsgAdvanceReport {
                input_clocks: 0,
                internal_ticks: 0,
                divider_phase_after: self.state.input_divider_phase,
            });
        }

        let noise_reload = noise_counter_reload(&self.state)?;
        let total = u128::from(self.state.input_divider_phase)
            .checked_add(input_clocks)
            .ok_or(PsgError::ArithmeticOverflow)?;
        let internal_ticks = total >> 4;
        let divider_phase_after = (total & 0x0f) as u8;

        if internal_ticks <= 8 {
            for _ in 0..internal_ticks {
                tick_internal(&mut self.state, noise_reload);
            }
        } else {
            advance_state_bulk(&mut self.state, internal_ticks, noise_reload);
        }

        self.state.input_divider_phase = divider_phase_after;
        Ok(PsgAdvanceReport {
            input_clocks,
            internal_ticks,
            divider_phase_after,
        })
    }

    /// Advance PSG input clocks and write one digital output snapshot per
    /// internal /16 tick into caller-owned storage.
    ///
    /// Snapshots are captured after each tick, in deterministic chronological
    /// order. The caller owns all buffering and subsequent DSP/resampling.
    /// No PCM rate, voltage scale, analog filter, or host-device behavior is
    /// inferred here. Capacity and all arithmetic/model preconditions are
    /// validated before the PSG state or output buffer is mutated.
    pub fn advance_input_clocks_into(
        &mut self,
        input_clocks: u128,
        output: &mut [PsgDigitalOutput],
    ) -> Result<PsgAdvanceReport, PsgError> {
        if input_clocks == 0 {
            return Ok(PsgAdvanceReport {
                input_clocks: 0,
                internal_ticks: 0,
                divider_phase_after: self.state.input_divider_phase,
            });
        }

        let noise_reload = noise_counter_reload(&self.state)?;
        let total = u128::from(self.state.input_divider_phase)
            .checked_add(input_clocks)
            .ok_or(PsgError::ArithmeticOverflow)?;
        let internal_ticks = total >> 4;
        let divider_phase_after = (total & 0x0f) as u8;
        let required =
            usize::try_from(internal_ticks).map_err(|_| PsgError::OutputCountOverflow)?;
        if output.len() < required {
            return Err(PsgError::OutputBufferTooSmall {
                required,
                available: output.len(),
            });
        }

        if required != 0 {
            let p0 = self.state.tone_periods[0];
            let p1 = self.state.tone_periods[1];
            let p2 = self.state.tone_periods[2];
            let mut c0 = self.state.tone_counters[0];
            let mut c1 = self.state.tone_counters[1];
            let mut c2 = self.state.tone_counters[2];
            let mut o0 = self.state.tone_outputs[0];
            let mut o1 = self.state.tone_outputs[1];
            let mut o2 = self.state.tone_outputs[2];
            let mut nc = self.state.noise_counter;
            let mut no = self.state.noise_counter_output;
            let mut lfsr = self.state.lfsr;
            let white_noise = self.state.noise_control & 0x04 != 0;
            let attenuation = self.state.attenuation;

            for slot in &mut output[..required] {
                if p0 <= 1 {
                    o0 = true;
                } else if c0 <= 1 {
                    c0 = p0;
                    o0 = !o0;
                } else {
                    c0 -= 1;
                }

                if p1 <= 1 {
                    o1 = true;
                } else if c1 <= 1 {
                    c1 = p1;
                    o1 = !o1;
                } else {
                    c1 -= 1;
                }

                if p2 <= 1 {
                    o2 = true;
                } else if c2 <= 1 {
                    c2 = p2;
                    o2 = !o2;
                } else {
                    c2 -= 1;
                }

                if nc <= 1 {
                    nc = noise_reload;
                    no = !no;
                    if no {
                        lfsr = lfsr_step(lfsr, white_noise);
                    }
                } else {
                    nc -= 1;
                }

                *slot = PsgDigitalOutput {
                    channel_logic_levels: [o0, o1, o2, lfsr & 1 != 0],
                    attenuation,
                };
            }

            self.state.tone_counters = [c0, c1, c2];
            self.state.tone_outputs = [o0, o1, o2];
            self.state.noise_counter = nc;
            self.state.noise_counter_output = no;
            self.state.lfsr = lfsr;
        }

        self.state.input_divider_phase = divider_phase_after;
        Ok(PsgAdvanceReport {
            input_clocks,
            internal_ticks,
            divider_phase_after,
        })
    }
}

fn validate_snapshot(state: &SmsPsgSnapshotV1) -> Result<(), PsgError> {
    for (channel, period) in state.tone_periods.iter().copied().enumerate() {
        if period > TONE_PERIOD_MASK {
            return Err(PsgError::InvalidTonePeriod {
                channel,
                value: period,
            });
        }
    }
    for (channel, attenuation) in state.attenuation.iter().copied().enumerate() {
        if attenuation > 0x0f {
            return Err(PsgError::InvalidAttenuation {
                channel,
                value: attenuation,
            });
        }
    }
    if state.noise_control > 0x07 {
        return Err(PsgError::InvalidNoiseControl(state.noise_control));
    }
    if state.latched_register > 7 {
        return Err(PsgError::InvalidLatchedRegister(state.latched_register));
    }
    if state.input_divider_phase >= INPUT_CLOCK_DIVIDER {
        return Err(PsgError::InvalidInputDividerPhase(
            state.input_divider_phase,
        ));
    }
    for (channel, counter) in state.tone_counters.iter().copied().enumerate() {
        if counter > TONE_PERIOD_MASK {
            return Err(PsgError::InvalidToneCounter {
                channel,
                value: counter,
            });
        }
    }
    if state.noise_counter > TONE_PERIOD_MASK {
        return Err(PsgError::InvalidNoiseCounter(state.noise_counter));
    }
    if state.lfsr == 0 {
        return Err(PsgError::ZeroLfsr);
    }
    Ok(())
}

fn apply_register_write(
    state: &mut SmsPsgSnapshotV1,
    register: PsgRegister,
    data: u8,
    is_latch: bool,
) -> Result<PsgWriteEffect, PsgError> {
    let previous_value = register_value(state, register);
    let mut lfsr_reinitialized = false;
    let mut noise_divider_phase_changed = false;

    if let Some(channel) = register.tone_channel() {
        let old_period = state.tone_periods[channel];
        let new_period = if is_latch {
            (old_period & 0x03f0) | u16::from(data & 0x0f)
        } else {
            (old_period & 0x000f) | (u16::from(data & 0x3f) << 4)
        };
        state.tone_periods[channel] = new_period;

        if state.tone_counter_write_policy == ToneCounterWritePolicy::ReloadOnEveryTonePeriodByte {
            state.tone_counters[channel] = new_period;
        }
        if new_period <= 1 {
            state.tone_outputs[channel] = true;
        }

        return Ok(PsgWriteEffect {
            register,
            previous_value,
            new_value: new_period,
            lfsr_reinitialized,
            noise_divider_phase_changed,
        });
    }

    if let Some(channel) = register.volume_channel() {
        let new_value = data & 0x0f;
        state.attenuation[channel] = new_value;
        return Ok(PsgWriteEffect {
            register,
            previous_value,
            new_value: u16::from(new_value),
            lfsr_reinitialized,
            noise_divider_phase_changed,
        });
    }

    let new_control = data & 0x07;
    state.noise_control = new_control;
    state.lfsr = SMS_LFSR_INITIAL_STATE;
    lfsr_reinitialized = true;

    if state.noise_divider_write_policy == NoiseDividerWritePolicy::ReloadOnNoiseRegisterWrite {
        state.noise_counter = noise_counter_reload_for_write(state);
        state.noise_counter_output = false;
        noise_divider_phase_changed = true;
    }

    Ok(PsgWriteEffect {
        register,
        previous_value,
        new_value: u16::from(new_control),
        lfsr_reinitialized,
        noise_divider_phase_changed,
    })
}

const fn register_value(state: &SmsPsgSnapshotV1, register: PsgRegister) -> u16 {
    match register {
        PsgRegister::Tone0 => state.tone_periods[0],
        PsgRegister::Volume0 => state.attenuation[0] as u16,
        PsgRegister::Tone1 => state.tone_periods[1],
        PsgRegister::Volume1 => state.attenuation[1] as u16,
        PsgRegister::Tone2 => state.tone_periods[2],
        PsgRegister::Volume2 => state.attenuation[2] as u16,
        PsgRegister::Noise => state.noise_control as u16,
        PsgRegister::Volume3 => state.attenuation[3] as u16,
    }
}

fn noise_counter_reload_for_write(state: &SmsPsgSnapshotV1) -> u16 {
    match state.noise_control & 0x03 {
        0 => 0x10,
        1 => 0x20,
        2 => 0x40,
        _ => state.tone_periods[2],
    }
}

#[inline]
fn noise_counter_reload(state: &SmsPsgSnapshotV1) -> Result<u16, PsgError> {
    match state.noise_clock_model {
        NoiseClockModel::SmsPowerCounterObservation => match state.noise_control & 0x03 {
            0 => Ok(0x10),
            1 => Ok(0x20),
            2 => Ok(0x40),
            _ => match state.tone2_noise_clock_policy {
                Tone2NoiseClockPolicy::BlockUnresolved => Err(PsgError::Tone2NoiseClockBlocked),
                Tone2NoiseClockPolicy::IndependentCounterObservation => {
                    let period = state.tone_periods[2];
                    if period <= 1 {
                        Err(PsgError::Tone2PeriodTooSmall(period))
                    } else {
                        Ok(period)
                    }
                }
                Tone2NoiseClockPolicy::SmsCompatibilityClampToOne => {
                    Ok(state.tone_periods[2].max(1))
                }
            },
        },
    }
}

/// Advance tone/noise state without visiting every internal PSG tick.
///
/// This is an exact algebraic fast-forward of the existing scalar transition
/// function. It changes neither the selected hardware model nor any write policy.
fn advance_state_bulk(state: &mut SmsPsgSnapshotV1, ticks: u128, noise_reload: u16) {
    if ticks == 0 {
        return;
    }
    // Preserve the low-latency scalar path for the tiny horizons commonly
    // supplied by instruction/T-state stepping. Bulk arithmetic pays off only
    // when it can amortize its fixed setup cost.
    if ticks <= 8 {
        for _ in 0..ticks {
            tick_internal(state, noise_reload);
        }
        return;
    }

    if let Ok(ticks_u64) = u64::try_from(ticks) {
        advance_tone_channel_u64(
            state.tone_periods[0],
            &mut state.tone_counters[0],
            &mut state.tone_outputs[0],
            ticks_u64,
        );
        advance_tone_channel_u64(
            state.tone_periods[1],
            &mut state.tone_counters[1],
            &mut state.tone_outputs[1],
            ticks_u64,
        );
        advance_tone_channel_u64(
            state.tone_periods[2],
            &mut state.tone_counters[2],
            &mut state.tone_outputs[2],
            ticks_u64,
        );

        let first_expiry = u64::from(state.noise_counter.max(1));
        let events = if ticks_u64 < first_expiry {
            state.noise_counter -= ticks_u64 as u16;
            0_u64
        } else {
            let elapsed_after_first = ticks_u64 - first_expiry;
            let reload = u64::from(noise_reload);
            let events = 1 + elapsed_after_first / reload;
            let remainder = (elapsed_after_first % reload) as u16;
            state.noise_counter = noise_reload - remainder;
            events
        };

        if events != 0 {
            let was_high = state.noise_counter_output;
            if events & 1 != 0 {
                state.noise_counter_output = !was_high;
            }
            let rising_edges = (events >> 1) + u64::from(!was_high && (events & 1 != 0));
            advance_lfsr(
                &mut state.lfsr,
                state.noise_control & 0x04 != 0,
                u128::from(rising_edges),
            );
        }
        return;
    }

    advance_tone_channel(
        state.tone_periods[0],
        &mut state.tone_counters[0],
        &mut state.tone_outputs[0],
        ticks,
    );
    advance_tone_channel(
        state.tone_periods[1],
        &mut state.tone_counters[1],
        &mut state.tone_outputs[1],
        ticks,
    );
    advance_tone_channel(
        state.tone_periods[2],
        &mut state.tone_counters[2],
        &mut state.tone_outputs[2],
        ticks,
    );

    let first_expiry = u128::from(state.noise_counter.max(1));
    let events = if ticks < first_expiry {
        state.noise_counter -= ticks as u16;
        0
    } else {
        let elapsed_after_first = ticks - first_expiry;
        let events = 1 + elapsed_after_first / u128::from(noise_reload);
        let remainder = (elapsed_after_first % u128::from(noise_reload)) as u16;
        state.noise_counter = noise_reload - remainder;
        events
    };

    if events != 0 {
        let was_high = state.noise_counter_output;
        if events & 1 != 0 {
            state.noise_counter_output = !was_high;
        }
        let rising_edges = (events >> 1) + if !was_high && events & 1 != 0 { 1 } else { 0 };
        advance_lfsr(
            &mut state.lfsr,
            state.noise_control & 0x04 != 0,
            rising_edges,
        );
    }
}

#[inline]
fn advance_tone_channel_u64(period: u16, counter: &mut u16, output: &mut bool, ticks: u64) {
    if period <= 1 {
        *output = true;
        return;
    }

    let first_expiry = u64::from((*counter).max(1));
    if ticks < first_expiry {
        *counter -= ticks as u16;
        return;
    }

    let elapsed_after_first = ticks - first_expiry;
    let period_u64 = u64::from(period);
    let events = 1 + elapsed_after_first / period_u64;
    let remainder = (elapsed_after_first % period_u64) as u16;
    *counter = period - remainder;
    if events & 1 != 0 {
        *output = !*output;
    }
}

/// Fast-forward one tone channel while preserving the scalar tick recurrence.
fn advance_tone_channel(period: u16, counter: &mut u16, output: &mut bool, ticks: u128) {
    if period <= 1 {
        *output = true;
        return;
    }

    let first_expiry = if *counter == 0 {
        1
    } else {
        u128::from(*counter)
    };
    if ticks < first_expiry {
        *counter -= ticks as u16;
        return;
    }

    let elapsed_after_first = ticks - first_expiry;
    let events = 1 + elapsed_after_first / u128::from(period);
    let remainder = (elapsed_after_first % u128::from(period)) as u16;
    *counter = period - remainder;
    if events & 1 != 0 {
        *output = !*output;
    }
}

/// Apply the exact linear LFSR transition an arbitrary number of times.
///
/// Periodic noise is a 16-bit right rotation in O(1). White noise uses direct
/// stepping for small counts and binary exponentiation of the 16 basis vectors
/// for large virtual-time horizons.
fn advance_lfsr(state: &mut u16, white_noise: bool, mut steps: u128) {
    if !white_noise {
        *state = state.rotate_right((steps & 15) as u32);
        return;
    }
    if steps <= 64 {
        let mut v = *state;
        for _ in 0..steps {
            let feedback = (v ^ (v >> 3)) & 1;
            v = (v >> 1) | (feedback << 15);
        }
        *state = v;
        return;
    }

    let mut transform = [0_u16; 16];
    for (bit, basis) in transform.iter_mut().enumerate() {
        *basis = lfsr_step(1_u16 << bit, true);
    }

    while steps != 0 {
        if steps & 1 != 0 {
            *state = apply_lfsr_transform(&transform, *state);
        }
        steps >>= 1;
        if steps != 0 {
            let mut squared = [0_u16; 16];
            for (bit, basis) in squared.iter_mut().enumerate() {
                *basis = apply_lfsr_transform(&transform, transform[bit]);
            }
            transform = squared;
        }
    }
}

fn apply_lfsr_transform(transform: &[u16; 16], value: u16) -> u16 {
    let mut result = 0_u16;
    let mut bits = value;
    while bits != 0 {
        let bit = bits.trailing_zeros() as usize;
        result ^= transform[bit];
        bits &= bits - 1;
    }
    result
}

#[inline(always)]
const fn lfsr_step(value: u16, white_noise: bool) -> u16 {
    // SMS_WHITE_NOISE_TAPS = 0x0009 (bits 0 and 3): parity is (bit0 ^ bit3).
    let feedback = if white_noise {
        (value ^ (value >> 3)) & 1
    } else {
        value & 1
    };
    (value >> 1) | (feedback << 15)
}

#[inline]
fn tick_internal(state: &mut SmsPsgSnapshotV1, noise_reload: u16) {
    let p0 = state.tone_periods[0];
    if p0 <= 1 {
        state.tone_outputs[0] = true;
    } else if state.tone_counters[0] <= 1 {
        state.tone_counters[0] = p0;
        state.tone_outputs[0] = !state.tone_outputs[0];
    } else {
        state.tone_counters[0] -= 1;
    }

    let p1 = state.tone_periods[1];
    if p1 <= 1 {
        state.tone_outputs[1] = true;
    } else if state.tone_counters[1] <= 1 {
        state.tone_counters[1] = p1;
        state.tone_outputs[1] = !state.tone_outputs[1];
    } else {
        state.tone_counters[1] -= 1;
    }

    let p2 = state.tone_periods[2];
    if p2 <= 1 {
        state.tone_outputs[2] = true;
    } else if state.tone_counters[2] <= 1 {
        state.tone_counters[2] = p2;
        state.tone_outputs[2] = !state.tone_outputs[2];
    } else {
        state.tone_counters[2] -= 1;
    }

    if state.noise_counter <= 1 {
        state.noise_counter = noise_reload;
        let next_high = !state.noise_counter_output;
        state.noise_counter_output = next_high;
        if next_high {
            state.lfsr = lfsr_step(state.lfsr, state.noise_control & 0x04 != 0);
        }
    } else {
        state.noise_counter -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> SmsPsgSnapshotV1 {
        SmsPsgSnapshotV1 {
            tone_periods: [2, 3, 4],
            attenuation: [0x0f; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [2, 3, 4],
            tone_outputs: [false; 3],
            noise_counter: 0x10,
            noise_counter_output: false,
            lfsr: SMS_LFSR_INITIAL_STATE,
            noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
        }
    }

    #[test]
    fn bulk_advance_matches_scalar_ticks_across_counters_and_noise_modes() {
        let tone_counters = [0, 1, 2, 17, 1023];
        let noise_counters = [0, 1, 2, 16, 63, 1023];
        let tick_counts: [u128; 15] = [
            0, 1, 2, 15, 16, 17, 31, 32, 63, 64, 65, 127, 255, 1024, 4097,
        ];

        for rate in 0..=2 {
            for white_noise in [false, true] {
                for tone_counter in tone_counters {
                    for noise_counter in noise_counters {
                        for ticks in tick_counts {
                            let mut initial = state();
                            initial.noise_control = rate | if white_noise { 0x04 } else { 0 };
                            initial.tone_counters = [tone_counter; 3];
                            initial.tone_outputs = [true, false, true];
                            initial.noise_counter = noise_counter;
                            initial.noise_counter_output = noise_counter & 1 != 0;
                            initial.lfsr = 0xACE1;

                            let reload = noise_counter_reload(&initial).unwrap();
                            let mut scalar = initial;
                            for _ in 0..ticks {
                                tick_internal(&mut scalar, reload);
                            }

                            let mut bulk = initial;
                            advance_state_bulk(&mut bulk, ticks, reload);
                            assert_eq!(
                                bulk, scalar,
                                "rate={rate} white={white_noise} tone={tone_counter} noise={noise_counter} ticks={ticks}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bulk_advance_handles_maximum_u128_horizon_without_tick_iteration() {
        let mut psg = SmsPsg::new(state()).unwrap();
        let report = psg.advance_input_clocks(u128::MAX).unwrap();

        assert_eq!(report.input_clocks, u128::MAX);
        assert_eq!(report.internal_ticks, u128::MAX / 16);
        assert_eq!(report.divider_phase_after, 15);
        assert_eq!(psg.snapshot().input_divider_phase, 15);
        assert_ne!(psg.lfsr(), 0);
    }

    #[test]
    fn latch_byte_updates_low_period_bits_immediately_and_data_updates_high_bits() {
        let mut initial = state();
        initial.tone_periods[0] = 0x0123;
        initial.tone_counters[0] = 0x0123;
        let mut psg = SmsPsg::new(initial).unwrap();

        psg.write_data(0x85).unwrap();
        assert_eq!(psg.tone_periods()[0], 0x0125);
        assert_eq!(psg.latched_register(), 0);

        psg.write_data(0x2a).unwrap();
        assert_eq!(psg.tone_periods()[0], 0x02a5);
        assert_eq!(psg.latched_register(), 0);
    }

    #[test]
    fn data_bytes_continue_to_update_latched_volume_and_noise_registers() {
        let mut psg = SmsPsg::new(state()).unwrap();

        psg.write_data(0x9f).unwrap();
        psg.write_data(0x0b).unwrap();
        assert_eq!(psg.attenuation()[0], 0x0b);
        assert_eq!(psg.latched_register(), 1);

        psg.write_data(0xe5).unwrap();
        assert_eq!(psg.noise_control(), 0x05);
        assert_eq!(psg.lfsr(), SMS_LFSR_INITIAL_STATE);
        psg.write_data(0x02).unwrap();
        assert_eq!(psg.noise_control(), 0x02);
        assert_eq!(psg.latched_register(), 6);
    }

    #[test]
    fn digital_output_buffer_captures_each_internal_tick_in_order() {
        let mut psg = SmsPsg::new(state()).unwrap();
        let mut output = [PsgDigitalOutput {
            channel_logic_levels: [false; 4],
            attenuation: [0; 4],
        }; 2];

        let report = psg.advance_input_clocks_into(32, &mut output).unwrap();

        assert_eq!(report.internal_ticks, 2);
        assert_eq!(output[0].channel_logic_levels, [false; 4]);
        assert_eq!(output[1].channel_logic_levels, [true, false, false, false]);
        assert_eq!(output[0].attenuation, [0x0f; 4]);
        assert_eq!(output[1].attenuation, [0x0f; 4]);
    }

    #[test]
    fn insufficient_digital_output_capacity_leaves_state_and_buffer_unchanged() {
        let mut psg = SmsPsg::new(state()).unwrap();
        let before = psg.snapshot();
        let sentinel = PsgDigitalOutput {
            channel_logic_levels: [true; 4],
            attenuation: [3; 4],
        };
        let mut output = [sentinel];

        assert_eq!(
            psg.advance_input_clocks_into(32, &mut output),
            Err(PsgError::OutputBufferTooSmall {
                required: 2,
                available: 1,
            })
        );
        assert_eq!(psg.snapshot(), before);
        assert_eq!(output, [sentinel]);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn digital_output_count_overflow_leaves_state_unchanged() {
        let mut psg = SmsPsg::new(state()).unwrap();
        let before = psg.snapshot();
        let mut output = [];

        assert_eq!(
            psg.advance_input_clocks_into(u128::MAX, &mut output),
            Err(PsgError::OutputCountOverflow)
        );
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn zero_clock_digital_output_request_is_a_noop() {
        let mut psg = SmsPsg::new(state()).unwrap();
        let before = psg.snapshot();
        let mut output = [];

        let report = psg.advance_input_clocks_into(0, &mut output).unwrap();

        assert_eq!(report.input_clocks, 0);
        assert_eq!(report.internal_ticks, 0);
        assert_eq!(report.divider_phase_after, before.input_divider_phase);
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn digital_output_collection_preserves_divider_phase_across_chunks() {
        let mut bulk = SmsPsg::new(state()).unwrap();
        let mut chunked = SmsPsg::new(state()).unwrap();
        let mut bulk_output = [PsgDigitalOutput {
            channel_logic_levels: [false; 4],
            attenuation: [0; 4],
        }; 4];
        let mut chunked_output = bulk_output;

        bulk.advance_input_clocks_into(64, &mut bulk_output)
            .unwrap();
        for chunk in chunked_output.iter_mut() {
            chunked
                .advance_input_clocks_into(16, core::slice::from_mut(chunk))
                .unwrap();
        }

        assert_eq!(bulk_output, chunked_output);
        assert_eq!(bulk.snapshot(), chunked.snapshot());
    }

    #[test]
    fn tone_counter_period_two_toggles_every_two_internal_ticks() {
        let mut psg = SmsPsg::new(state()).unwrap();

        psg.advance_input_clocks(16).unwrap();
        assert!(!psg.channel_logic_levels()[0]);
        assert_eq!(psg.snapshot().tone_counters[0], 1);

        psg.advance_input_clocks(16).unwrap();
        assert!(psg.channel_logic_levels()[0]);
        assert_eq!(psg.snapshot().tone_counters[0], 2);
    }

    #[test]
    fn tone_period_zero_and_one_are_constant_high() {
        let mut initial = state();
        initial.tone_periods = [0, 1, 2];
        let mut psg = SmsPsg::new(initial).unwrap();

        assert!(psg.channel_logic_levels()[0]);
        assert!(psg.channel_logic_levels()[1]);
        psg.advance_input_clocks(4096).unwrap();
        assert!(psg.channel_logic_levels()[0]);
        assert!(psg.channel_logic_levels()[1]);
    }

    #[test]
    fn input_divider_phase_is_chunk_invariant() {
        let initial = state();
        let mut whole = SmsPsg::new(initial).unwrap();
        let mut chunks = SmsPsg::new(initial).unwrap();

        whole.advance_input_clocks(123_457).unwrap();
        chunks.advance_input_clocks(15).unwrap();
        chunks.advance_input_clocks(16).unwrap();
        chunks.advance_input_clocks(32_001).unwrap();
        chunks.advance_input_clocks(91_425).unwrap();

        assert_eq!(whole.snapshot(), chunks.snapshot());
    }

    #[test]
    fn fixed_noise_rate_zero_uses_first_half_period_then_full_period() {
        let mut initial = state();
        initial.noise_control = 0x04;
        let mut psg = SmsPsg::new(initial).unwrap();

        psg.advance_input_clocks(255).unwrap();
        assert_eq!(psg.lfsr(), SMS_LFSR_INITIAL_STATE);
        psg.advance_input_clocks(1).unwrap();
        assert_eq!(psg.lfsr(), 0x4000);
        psg.advance_input_clocks(511).unwrap();
        assert_eq!(psg.lfsr(), 0x4000);
        psg.advance_input_clocks(1).unwrap();
        assert_eq!(psg.lfsr(), 0x2000);
    }

    #[test]
    fn periodic_lfsr_matches_the_documented_16_step_reference_vector() {
        let mut initial = state();
        initial.noise_control = 0;
        let mut psg = SmsPsg::new(initial).unwrap();
        let expected = [
            0x4000, 0x2000, 0x1000, 0x0800, 0x0400, 0x0200, 0x0100, 0x0080, 0x0040, 0x0020, 0x0010,
            0x0008, 0x0004, 0x0002, 0x0001, 0x8000,
        ];

        psg.advance_input_clocks(256).unwrap();
        assert_eq!(psg.lfsr(), expected[0]);
        for expected_state in expected.iter().skip(1) {
            psg.advance_input_clocks(512).unwrap();
            assert_eq!(psg.lfsr(), *expected_state);
        }
    }

    #[test]
    fn white_lfsr_matches_the_first_32_documented_sms_reference_states() {
        let mut initial = state();
        initial.noise_control = 0x04;
        let mut psg = SmsPsg::new(initial).unwrap();
        let expected = [
            0x4000, 0x2000, 0x1000, 0x0800, 0x0400, 0x0200, 0x0100, 0x0080, 0x0040, 0x0020, 0x0010,
            0x0008, 0x8004, 0x4002, 0x2001, 0x9000, 0x4800, 0x2400, 0x1200, 0x0900, 0x0480, 0x0240,
            0x0120, 0x0090, 0x0048, 0x8024, 0x4012, 0x2009, 0x1004, 0x0802, 0x0401, 0x8200,
        ];

        psg.advance_input_clocks(256).unwrap();
        assert_eq!(psg.lfsr(), expected[0]);
        for expected_state in expected.iter().skip(1) {
            psg.advance_input_clocks(512).unwrap();
            assert_eq!(psg.lfsr(), *expected_state);
        }
    }

    #[test]
    fn noise_rate_three_is_blocked_without_partial_mutation_by_default_policy() {
        let mut initial = state();
        initial.noise_control = 0x03;
        let mut psg = SmsPsg::new(initial).unwrap();
        let before = psg.snapshot();

        assert_eq!(
            psg.advance_input_clocks(64),
            Err(PsgError::Tone2NoiseClockBlocked)
        );
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn independent_tone_two_noise_counter_is_an_explicit_non_default_model() {
        let mut initial = state();
        initial.noise_control = 0x03;
        initial.tone2_noise_clock_policy = Tone2NoiseClockPolicy::IndependentCounterObservation;
        initial.tone_periods[2] = 4;
        initial.noise_counter = 4;
        let mut psg = SmsPsg::new(initial).unwrap();

        psg.advance_input_clocks(64).unwrap();
        assert_eq!(psg.lfsr(), 0x4000);
    }

    #[test]
    fn unresolved_tone_two_noise_write_is_accepted_but_advance_is_blocked() {
        let mut initial = state();
        initial.noise_divider_write_policy = NoiseDividerWritePolicy::ReloadOnNoiseRegisterWrite;
        let mut psg = SmsPsg::new(initial).unwrap();

        let effect = psg.write_data(0xe3).unwrap();
        assert_eq!(effect.new_value, 3);
        assert!(effect.lfsr_reinitialized);
        assert!(effect.noise_divider_phase_changed);
        assert_eq!(psg.noise_control(), 3);
        assert_eq!(psg.snapshot().noise_counter, 4);

        let before = psg.snapshot();
        assert_eq!(
            psg.advance_input_clocks(16),
            Err(PsgError::Tone2NoiseClockBlocked)
        );
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn preserved_tone_countdown_uses_new_period_only_after_expiry() {
        let mut initial = state();
        initial.tone_periods[0] = 10;
        initial.tone_counters[0] = 3;
        let mut psg = SmsPsg::new(initial).unwrap();

        psg.write_data(0x85).unwrap();
        assert_eq!(psg.tone_periods()[0], 5);
        assert_eq!(psg.snapshot().tone_counters[0], 3);

        psg.advance_input_clocks(32).unwrap();
        assert!(!psg.channel_logic_levels()[0]);
        assert_eq!(psg.snapshot().tone_counters[0], 1);

        psg.advance_input_clocks(16).unwrap();
        assert!(psg.channel_logic_levels()[0]);
        assert_eq!(psg.snapshot().tone_counters[0], 5);
    }

    #[test]
    fn tone_counter_write_policy_is_explicit() {
        let mut preserve = state();
        preserve.tone_periods[0] = 10;
        preserve.tone_counters[0] = 7;
        let mut preserve_psg = SmsPsg::new(preserve).unwrap();
        preserve_psg.write_data(0x85).unwrap();
        assert_eq!(preserve_psg.snapshot().tone_counters[0], 7);

        let mut reload = state();
        reload.tone_periods[0] = 10;
        reload.tone_counters[0] = 7;
        reload.tone_counter_write_policy = ToneCounterWritePolicy::ReloadOnEveryTonePeriodByte;
        let mut reload_psg = SmsPsg::new(reload).unwrap();
        reload_psg.write_data(0x85).unwrap();
        assert_eq!(reload_psg.snapshot().tone_counters[0], 5);
    }

    #[test]
    fn noise_write_phase_policy_is_explicit_and_snapshot_preserved() {
        let mut preserve = state();
        preserve.noise_counter = 7;
        preserve.noise_counter_output = true;
        let mut preserve_psg = SmsPsg::new(preserve).unwrap();
        preserve_psg.write_data(0xe5).unwrap();
        assert_eq!(preserve_psg.snapshot().noise_counter, 7);
        assert!(preserve_psg.snapshot().noise_counter_output);

        let mut reload = state();
        reload.noise_counter = 7;
        reload.noise_counter_output = true;
        reload.noise_divider_write_policy = NoiseDividerWritePolicy::ReloadOnNoiseRegisterWrite;
        let mut reload_psg = SmsPsg::new(reload).unwrap();
        let effect = reload_psg.write_data(0xe5).unwrap();
        assert_eq!(reload_psg.snapshot().noise_counter, 0x20);
        assert!(!reload_psg.snapshot().noise_counter_output);
        assert!(effect.noise_divider_phase_changed);
    }

    #[test]
    fn invalid_restore_does_not_mutate_current_state() {
        let mut psg = SmsPsg::new(state()).unwrap();
        let before = psg.snapshot();
        let mut invalid = before;
        invalid.input_divider_phase = INPUT_CLOCK_DIVIDER;

        assert_eq!(
            psg.restore(invalid),
            Err(PsgError::InvalidInputDividerPhase(INPUT_CLOCK_DIVIDER))
        );
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn snapshot_round_trip_preserves_the_complete_future_trace() {
        let mut psg = SmsPsg::new(state()).unwrap();
        psg.advance_input_clocks(1_234).unwrap();
        psg.write_data(0x85).unwrap();

        let snapshot = psg.snapshot();
        let mut restored = SmsPsg::new(snapshot).unwrap();

        psg.advance_input_clocks(98_765).unwrap();
        restored.advance_input_clocks(98_765).unwrap();
        assert_eq!(psg.snapshot(), restored.snapshot());
    }

    #[test]
    fn input_clock_arithmetic_overflow_is_atomic() {
        let mut initial = state();
        initial.input_divider_phase = 1;
        let mut psg = SmsPsg::new(initial).unwrap();
        let before = psg.snapshot();

        assert_eq!(
            psg.advance_input_clocks(u128::MAX),
            Err(PsgError::ArithmeticOverflow)
        );
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn tone_two_noise_rejects_period_zero_or_one_without_mutation() {
        let mut initial = state();
        initial.noise_control = 0x03;
        initial.tone_periods[2] = 1;
        initial.tone2_noise_clock_policy = Tone2NoiseClockPolicy::IndependentCounterObservation;
        let mut psg = SmsPsg::new(initial).unwrap();
        let before = psg.snapshot();

        assert_eq!(
            psg.advance_input_clocks(16),
            Err(PsgError::Tone2PeriodTooSmall(1))
        );
        assert_eq!(psg.snapshot(), before);
    }

    #[test]
    fn noise_rate_one_and_two_have_the_expected_steady_state_periods() {
        for (control, first_shift, next_shift) in [(1, 512, 1024), (2, 1024, 2048)] {
            let mut initial = state();
            initial.noise_control = control | 0x04;
            initial.noise_counter = match control {
                1 => 0x20,
                2 => 0x40,
                _ => 0x10,
            };
            let mut psg = SmsPsg::new(initial).unwrap();

            psg.advance_input_clocks(first_shift - 1).unwrap();
            assert_eq!(psg.lfsr(), SMS_LFSR_INITIAL_STATE);
            psg.advance_input_clocks(1).unwrap();
            assert_eq!(psg.lfsr(), 0x4000);
            psg.advance_input_clocks(next_shift - 1).unwrap();
            assert_eq!(psg.lfsr(), 0x4000);
            psg.advance_input_clocks(1).unwrap();
            assert_eq!(psg.lfsr(), 0x2000);
        }
    }
}
