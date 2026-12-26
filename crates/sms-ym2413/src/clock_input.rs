//! Structural receiver for caller-supplied YM2413 input-clock blocks.
//!
//! This module deliberately does not convert `MachineTime`, identify a CHRONOS
//! grant, choose a clock ratio/phase/epoch/reset, timestamp bus writes, or wire
//! the YM2413 into `SmsMachine`. The caller supplies a local count whose
//! relationship to SMS time remains UNKNOWN until accepted profile evidence
//! defines it. All service work remains serial.

use crate::{Ym2413Core, Ym2413Error, Ym2413PgSerialAdvanceError, Ym2413PgSerialService};

/// An explicit count of YM2413 input clocks supplied by the caller.
///
/// This value has no timestamp, epoch, source identity, ratio, or implied
/// authorization. It is not a CHRONOS grant; it only carries the count to the
/// YM2413's local clock receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ym2413InputClockBlock {
    input_clocks: u64,
}

impl Ym2413InputClockBlock {
    /// Wrap an explicit caller-provided count of YM2413 input clocks.
    pub const fn new(input_clocks: u64) -> Self {
        Self { input_clocks }
    }

    /// Return the explicit local clock count carried by this block.
    pub const fn input_clocks(self) -> u64 {
        self.input_clocks
    }
}

/// Local YM2413 metrics observed after one successfully received clock block.
///
/// No machine timestamp or SMS-clock conversion is represented here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ym2413ClockAdvanceReceipt {
    /// Number of local YM2413 input clocks consumed by this call.
    pub input_clocks: u64,
    /// Complete 18-slot rotations crossed by this call.
    pub completed_rotations: u64,
    /// Total YM2413 input clocks elapsed since the core's local reset.
    pub resulting_elapsed_input_clocks: u64,
    /// Next serial operator slot after this block (0..17).
    pub resulting_slot_index: u8,
    /// Input-clock phase within the next four-clock slot (0..3).
    pub resulting_input_clock_phase: u8,
}

impl Ym2413ClockAdvanceReceipt {
    fn after(block: Ym2413InputClockBlock, completed_rotations: u64, core: &Ym2413Core) -> Self {
        Self {
            input_clocks: block.input_clocks(),
            completed_rotations,
            resulting_elapsed_input_clocks: core.elapsed_input_clocks(),
            resulting_slot_index: core.slot_index(),
            resulting_input_clock_phase: core.input_clock_phase(),
        }
    }
}

/// Serial receiver interface for caller-supplied local YM2413 clock blocks.
///
/// An implementation must not infer clocks from wall time or machine time.
pub trait Ym2413InputClockSink {
    type Error;

    /// Receive and serially apply exactly the count carried by `block`.
    fn advance_explicit_block(
        &mut self,
        block: Ym2413InputClockBlock,
    ) -> Result<Ym2413ClockAdvanceReceipt, Self::Error>;
}

/// Structural clock input for the YM2413 bus/EG/slot core alone.
pub struct Ym2413CoreClockInput<'a> {
    core: &'a mut Ym2413Core,
}

impl<'a> Ym2413CoreClockInput<'a> {
    /// Borrow a core as an explicit-clock receiver.
    pub fn new(core: &'a mut Ym2413Core) -> Self {
        Self { core }
    }
}

impl Ym2413InputClockSink for Ym2413CoreClockInput<'_> {
    type Error = Ym2413Error;

    fn advance_explicit_block(
        &mut self,
        block: Ym2413InputClockBlock,
    ) -> Result<Ym2413ClockAdvanceReceipt, Self::Error> {
        let completed_rotations = self.core.advance_input_clocks(block.input_clocks())?;
        Ok(Ym2413ClockAdvanceReceipt::after(
            block,
            completed_rotations,
            self.core,
        ))
    }
}

/// Structural clock input for the core and serial PG service as one transaction.
pub struct Ym2413CoreAndPgClockInput<'a> {
    core: &'a mut Ym2413Core,
    pg_service: &'a mut Ym2413PgSerialService,
}

impl<'a> Ym2413CoreAndPgClockInput<'a> {
    /// Borrow a core and its serial PG service as one transactional receiver.
    pub fn new(core: &'a mut Ym2413Core, pg_service: &'a mut Ym2413PgSerialService) -> Self {
        Self { core, pg_service }
    }
}

impl Ym2413InputClockSink for Ym2413CoreAndPgClockInput<'_> {
    type Error = Ym2413PgSerialAdvanceError;

    fn advance_explicit_block(
        &mut self,
        block: Ym2413InputClockBlock,
    ) -> Result<Ym2413ClockAdvanceReceipt, Self::Error> {
        let completed_rotations = self
            .core
            .advance_input_clocks_with_pg_service(block.input_clocks(), self.pg_service)?;
        Ok(Ym2413ClockAdvanceReceipt::after(
            block,
            completed_rotations,
            self.core,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Ym2413CoreAndPgClockInput, Ym2413CoreClockInput, Ym2413InputClockBlock,
        Ym2413InputClockSink,
    };
    use crate::{
        AttackRate15Transition, DampTransitionConfig, DampTransitionCoordination, EnvelopeStage,
        Ym2413ChannelInitialState, Ym2413Core, Ym2413PgSerialAdvanceError, Ym2413PgSerialError,
        Ym2413PgSerialService, Ym2413SynthesisInitialState,
    };

    fn initial_state() -> Ym2413SynthesisInitialState {
        Ym2413SynthesisInitialState {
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
            .unwrap(),
        }
    }

    fn service() -> Ym2413PgSerialService {
        Ym2413PgSerialService::with_initial_state(initial_state()).unwrap()
    }

    #[test]
    fn core_receiver_reports_only_local_clock_metrics() {
        let mut core = Ym2413Core::new();
        let mut receiver = Ym2413CoreClockInput::new(&mut core);

        let first = receiver
            .advance_explicit_block(Ym2413InputClockBlock::new(5))
            .unwrap();
        let second = receiver
            .advance_explicit_block(Ym2413InputClockBlock::new(67))
            .unwrap();

        assert_eq!(first.input_clocks, 5);
        assert_eq!(first.completed_rotations, 0);
        assert_eq!(first.resulting_elapsed_input_clocks, 5);
        assert_eq!(first.resulting_slot_index, 1);
        assert_eq!(first.resulting_input_clock_phase, 1);
        assert_eq!(second.input_clocks, 67);
        assert_eq!(second.completed_rotations, 1);
        assert_eq!(second.resulting_elapsed_input_clocks, 72);
        assert_eq!(second.resulting_slot_index, 0);
        assert_eq!(second.resulting_input_clock_phase, 0);
    }

    #[test]
    fn partitioned_explicit_blocks_match_one_serial_core_and_pg_advance() {
        let mut whole_core = Ym2413Core::new();
        let mut whole_service = service();
        let whole_receipt = {
            let mut whole_receiver =
                Ym2413CoreAndPgClockInput::new(&mut whole_core, &mut whole_service);
            whole_receiver
                .advance_explicit_block(Ym2413InputClockBlock::new(72))
                .unwrap()
        };

        let mut split_core = Ym2413Core::new();
        let mut split_service = service();
        let receipts = {
            let mut split_receiver =
                Ym2413CoreAndPgClockInput::new(&mut split_core, &mut split_service);
            [1, 3, 68]
                .map(Ym2413InputClockBlock::new)
                .map(|block| split_receiver.advance_explicit_block(block).unwrap())
        };

        assert_eq!(whole_receipt.completed_rotations, 1);
        assert_eq!(receipts.iter().map(|r| r.input_clocks).sum::<u64>(), 72);
        assert_eq!(
            receipts.iter().map(|r| r.completed_rotations).sum::<u64>(),
            whole_receipt.completed_rotations
        );
        assert_eq!(whole_core.export_state(), split_core.export_state());
        assert_eq!(whole_service.export_state(), split_service.export_state());
        assert_eq!(whole_receipt.resulting_elapsed_input_clocks, 72);
        assert_eq!(whole_receipt.resulting_slot_index, 0);
        assert_eq!(whole_receipt.resulting_input_clock_phase, 0);
        let final_receipt = receipts.last().unwrap();
        assert_eq!(
            final_receipt.completed_rotations,
            whole_receipt.completed_rotations
        );
        assert_eq!(
            final_receipt.resulting_elapsed_input_clocks,
            whole_receipt.resulting_elapsed_input_clocks
        );
        assert_eq!(
            final_receipt.resulting_slot_index,
            whole_receipt.resulting_slot_index
        );
        assert_eq!(
            final_receipt.resulting_input_clock_phase,
            whole_receipt.resulting_input_clock_phase
        );
    }

    #[test]
    fn pg_cursor_error_preserves_both_borrowed_states() {
        let mut core = Ym2413Core::new();
        let core_before = core.export_state();
        let mut pg_service = service().with_rhythm_noise_seed(1, 1).unwrap();
        let pg_before = pg_service.export_state();
        let result = {
            let mut receiver = Ym2413CoreAndPgClockInput::new(&mut core, &mut pg_service);
            receiver.advance_explicit_block(Ym2413InputClockBlock::new(72))
        };

        assert_eq!(
            result,
            Err(Ym2413PgSerialAdvanceError::Service(
                Ym2413PgSerialError::InvalidState
            ))
        );
        assert_eq!(core.export_state(), core_before);
        assert_eq!(pg_service.export_state(), pg_before);
    }
}
