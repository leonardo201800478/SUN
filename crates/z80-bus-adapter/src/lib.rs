#![forbid(unsafe_code)]

//! Transaction bridge between Z80 cycle intents and the bus-core ledger.
//!
//! This crate owns pending transaction ledgers only. It has no address map,
//! devices, clock, scheduler, or CHRONOS advancement API.

use sun_bus_core::{
    BusBoundary, BusOperation, BusSample, BusTransactionSnapshot, CommitError, CommitPlan,
    CommitReceipt, PendingBusTransaction, StagedCommit, StagedSample, TransactionDescriptor,
    TransactionError, TransactionKey, WaitBoundary, WaitObservation, WaitSource,
};
use sun_device_contracts::{
    InterruptAcknowledgeAuthorization, InterruptAcknowledgeEffectDisposition, IoReadAuthorization,
};
use sun_z80_core::{M1Phase, Z80Action, Z80InterruptMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterError {
    NoBusTransaction,
    PendingTransactionActive,
    NoPendingTransaction,
    StaleKey,
    DescriptorMismatch,
    WrongOperation,
    MissingIoWriteCommitPlan,
    UnexpectedIoWriteCommitPlan,
    InvalidIoWriteCommitPlan,
    MissingIoReadAuthorization,
    UnexpectedIoReadAuthorization,
    MissingInterruptAcknowledgeAuthorization,
    UnexpectedInterruptAcknowledgeAuthorization,
    InvalidInterruptAcknowledgeAuthorization,
    Ledger(TransactionError),
    SnapshotIncompatible,
    TransactionAlreadyTerminal,
    InvalidInput,
}

impl From<TransactionError> for AdapterError {
    fn from(value: TransactionError) -> Self {
        Self::Ledger(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80BusAdapterSnapshot {
    pub owner: u64,
    pub generation: u64,
    pub pending_key: Option<TransactionKey>,
    pub pending_operation: Option<BusOperation>,
    pub pending_address: Option<u16>,
    pub pending_write_data: Option<u8>,
    pub pending: Option<BusTransactionSnapshot>,
    /// Highest Z80 transaction ID already completed or cancelled in this generation.
    pub terminal_through: Option<u64>,
    /// Full result for the most recently terminal transaction (the only retry
    /// candidate in this single-in-flight, monotonic-ID adapter).
    pub terminal: Option<BusTransactionSnapshot>,
}

/// Owns one in-flight Z80 bus transaction and delegates temporal authority to
/// the caller/CHRONOS. Repeated T-state actions for the same operation reuse
/// the same ledger and transaction identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80BusAdapter {
    owner: u64,
    generation: u64,
    pending_key: Option<TransactionKey>,
    pending_operation: Option<BusOperation>,
    pending_address: Option<u16>,
    pending_write_data: Option<u8>,
    pending: Option<PendingBusTransaction>,
    terminal_through: Option<u64>,
    terminal: Option<BusTransactionSnapshot>,
}

impl Z80BusAdapter {
    pub const fn new(owner: u64, generation: u64) -> Self {
        Self {
            owner,
            generation,
            pending_key: None,
            pending_operation: None,
            pending_address: None,
            pending_write_data: None,
            pending: None,
            terminal_through: None,
            terminal: None,
        }
    }

    /// Return the immutable transaction identity without copying the ledger state.
    ///
    /// This projection is intended for hot-path authorization checks that need
    /// only the adapter owner and generation, not a complete snapshot.
    pub const fn identity(&self) -> (u64, u64) {
        (self.owner, self.generation)
    }

    pub const fn has_pending_transaction(&self) -> bool {
        self.pending.is_some()
    }

    pub const fn pending_key(&self) -> Option<TransactionKey> {
        self.pending_key
    }

    /// Admit the bus operation represented by a current CPU action. Repeated
    /// actions in the same M-cycle are idempotent; a different operation is
    /// rejected until the current ledger is completed or cancelled.
    pub fn admit_action(&mut self, action: Z80Action) -> Result<TransactionKey, AdapterError> {
        self.admit_action_with_io_authorizations(action, None, None)
    }

    pub fn admit_action_with_io_write_commit_plan(
        &mut self,
        action: Z80Action,
        io_write_commit_plan: Option<CommitPlan>,
    ) -> Result<TransactionKey, AdapterError> {
        self.admit_action_with_io_authorizations(action, io_write_commit_plan, None)
    }

    pub fn admit_action_with_io_read_authorization(
        &mut self,
        action: Z80Action,
        io_read_authorization: Option<IoReadAuthorization>,
    ) -> Result<TransactionKey, AdapterError> {
        self.admit_action_with_io_authorizations(action, None, io_read_authorization)
    }

    pub fn admit_action_with_io_authorizations(
        &mut self,
        action: Z80Action,
        io_write_commit_plan: Option<CommitPlan>,
        io_read_authorization: Option<IoReadAuthorization>,
    ) -> Result<TransactionKey, AdapterError> {
        self.admit_action_with_device_authorizations(
            action,
            io_write_commit_plan,
            io_read_authorization,
            None,
        )
    }

    pub fn admit_action_with_interrupt_ack_authorization(
        &mut self,
        action: Z80Action,
        interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
    ) -> Result<TransactionKey, AdapterError> {
        self.admit_action_with_device_authorizations(
            action,
            None,
            None,
            interrupt_ack_authorization,
        )
    }

    #[inline]
    pub fn admit_action_with_device_authorizations(
        &mut self,
        action: Z80Action,
        io_write_commit_plan: Option<CommitPlan>,
        io_read_authorization: Option<IoReadAuthorization>,
        interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
    ) -> Result<TransactionKey, AdapterError> {
        let (transaction_id, operation, address, write_data, m1_refresh, interrupt_mode, ack_pins) =
            match action {
                Z80Action::M1(pins) => (
                    pins.transaction_id,
                    BusOperation::OpcodeFetch,
                    pins.address,
                    None,
                    pins.phase == M1Phase::T4,
                    None,
                    None,
                ),
                Z80Action::MemoryRead(pins) => (
                    pins.transaction_id,
                    BusOperation::MemoryRead,
                    pins.address,
                    None,
                    false,
                    None,
                    None,
                ),
                Z80Action::MemoryWrite(pins) => (
                    pins.transaction_id,
                    BusOperation::MemoryWrite,
                    pins.address,
                    Some(pins.data),
                    false,
                    None,
                    None,
                ),
                Z80Action::IoRead(pins) => (
                    pins.transaction_id,
                    BusOperation::IoRead,
                    pins.port_address,
                    None,
                    false,
                    None,
                    None,
                ),
                Z80Action::IoWrite(pins) => (
                    pins.transaction_id,
                    BusOperation::IoWrite,
                    pins.port_address,
                    Some(pins.data),
                    false,
                    None,
                    None,
                ),
                Z80Action::InterruptAcknowledge(pins) => (
                    pins.transaction_id,
                    BusOperation::InterruptAcknowledge,
                    pins.address,
                    None,
                    false,
                    Some(match pins.interrupt_mode {
                        Z80InterruptMode::Mode0 => 0,
                        Z80InterruptMode::Mode1 => 1,
                        Z80InterruptMode::Mode2 => 2,
                    }),
                    Some(pins),
                ),
                Z80Action::InterruptAcknowledgeComplete { .. }
                | Z80Action::InternalTState { .. }
                | Z80Action::NmiInternalTState { .. }
                | Z80Action::InstructionBoundary { .. } => {
                    return Err(AdapterError::WrongOperation);
                }
            };

        let key = TransactionKey {
            owner: self.owner,
            id: transaction_id,
            generation: self.generation,
        };

        if io_write_commit_plan.is_some() && operation != BusOperation::IoWrite {
            return Err(AdapterError::UnexpectedIoWriteCommitPlan);
        }
        if operation == BusOperation::IoRead && io_read_authorization.is_none() {
            return Err(AdapterError::MissingIoReadAuthorization);
        }
        if operation != BusOperation::IoRead && io_read_authorization.is_some() {
            return Err(AdapterError::UnexpectedIoReadAuthorization);
        }
        if operation == BusOperation::InterruptAcknowledge {
            let authorization = interrupt_ack_authorization
                .ok_or(AdapterError::MissingInterruptAcknowledgeAuthorization)?;
            let mode =
                interrupt_mode.ok_or(AdapterError::InvalidInterruptAcknowledgeAuthorization)?;
            let pins = ack_pins.ok_or(AdapterError::WrongOperation)?;
            if authorization.owner_id() != self.owner
                || authorization.generation() != self.generation
                || authorization.operation().as_str() != "sms1.vdp.interrupt-acknowledge"
                || authorization.basis()
                    != sun_device_contracts::IoAuthorizationBasis::SoftwareCompatibility
                || authorization.evidence_review_disposition()
                    != sun_device_contracts::EvidenceReviewDisposition::Accepted
                || !authorization.authorizes_mode(mode)
                || authorization.effect_disposition() != InterruptAcknowledgeEffectDisposition::None
                || authorization.requires_vector_sample() != pins.vector_sample
            {
                return Err(AdapterError::InvalidInterruptAcknowledgeAuthorization);
            }
        } else if interrupt_ack_authorization.is_some() {
            return Err(AdapterError::UnexpectedInterruptAcknowledgeAuthorization);
        }

        // A transaction descriptor is immutable for the lifetime of one
        // admitted M-cycle. Repeated T-state actions must compare against the
        // retained descriptor, not rebuild/copy its marker arrays and
        // authorization payloads on every phase.
        if operation == BusOperation::Refresh {
            return Err(AdapterError::WrongOperation);
        }

        let build_descriptor = || -> Result<TransactionDescriptor, AdapterError> {
            let io_read_descriptor = if operation == BusOperation::IoRead {
                Some(
                    TransactionDescriptor::io_read_authorized(
                        key,
                        address,
                        io_read_authorization.ok_or(AdapterError::MissingIoReadAuthorization)?,
                    )
                    .map_err(AdapterError::Ledger)?,
                )
            } else {
                None
            };
            let interrupt_ack_descriptor = if operation == BusOperation::InterruptAcknowledge {
                Some(
                    TransactionDescriptor::interrupt_acknowledge_authorized(
                        key,
                        address,
                        interrupt_mode
                            .ok_or(AdapterError::InvalidInterruptAcknowledgeAuthorization)?,
                        interrupt_ack_authorization
                            .ok_or(AdapterError::MissingInterruptAcknowledgeAuthorization)?,
                    )
                    .map_err(AdapterError::Ledger)?,
                )
            } else {
                None
            };

            match operation {
                BusOperation::OpcodeFetch => TransactionDescriptor::opcode_fetch(key, address),
                BusOperation::MemoryRead => TransactionDescriptor::memory_read(key, address),
                BusOperation::MemoryWrite => TransactionDescriptor::memory_write(
                    key,
                    address,
                    write_data.ok_or(AdapterError::WrongOperation)?,
                ),
                BusOperation::IoRead => io_read_descriptor.ok_or(TransactionError::Blocked),
                BusOperation::IoWrite => {
                    let plan =
                        io_write_commit_plan.ok_or(AdapterError::MissingIoWriteCommitPlan)?;
                    if !plan.authorizes_io_write(key, address) {
                        return Err(AdapterError::InvalidIoWriteCommitPlan);
                    }
                    TransactionDescriptor::io_write(
                        key,
                        address,
                        write_data.ok_or(AdapterError::WrongOperation)?,
                        plan,
                    )
                }
                BusOperation::InterruptAcknowledge => {
                    interrupt_ack_descriptor.ok_or(TransactionError::Blocked)
                }
                BusOperation::Refresh => return Err(AdapterError::WrongOperation),
            }
            .map_err(AdapterError::Ledger)
        };

        // Fast path: repeated T-state actions for the currently pending
        // transaction match `pending_key == Some(key)`. Since pending and
        // terminal keys are always disjoint in a monotonic-ID adapter, check
        // the pending match before inspecting `self.terminal`.
        if let Some(pending) = self.pending.as_ref()
            && pending.descriptor().key() == key
        {
            let pending_descriptor = pending.descriptor();
            if m1_refresh {
                return if pending_descriptor.operation() == BusOperation::OpcodeFetch
                    && pending_descriptor.write_data() == write_data
                {
                    Ok(key)
                } else {
                    Err(AdapterError::DescriptorMismatch)
                };
            }
            if operation == BusOperation::IoWrite {
                if io_write_commit_plan.is_some() {
                    return Err(AdapterError::UnexpectedIoWriteCommitPlan);
                }
                return if pending_descriptor.operation() == BusOperation::IoWrite
                    && pending_descriptor.address() == address
                    && pending_descriptor.write_data() == write_data
                {
                    Ok(key)
                } else {
                    Err(AdapterError::DescriptorMismatch)
                };
            }
            if operation == BusOperation::IoRead {
                let authorization =
                    io_read_authorization.ok_or(AdapterError::MissingIoReadAuthorization)?;
                TransactionDescriptor::validate_io_read_authorization(key, address, authorization)
                    .map_err(AdapterError::Ledger)?;
            }

            let matches_pending = match operation {
                BusOperation::OpcodeFetch
                | BusOperation::MemoryRead
                | BusOperation::MemoryWrite => {
                    pending_descriptor.operation() == operation
                        && pending_descriptor.address() == address
                        && pending_descriptor.write_data() == write_data
                }
                BusOperation::IoRead => {
                    pending_descriptor.operation() == operation
                        && pending_descriptor.address() == address
                        && pending_descriptor.write_data() == write_data
                        && pending_descriptor.io_read_authorization() == io_read_authorization
                }
                BusOperation::InterruptAcknowledge => {
                    pending_descriptor.operation() == operation
                        && pending_descriptor.address() == address
                        && pending_descriptor.write_data() == write_data
                        && pending_descriptor.interrupt_ack_authorization()
                            == interrupt_ack_authorization
                        && pending_descriptor.interrupt_ack_mode() == interrupt_mode
                }
                BusOperation::IoWrite | BusOperation::Refresh => false,
            };
            return if matches_pending {
                Ok(key)
            } else {
                Err(AdapterError::DescriptorMismatch)
            };
        }

        // A terminal retry is idempotent even while a newer transaction is
        // pending. Preserve that precedence without constructing descriptors
        // for ordinary pending T-state repetitions.
        if m1_refresh {
            if let Some(terminal) = self.terminal.as_ref()
                && terminal.key() == key
            {
                return if terminal.operation() == BusOperation::OpcodeFetch {
                    Ok(key)
                } else {
                    Err(AdapterError::InvalidInput)
                };
            }
        } else if let Some(terminal) = self.terminal.as_ref()
            && terminal.key() == key
        {
            let descriptor = build_descriptor()?;
            return if terminal.descriptor() == &descriptor {
                Ok(key)
            } else {
                Err(AdapterError::InvalidInput)
            };
        }

        if self.pending.is_some() {
            return Err(AdapterError::PendingTransactionActive);
        }

        if m1_refresh {
            if self
                .terminal_through
                .is_some_and(|terminal| transaction_id <= terminal)
            {
                return Err(AdapterError::TransactionAlreadyTerminal);
            }
            return Err(AdapterError::NoPendingTransaction);
        }

        let descriptor = build_descriptor()?;
        if self
            .terminal_through
            .is_some_and(|terminal| transaction_id <= terminal)
        {
            return Err(AdapterError::TransactionAlreadyTerminal);
        }

        let mut pending = PendingBusTransaction::new(descriptor).map_err(AdapterError::Ledger)?;
        pending.begin().map_err(AdapterError::Ledger)?;
        self.pending_key = Some(key);
        self.pending_operation = Some(operation);
        self.pending_address = Some(address);
        self.pending_write_data = write_data;
        self.pending = Some(pending);
        Ok(key)
    }

    #[inline]
    pub fn record_wait_sample(
        &mut self,
        key: TransactionKey,
        sample_id: u32,
        source: WaitSource,
        boundary: WaitBoundary,
        asserted: bool,
    ) -> Result<WaitObservation, AdapterError> {
        self.validate_pending_key(key)?;
        self.pending
            .as_mut()
            .ok_or(AdapterError::NoPendingTransaction)?
            .record_wait_sample(key, sample_id, source, boundary, asserted)
            .map_err(AdapterError::Ledger)
    }

    /// Automatic TW is tracked separately from externally sampled WAIT.
    pub fn record_automatic_tw(
        &mut self,
        key: TransactionKey,
        tw_index: u8,
    ) -> Result<(), AdapterError> {
        self.validate_pending_key(key)?;
        self.pending
            .as_mut()
            .ok_or(AdapterError::NoPendingTransaction)?
            .record_automatic_tw(key, tw_index)
            .map_err(AdapterError::Ledger)
    }

    #[inline]
    pub fn sample_read(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        value: u64,
    ) -> Result<BusSample, AdapterError> {
        self.validate_pending_key(key)?;
        if !matches!(
            self.pending_operation,
            Some(
                BusOperation::OpcodeFetch
                    | BusOperation::MemoryRead
                    | BusOperation::IoRead
                    | BusOperation::InterruptAcknowledge
            )
        ) {
            return Err(AdapterError::WrongOperation);
        }
        self.pending
            .as_mut()
            .ok_or(AdapterError::NoPendingTransaction)?
            .sample(key, marker_id, boundary, value)
            .map_err(AdapterError::Ledger)
    }

    /// Capture a read value and its device-side read effect exactly once.
    /// The closure is not invoked again when the marker already has a sample.
    pub fn sample_read_with<F>(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        sample_device: F,
    ) -> Result<BusSample, AdapterError>
    where
        F: FnOnce() -> u64,
    {
        self.validate_pending_key(key)?;
        if !matches!(
            self.pending_operation,
            Some(BusOperation::OpcodeFetch | BusOperation::MemoryRead | BusOperation::IoRead)
        ) {
            return Err(AdapterError::WrongOperation);
        }
        self.pending
            .as_mut()
            .ok_or(AdapterError::NoPendingTransaction)?
            .sample_with(key, marker_id, boundary, sample_device)
            .map_err(AdapterError::Ledger)
    }

    /// Stage a device read against a cloned device state. A failed transform
    /// leaves the device untouched and requires explicit owner recovery.
    pub fn sample_read_staged<S, E, F>(
        &mut self,
        key: TransactionKey,
        staged: StagedSample,
        device_state: &mut S,
        sample_device: F,
    ) -> Result<BusSample, CommitError<E>>
    where
        S: Clone,
        F: FnOnce(&mut S) -> Result<u64, E>,
    {
        if self.pending_key != Some(key) {
            return Err(CommitError::Transaction(TransactionError::StaleTransaction));
        }
        if !matches!(
            self.pending_operation,
            Some(
                BusOperation::OpcodeFetch
                    | BusOperation::MemoryRead
                    | BusOperation::IoRead
                    | BusOperation::InterruptAcknowledge
            )
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }
        let Some(pending) = self.pending.as_mut() else {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        };
        pending.sample_staged(key, staged, device_state, sample_device)
    }

    /// Apply a caller-owned device effect at the declared commit edge. An
    /// Err or panic is treated as an ambiguous Failed effect; automatic retry
    /// and recovery are blocked. Prefer commit_write_staged or
    /// commit_write_infallible where their contracts fit.
    pub fn commit_write<E, F>(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        effect_id: u64,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        F: FnOnce() -> Result<(), E>,
    {
        if self.pending_key != Some(key) {
            return Err(CommitError::Transaction(TransactionError::StaleTransaction));
        }
        if !matches!(
            self.pending_operation,
            Some(BusOperation::MemoryWrite | BusOperation::IoWrite)
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }
        let Some(pending) = self.pending.as_mut() else {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        };
        pending.commit_with(key, marker_id, boundary, effect_id, apply_effect)
    }

    /// Commit one infallible, indivisible device effect. Multi-step or
    /// fallible device updates must use staged state or separate effect markers.
    pub fn commit_write_infallible<F>(
        &mut self,
        key: TransactionKey,
        marker_id: u8,
        boundary: BusBoundary,
        effect_id: u64,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<core::convert::Infallible>>
    where
        F: FnOnce(),
    {
        if self.pending_key != Some(key) {
            return Err(CommitError::Transaction(TransactionError::StaleTransaction));
        }
        if !matches!(
            self.pending_operation,
            Some(BusOperation::MemoryWrite | BusOperation::IoWrite)
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }
        let Some(pending) = self.pending.as_mut() else {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        };
        pending.commit_infallible(key, marker_id, boundary, effect_id, apply_effect)
    }

    /// Stage a write against cloned device state and publish it with the
    /// COMMIT receipt only after every subeffect succeeds.
    pub fn commit_write_staged<S, E, F>(
        &mut self,
        key: TransactionKey,
        staged: StagedCommit,
        device_state: &mut S,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        S: Clone,
        F: FnOnce(&mut S) -> Result<(), E>,
    {
        if self.pending_key != Some(key) {
            return Err(CommitError::Transaction(TransactionError::StaleTransaction));
        }
        if !matches!(
            self.pending_operation,
            Some(BusOperation::MemoryWrite | BusOperation::IoWrite)
        ) {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        }
        let Some(pending) = self.pending.as_mut() else {
            return Err(CommitError::Transaction(TransactionError::InvalidState));
        };
        pending.commit_staged(key, staged, device_state, apply_effect)
    }

    /// Fail the active transaction without discarding its applied prefix.
    pub fn fail_transaction(
        &mut self,
        key: TransactionKey,
        owner: u64,
        failure_code: u16,
    ) -> Result<(), AdapterError> {
        self.validate_pending_key(key)?;
        if owner != self.owner {
            return Err(AdapterError::Ledger(TransactionError::OwnerMismatch));
        }
        self.pending
            .as_mut()
            .ok_or(AdapterError::NoPendingTransaction)?
            .fail(failure_code)
            .map_err(AdapterError::Ledger)
    }

    /// Explicit recovery is owner-authorized and resumes only the pending suffix.
    /// It does not execute an effect; the owner must submit the next marker.
    pub fn recover_transaction(
        &mut self,
        key: TransactionKey,
        owner: u64,
    ) -> Result<(), AdapterError> {
        self.validate_pending_key(key)?;
        if owner != self.owner {
            return Err(AdapterError::Ledger(TransactionError::OwnerMismatch));
        }
        self.pending
            .as_mut()
            .ok_or(AdapterError::NoPendingTransaction)?
            .recover(owner)
            .map_err(AdapterError::Ledger)
    }

    /// Complete the transaction after the CPU has consumed its sample/receipt.
    #[inline]
    pub fn complete(&mut self, key: TransactionKey) -> Result<(), AdapterError> {
        self.validate_pending_key(key)?;
        let terminal = {
            let pending = self
                .pending
                .as_mut()
                .ok_or(AdapterError::NoPendingTransaction)?;
            pending.complete().map_err(AdapterError::Ledger)?;
            pending.snapshot()
        };
        self.terminal = Some(terminal);
        self.terminal_through = Some(key.id);
        self.clear_pending();
        Ok(())
    }

    /// Record a complete uninterrupted OpcodeFetch (M1) transaction with
    /// inactive T2 WAIT and T3 opcode sample, leaving the adapter in the exact
    /// same terminal state as phase-by-phase admission and completion.
    #[inline]
    pub fn record_completed_opcode_fetch(
        &mut self,
        transaction_id: u64,
        address: u16,
        wait_source: WaitSource,
        opcode: u8,
    ) -> Result<(WaitObservation, BusSample), AdapterError> {
        if self.pending.is_some() {
            return Err(AdapterError::PendingTransactionActive);
        }
        if self
            .terminal_through
            .is_some_and(|terminal| transaction_id <= terminal)
        {
            return Err(AdapterError::TransactionAlreadyTerminal);
        }
        let key = TransactionKey {
            owner: self.owner,
            id: transaction_id,
            generation: self.generation,
        };
        let (wait_obs, sample, snapshot) =
            PendingBusTransaction::completed_uninterrupted_opcode_fetch(
                key,
                address,
                wait_source,
                opcode,
            )
            .map_err(AdapterError::Ledger)?;
        self.terminal = Some(snapshot);
        self.terminal_through = Some(transaction_id);
        Ok((wait_obs, sample))
    }

    /// Record a complete uninterrupted 3-T-state MemoryRead transaction with
    /// inactive T2 WAIT and T3 data sample.
    #[inline]
    pub fn record_completed_memory_read(
        &mut self,
        transaction_id: u64,
        address: u16,
        wait_source: WaitSource,
        value: u8,
    ) -> Result<(WaitObservation, BusSample), AdapterError> {
        if self.pending.is_some() {
            return Err(AdapterError::PendingTransactionActive);
        }
        if self
            .terminal_through
            .is_some_and(|terminal| transaction_id <= terminal)
        {
            return Err(AdapterError::TransactionAlreadyTerminal);
        }
        let key = TransactionKey {
            owner: self.owner,
            id: transaction_id,
            generation: self.generation,
        };
        let (wait_obs, sample, snapshot) =
            PendingBusTransaction::completed_uninterrupted_memory_read(
                key,
                address,
                wait_source,
                value,
            )
            .map_err(AdapterError::Ledger)?;
        self.terminal = Some(snapshot);
        self.terminal_through = Some(transaction_id);
        Ok((wait_obs, sample))
    }

    /// Record a complete uninterrupted 3-T-state infallible MemoryWrite
    /// transaction with inactive T2 WAIT and T3 WR-deassert commit.
    #[inline]
    pub fn record_completed_memory_write_infallible<F>(
        &mut self,
        transaction_id: u64,
        address: u16,
        data: u8,
        effect_id: u64,
        wait_source: WaitSource,
        apply_effect: F,
    ) -> Result<(WaitObservation, CommitReceipt), AdapterError>
    where
        F: FnOnce(),
    {
        if self.pending.is_some() {
            return Err(AdapterError::PendingTransactionActive);
        }
        if self
            .terminal_through
            .is_some_and(|terminal| transaction_id <= terminal)
        {
            return Err(AdapterError::TransactionAlreadyTerminal);
        }
        let key = TransactionKey {
            owner: self.owner,
            id: transaction_id,
            generation: self.generation,
        };
        let (wait_obs, receipt, snapshot) =
            PendingBusTransaction::completed_uninterrupted_memory_write_infallible(
                key,
                address,
                data,
                effect_id,
                wait_source,
                apply_effect,
            )
            .map_err(AdapterError::Ledger)?;
        self.terminal = Some(snapshot);
        self.terminal_through = Some(transaction_id);
        Ok((wait_obs, receipt))
    }

    /// Record a complete uninterrupted 4-T-state infallible IoWrite
    /// transaction with inactive T2 and TW WAIT samples and T3 completion commit.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn record_completed_io_write_infallible<F>(
        &mut self,
        transaction_id: u64,
        port_address: u16,
        data: u8,
        effect_id: u64,
        commit_plan: sun_bus_core::CommitPlan,
        wait_source: WaitSource,
        apply_effect: F,
    ) -> Result<(WaitObservation, WaitObservation, CommitReceipt), AdapterError>
    where
        F: FnOnce(),
    {
        if self.pending.is_some() {
            return Err(AdapterError::PendingTransactionActive);
        }
        if self
            .terminal_through
            .is_some_and(|terminal| transaction_id <= terminal)
        {
            return Err(AdapterError::TransactionAlreadyTerminal);
        }
        let key = TransactionKey {
            owner: self.owner,
            id: transaction_id,
            generation: self.generation,
        };
        let (wait_obs_t2, wait_obs_tw, receipt, snapshot) =
            PendingBusTransaction::completed_uninterrupted_io_write_infallible(
                key,
                port_address,
                data,
                effect_id,
                commit_plan,
                wait_source,
                apply_effect,
            )
            .map_err(AdapterError::Ledger)?;
        self.terminal = Some(snapshot);
        self.terminal_through = Some(transaction_id);
        Ok((wait_obs_t2, wait_obs_tw, receipt))
    }

    /// Local ledger cancellation test hook. Production cancellation stays
    /// unavailable until a coordinator supplies the global A(E) admission.
    #[cfg(test)]
    pub(crate) fn cancel(&mut self, key: TransactionKey) -> Result<(), AdapterError> {
        self.validate_pending_key(key)?;
        let terminal = {
            let pending = self
                .pending
                .as_mut()
                .ok_or(AdapterError::NoPendingTransaction)?;
            pending.cancel().map_err(AdapterError::Ledger)?;
            pending.snapshot()
        };
        self.terminal = Some(terminal);
        self.terminal_through = Some(key.id);
        self.clear_pending();
        Ok(())
    }

    /// Advance the adapter generation as part of an owner-authorized CPU RESET.
    ///
    /// This is not a general transaction-cancellation API. It cancels only the
    /// currently pending ledger when bus-core permits cancellation; sampled or
    /// otherwise non-cancellable work fails closed. Old-generation terminal
    /// records are discarded so no receipt can be replayed into the new epoch.
    pub fn reset_generation_for_owner(
        &mut self,
        owner: u64,
        current_generation: u64,
        new_generation: u64,
    ) -> Result<Option<TransactionKey>, AdapterError> {
        if owner != self.owner
            || current_generation != self.generation
            || new_generation <= current_generation
        {
            return Err(AdapterError::InvalidInput);
        }

        let mut staged = *self;
        let has_pending = staged.pending.is_some();
        if has_pending
            != (staged.pending_key.is_some()
                && staged.pending_operation.is_some()
                && staged.pending_address.is_some())
            || (!has_pending && staged.pending_write_data.is_some())
        {
            return Err(AdapterError::SnapshotIncompatible);
        }

        let cancelled_key = staged.pending_key;
        if let Some(key) = cancelled_key {
            staged.validate_pending_key(key)?;
            staged
                .pending
                .as_mut()
                .ok_or(AdapterError::NoPendingTransaction)?
                .cancel()
                .map_err(AdapterError::Ledger)?;
        }

        staged.generation = new_generation;
        staged.terminal = None;
        staged.terminal_through = None;
        staged.clear_pending();
        *self = staged;
        Ok(cancelled_key)
    }

    /// Return the retained terminal record for an exact transaction key.
    pub fn terminal_snapshot(&self, key: TransactionKey) -> Option<BusTransactionSnapshot> {
        match self.terminal {
            Some(snapshot) if snapshot.key() == key => Some(snapshot),
            _ => None,
        }
    }

    pub const fn snapshot(&self) -> Z80BusAdapterSnapshot {
        Z80BusAdapterSnapshot {
            owner: self.owner,
            generation: self.generation,
            pending_key: self.pending_key,
            pending_operation: self.pending_operation,
            pending_address: self.pending_address,
            pending_write_data: self.pending_write_data,
            pending: match self.pending {
                Some(pending) => Some(pending.snapshot()),
                None => None,
            },
            terminal_through: self.terminal_through,
            terminal: self.terminal,
        }
    }

    pub fn restore(snapshot: Z80BusAdapterSnapshot) -> Result<Self, AdapterError> {
        let has_pending = snapshot.pending.is_some();
        if has_pending
            != (snapshot.pending_key.is_some()
                && snapshot.pending_operation.is_some()
                && snapshot.pending_address.is_some())
            || (!has_pending && snapshot.pending_write_data.is_some())
        {
            return Err(AdapterError::SnapshotIncompatible);
        }

        if let Some(key) = snapshot.pending_key
            && (key.owner != snapshot.owner
                || key.generation != snapshot.generation
                || snapshot
                    .terminal_through
                    .is_some_and(|terminal| key.id <= terminal))
        {
            return Err(AdapterError::SnapshotIncompatible);
        }
        if matches!(
            snapshot.pending_operation,
            Some(BusOperation::MemoryWrite | BusOperation::IoWrite)
        ) != snapshot.pending_write_data.is_some()
        {
            return Err(AdapterError::SnapshotIncompatible);
        }

        match snapshot.terminal {
            Some(terminal)
                if snapshot.terminal_through == Some(terminal.key().id)
                    && terminal.key().owner == snapshot.owner
                    && terminal.key().generation == snapshot.generation
                    && matches!(
                        terminal.state(),
                        sun_bus_core::TransactionState::Completed
                            | sun_bus_core::TransactionState::Cancelled
                    ) =>
            {
                PendingBusTransaction::restore(terminal).map_err(AdapterError::Ledger)?;
            }
            None if snapshot.terminal_through.is_none() => {}
            _ => return Err(AdapterError::SnapshotIncompatible),
        }

        if let Some(ledger_snapshot) = snapshot.pending {
            let key = snapshot
                .pending_key
                .ok_or(AdapterError::SnapshotIncompatible)?;
            if ledger_snapshot.key() != key
                || Some(ledger_snapshot.operation()) != snapshot.pending_operation
                || Some(ledger_snapshot.address()) != snapshot.pending_address
                || ledger_snapshot.write_data() != snapshot.pending_write_data
                || !matches!(
                    ledger_snapshot.operation(),
                    BusOperation::OpcodeFetch
                        | BusOperation::MemoryRead
                        | BusOperation::MemoryWrite
                        | BusOperation::IoRead
                        | BusOperation::IoWrite
                        | BusOperation::InterruptAcknowledge
                )
            {
                return Err(AdapterError::SnapshotIncompatible);
            }
        }

        let pending = match snapshot.pending {
            Some(pending) => {
                Some(PendingBusTransaction::restore(pending).map_err(AdapterError::Ledger)?)
            }
            None => None,
        };

        Ok(Self {
            owner: snapshot.owner,
            generation: snapshot.generation,
            pending_key: snapshot.pending_key,
            pending_operation: snapshot.pending_operation,
            pending_address: snapshot.pending_address,
            pending_write_data: snapshot.pending_write_data,
            pending,
            terminal_through: snapshot.terminal_through,
            terminal: snapshot.terminal,
        })
    }

    #[track_caller]
    fn validate_pending_key(&self, key: TransactionKey) -> Result<(), AdapterError> {
        if self.pending_key != Some(key) {
            // Error-only diagnostics: capture the exact caller and both sides of
            // the identity comparison without adding work to successful T-states.
            eprintln!(
                "Z80_BUS_ADAPTER_STALE_KEY caller={} attempted={:?} pending={:?} operation={:?} address={:?} terminal_through={:?} terminal={:?}",
                std::panic::Location::caller(),
                key,
                self.pending_key,
                self.pending_operation,
                self.pending_address,
                self.terminal_through,
                self.terminal.map(|terminal| terminal.key()),
            );
            return Err(AdapterError::StaleKey);
        }
        if self.pending.is_none() {
            return Err(AdapterError::NoPendingTransaction);
        }
        Ok(())
    }

    fn clear_pending(&mut self) {
        self.pending_key = None;
        self.pending_operation = None;
        self.pending_address = None;
        self.pending_write_data = None;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{AdapterError, Z80BusAdapter};
    use std::cell::Cell;
    use sun_bus_core::{
        BusBoundary, CommitError, CommitPlan, EvidenceClass, StagedSample, TransactionError,
        TransactionKey, WaitBoundary, WaitSource,
    };
    use sun_device_contracts::{
        DeviceIdentity, DeviceRevision, EvidenceClass as DeviceEvidenceClass,
        InterruptAcknowledgeAuthorizationSelector, IoCommitAuthorization,
        IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection, IoOperationId,
        IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
        IoReadEffectDisposition, IoReadEffectId, IoReadOperationContract, IoReadSampleBoundary,
        PortMatch, ProfileIdentity, SoftwareDeviceModelIdentity, TestEvidence,
        resolve_software_compatibility_interrupt_acknowledge_authorization,
    };
    use sun_z80_core::{
        InterruptAcknowledgePhase, InterruptAcknowledgePins, IoCyclePhase, IoReadPins, IoWritePins,
        M1Phase, M1Pins, MemoryWritePhase, Z80, Z80Action, Z80InterruptMode, Z80Registers,
    };

    fn io_write_authorization(owner_id: u64, port_address: u16) -> IoCommitAuthorization {
        IoCommitAuthorization::test_fixture(
            IoCommitAuthorizationSelector::new(
                ProfileIdentity::new("sms1-adapter-test", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-adapter-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-adapter-test", DeviceRevision::Exact(1)).unwrap(),
                IoOperationId::new("vdp-control-write-test").unwrap(),
                PortMatch::new(port_address, u16::MAX).unwrap(),
                IoDirection::Write,
            ),
            TestEvidence {
                digest: [0xA5; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://adapter/io-write",
                source_revision: "adapter-fixture-1",
                observation_scenario: Some("one-control-write"),
            },
            IoCommitRuntimeIdentity::new(owner_id, 4).unwrap(),
        )
        .unwrap()
    }

    fn io_read_authorization(
        owner_id: u64,
        generation: u64,
        port_address: u16,
        effect: IoReadEffectDisposition,
    ) -> IoReadAuthorization {
        IoReadAuthorization::test_fixture(
            IoReadAuthorizationSelector::new(
                ProfileIdentity::new("sms1-adapter-read-test", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-adapter-read-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-adapter-read-test", DeviceRevision::Exact(1)).unwrap(),
                IoOperationId::new("sms1.vdp.read-data-test").unwrap(),
                PortMatch::new(port_address, u16::MAX).unwrap(),
                IoReadOperationContract::new(
                    IoReadSampleBoundary::T3Inference,
                    effect,
                    IoReadDriveDisposition::FullByteDriven,
                ),
            ),
            TestEvidence {
                digest: [0x6B; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://adapter/io-read",
                source_revision: "adapter-read-fixture-1",
                observation_scenario: Some("exact-port-read"),
            },
            IoCommitRuntimeIdentity::new(owner_id, generation).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn identity_returns_only_owner_and_generation() {
        let adapter = Z80BusAdapter::new(0x41, 2);
        let snapshot = adapter.snapshot();

        assert_eq!(adapter.identity(), (0x41, 2));
        assert_eq!(adapter.identity(), (snapshot.owner, snapshot.generation));
    }

    #[test]
    fn pending_memory_read_reuses_descriptor_and_rejects_address_change() {
        let read = |address| {
            Z80Action::MemoryRead(sun_z80_core::MemoryReadPins {
                transaction_id: 7,
                phase: sun_z80_core::MemoryReadPhase::T1,
                address,
                m1_n: true,
                mreq_n: false,
                rd_n: false,
                rfsh_n: true,
                wait_sample: false,
                data_sample: false,
                transaction_complete: false,
            })
        };
        let mut adapter = Z80BusAdapter::new(0x41, 2);
        let key = adapter.admit_action(read(0xC000)).unwrap();

        assert_eq!(adapter.admit_action(read(0xC000)), Ok(key));
        assert_eq!(
            adapter.admit_action(read(0xC001)),
            Err(AdapterError::DescriptorMismatch)
        );
        assert!(adapter.has_pending_transaction());
    }

    #[test]
    fn m1_actions_reuse_one_ledger_and_complete_after_opcode_sample() {
        let mut cpu = Z80::new(Z80Registers::default());
        cpu.begin_instruction().unwrap();
        let action = cpu.next_action().unwrap();
        let mut adapter = Z80BusAdapter::new(0, 0);

        let key = adapter.admit_action(action).unwrap();
        assert_eq!(adapter.admit_action(action), Ok(key));
        let wait = adapter
            .record_wait_sample(key, 0, WaitSource::Fixture, WaitBoundary::T2Falling, false)
            .unwrap();
        assert_eq!(wait.key(), key);
        let sample = adapter
            .sample_read(key, 0, BusBoundary::M1OpcodeT3, 0x00)
            .unwrap();
        assert_eq!(sample.key(), key);
        assert_eq!(sample.value(), 0x00);
        adapter.complete(key).unwrap();
        assert!(!adapter.has_pending_transaction());
    }

    #[test]
    fn m1_refresh_t4_reuses_opcode_fetch_identity_and_keeps_fetch_address() {
        let mut adapter = Z80BusAdapter::new(0x41, 2);
        let fetch = Z80Action::M1(M1Pins {
            transaction_id: 12,
            phase: M1Phase::T1,
            address: 0x4000,
            m1_n: false,
            mreq_n: true,
            rd_n: true,
            rfsh_n: true,
            wait_sample: false,
            opcode_sample: false,
        });
        let refresh = Z80Action::M1(M1Pins {
            transaction_id: 12,
            phase: M1Phase::T4,
            address: 0x1234,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            rfsh_n: false,
            wait_sample: false,
            opcode_sample: false,
        });

        let key = adapter.admit_action(fetch).unwrap();
        assert_eq!(adapter.admit_action(refresh), Ok(key));
        assert_eq!(adapter.snapshot().pending_address, Some(0x4000));

        let mut empty = Z80BusAdapter::new(0x41, 2);
        assert_eq!(
            empty.admit_action(refresh),
            Err(AdapterError::NoPendingTransaction)
        );
    }

    #[test]
    fn write_commit_receipt_survives_adapter_restore_without_reapplying_effect() {
        let action = Z80Action::MemoryWrite(sun_z80_core::MemoryWritePins {
            transaction_id: 4,
            phase: MemoryWritePhase::T3,
            address: 0xC123,
            data: 0xA5,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            wr_n: false,
            rfsh_n: true,
            wait_sample: false,
            commit_boundary: true,
        });
        let mut adapter = Z80BusAdapter::new(0x51, 7);
        let key = adapter.admit_action(action).unwrap();
        let effects = Cell::new(0_u8);

        let receipt = adapter
            .commit_write(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                0xC123_A500,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();
        let snapshot = adapter.snapshot();
        let mut restored = Z80BusAdapter::restore(snapshot).unwrap();
        let retry = restored
            .commit_write(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                0xC123_A500,
                || {
                    effects.set(effects.get() + 1);
                    Ok::<(), ()>(())
                },
            )
            .unwrap();

        assert_eq!(receipt, retry);
        assert_eq!(effects.get(), 1);
        restored.complete(key).unwrap();
        assert_eq!(restored.admit_action(action), Ok(key));
        let terminal = restored.terminal_snapshot(key).unwrap();
        assert_eq!(terminal.state(), sun_bus_core::TransactionState::Completed);
        assert!(terminal.is_committed(0));
        assert_eq!(terminal.commit_effect_id(0), Some(0xC123_A500));
    }

    #[test]
    fn io_read_admission_without_authorization_is_blocked_before_ledger_mutation() {
        let action = Z80Action::IoRead(IoReadPins {
            transaction_id: 31,
            phase: IoCyclePhase::T1,
            port_address: 0xA5BE,
            iorq_n: true,
            rd_n: true,
            wait_sample: false,
            data_sample: false,
        });
        let mut adapter = Z80BusAdapter::new(0x71, 4);
        let before = adapter.snapshot();

        assert_eq!(
            adapter.admit_action(action),
            Err(AdapterError::MissingIoReadAuthorization)
        );
        assert_eq!(adapter.snapshot(), before);
        assert!(!adapter.has_pending_transaction());
    }

    #[test]
    fn pending_io_read_reuses_only_the_exact_authorization() {
        let action = Z80Action::IoRead(IoReadPins {
            transaction_id: 32,
            phase: IoCyclePhase::T1,
            port_address: 0xA5BE,
            iorq_n: true,
            rd_n: true,
            wait_sample: false,
            data_sample: false,
        });
        let mut adapter = Z80BusAdapter::new(0x71, 4);
        let authorization =
            io_read_authorization(0x71, 4, 0xA5BE, IoReadEffectDisposition::NoStateMutation);
        let key = adapter
            .admit_action_with_io_read_authorization(action, Some(authorization))
            .unwrap();

        assert_eq!(
            adapter.admit_action_with_io_read_authorization(action, Some(authorization)),
            Ok(key)
        );
        let changed_authorization = io_read_authorization(
            0x71,
            4,
            0xA5BE,
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("alternate-read-effect").unwrap(),
            },
        );
        assert_eq!(
            adapter.admit_action_with_io_read_authorization(action, Some(changed_authorization)),
            Err(AdapterError::DescriptorMismatch)
        );
        assert!(adapter.has_pending_transaction());

        let invalid_authorization =
            io_read_authorization(0x71, 4, 0xA5BF, IoReadEffectDisposition::NoStateMutation);
        assert_eq!(
            adapter.admit_action_with_io_read_authorization(action, Some(invalid_authorization)),
            Err(AdapterError::Ledger(TransactionError::InvalidDescriptor))
        );
    }

    #[test]
    fn authorized_io_read_uses_value_only_sample_and_rejects_closure_sampling() {
        let action = Z80Action::IoRead(IoReadPins {
            transaction_id: 33,
            phase: IoCyclePhase::T1,
            port_address: 0xA5BE,
            iorq_n: true,
            rd_n: true,
            wait_sample: false,
            data_sample: false,
        });
        let mut adapter = Z80BusAdapter::new(0x71, 4);
        let authorization =
            io_read_authorization(0x71, 4, 0xA5BE, IoReadEffectDisposition::NoStateMutation);
        let key = adapter
            .admit_action_with_io_read_authorization(action, Some(authorization))
            .unwrap();
        adapter
            .record_wait_sample(key, 0, WaitSource::Fixture, WaitBoundary::T2Falling, false)
            .unwrap();
        adapter.record_automatic_tw(key, 0).unwrap();
        adapter
            .record_wait_sample(key, 1, WaitSource::Fixture, WaitBoundary::TwFalling, false)
            .unwrap();

        let effects = Cell::new(0_u8);
        let before = adapter.snapshot();
        assert!(matches!(
            adapter.sample_read_with(key, 0, BusBoundary::IoReadT3Inference, || {
                effects.set(effects.get() + 1);
                0x5A
            }),
            Err(AdapterError::Ledger(TransactionError::Blocked))
        ));
        assert_eq!(effects.get(), 0);
        assert_eq!(adapter.snapshot(), before);

        let sample = adapter
            .sample_read(key, 0, BusBoundary::IoReadT3Inference, 0x5A)
            .unwrap();
        let retry = adapter
            .sample_read(key, 0, BusBoundary::IoReadT3Inference, 0x5A)
            .unwrap();
        assert_eq!(
            adapter.sample_read(key, 0, BusBoundary::IoReadT3Inference, 0xEE),
            Err(AdapterError::Ledger(TransactionError::ConflictingSample))
        );
        assert_eq!(sample, retry);
        assert_eq!(sample.value(), 0x5A);
        adapter.complete(key).unwrap();
        assert!(!adapter.has_pending_transaction());
    }

    #[test]
    fn stateful_io_read_uses_staged_device_state_and_retries_once() {
        let action = Z80Action::IoRead(IoReadPins {
            transaction_id: 34,
            phase: IoCyclePhase::T1,
            port_address: 0x00BF,
            iorq_n: true,
            rd_n: true,
            wait_sample: false,
            data_sample: false,
        });
        let mut adapter = Z80BusAdapter::new(0x71, 4);
        let authorization = io_read_authorization(
            0x71,
            4,
            0x00BF,
            IoReadEffectDisposition::StatefulSample {
                effect: IoReadEffectId::new("vdp-read-status-ack").unwrap(),
            },
        );
        let key = adapter
            .admit_action_with_io_read_authorization(action, Some(authorization))
            .unwrap();
        adapter
            .record_wait_sample(key, 0, WaitSource::Fixture, WaitBoundary::T2Falling, false)
            .unwrap();
        adapter.record_automatic_tw(key, 0).unwrap();
        adapter
            .record_wait_sample(key, 1, WaitSource::Fixture, WaitBoundary::TwFalling, false)
            .unwrap();

        let mut device_state = 0_u8;
        let first = adapter
            .sample_read_staged(
                key,
                StagedSample::new(0, BusBoundary::IoReadT3Inference, 0x4001),
                &mut device_state,
                |staged| {
                    *staged += 1;
                    Ok::<u64, ()>(0xE0)
                },
            )
            .unwrap();
        let retry = adapter
            .sample_read_staged(
                key,
                StagedSample::new(0, BusBoundary::IoReadT3Inference, 0x4001),
                &mut device_state,
                |staged| {
                    *staged += 1;
                    Ok::<u64, ()>(0x00)
                },
            )
            .unwrap();

        assert_eq!(first, retry);
        assert_eq!(first.value(), 0xE0);
        assert_eq!(device_state, 1);
        adapter.complete(key).unwrap();
    }

    #[test]
    fn io_write_requires_typed_authorization_and_commits_exactly_once_after_restore() {
        let action = Z80Action::IoWrite(IoWritePins {
            transaction_id: 32,
            phase: IoCyclePhase::T1,
            port_address: 0x66BE,
            data: 0x66,
            iorq_n: true,
            wr_n: true,
            wait_sample: false,
            device_commit_pending: false,
        });
        let mut adapter = Z80BusAdapter::new(0x72, 4);
        assert_eq!(
            adapter.admit_action(action),
            Err(AdapterError::MissingIoWriteCommitPlan)
        );

        let plan = CommitPlan {
            marker_id: 0,
            boundary: BusBoundary::IoWriteOperationCompletion,
            evidence: EvidenceClass::Observation,
            authorization: Some(io_write_authorization(0x72, 0x66BE)),
        };
        let key = adapter
            .admit_action_with_io_write_commit_plan(action, Some(plan))
            .unwrap();
        adapter
            .record_wait_sample(key, 0, WaitSource::Fixture, WaitBoundary::T2Falling, false)
            .unwrap();
        adapter.record_automatic_tw(key, 0).unwrap();
        adapter
            .record_wait_sample(key, 1, WaitSource::Fixture, WaitBoundary::TwFalling, false)
            .unwrap();

        let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
        let effects = Cell::new(0_u8);
        let receipt = restored
            .commit_write(key, 0, plan.boundary, 0x6601, || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            })
            .unwrap();
        let retry = restored
            .commit_write(key, 0, plan.boundary, 0x6601, || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            })
            .unwrap();
        assert_eq!(receipt, retry);
        assert_eq!(effects.get(), 1);
        restored.complete(key).unwrap();
        assert_eq!(
            restored.admit_action_with_io_write_commit_plan(action, Some(plan)),
            Ok(key)
        );
        let terminal = restored.terminal_snapshot(key).unwrap();
        assert_eq!(terminal.state(), sun_bus_core::TransactionState::Completed);
    }

    #[test]
    fn io_write_rejects_missing_or_mismatched_authorization_before_admission() {
        let action = Z80Action::IoWrite(IoWritePins {
            transaction_id: 33,
            phase: IoCyclePhase::T1,
            port_address: 0x00BE,
            data: 0xA5,
            iorq_n: true,
            wr_n: true,
            wait_sample: false,
            device_commit_pending: false,
        });
        let mut adapter = Z80BusAdapter::new(0x73, 4);
        let invalid_plans = [
            CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::MemoryWriteWrDeassert,
                evidence: EvidenceClass::Fact,
                authorization: None,
            },
            CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::IoWriteOperationCompletion,
                evidence: EvidenceClass::Observation,
                authorization: Some(io_write_authorization(0x99, 0x00BE)),
            },
            CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::IoWriteOperationCompletion,
                evidence: EvidenceClass::Observation,
                authorization: Some(io_write_authorization(0x73, 0x00BF)),
            },
            CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::IoWriteOperationCompletion,
                evidence: EvidenceClass::Observation,
                authorization: None,
            },
            CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::DeviceSpecific(0x1234),
                evidence: EvidenceClass::Observation,
                authorization: Some(io_write_authorization(0x73, 0x00BE)),
            },
            CommitPlan {
                marker_id: 1,
                boundary: BusBoundary::IoWriteOperationCompletion,
                evidence: EvidenceClass::Observation,
                authorization: Some(io_write_authorization(0x73, 0x00BE)),
            },
            CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::IoWriteOperationCompletion,
                evidence: EvidenceClass::Fact,
                authorization: Some(io_write_authorization(0x73, 0x00BE)),
            },
        ];
        for invalid in invalid_plans {
            assert_eq!(
                adapter.admit_action_with_io_write_commit_plan(action, Some(invalid)),
                Err(AdapterError::InvalidIoWriteCommitPlan)
            );
            assert!(!adapter.has_pending_transaction());
        }
    }

    #[test]
    fn completed_transaction_id_cannot_be_admitted_again_after_restore() {
        let action = Z80Action::M1(M1Pins {
            transaction_id: 21,
            phase: M1Phase::T1,
            address: 0x4000,
            m1_n: false,
            mreq_n: true,
            rd_n: true,
            rfsh_n: true,
            wait_sample: false,
            opcode_sample: false,
        });
        let mut adapter = Z80BusAdapter::new(0x61, 3);
        let key = adapter.admit_action(action).unwrap();
        adapter
            .sample_read(key, 0, BusBoundary::M1OpcodeT3, 0x00)
            .unwrap();
        adapter.complete(key).unwrap();

        let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
        assert_eq!(restored.admit_action(action), Ok(key));
        let terminal = restored.terminal_snapshot(key).unwrap();
        assert_eq!(terminal.state(), sun_bus_core::TransactionState::Completed);
        assert_eq!(terminal.sampled_value(0), Some(0x00));

        let next_action = Z80Action::MemoryRead(sun_z80_core::MemoryReadPins {
            transaction_id: 22,
            phase: sun_z80_core::MemoryReadPhase::T1,
            address: 0x6000,
            m1_n: true,
            mreq_n: false,
            rd_n: false,
            rfsh_n: true,
            wait_sample: false,
            data_sample: false,
            transaction_complete: false,
        });
        let next_key = restored.admit_action(next_action).unwrap();
        assert_eq!(restored.admit_action(action), Ok(key));

        let conflicting_descriptor = Z80Action::M1(M1Pins {
            transaction_id: 21,
            phase: M1Phase::T1,
            address: 0x5000,
            m1_n: false,
            mreq_n: true,
            rd_n: true,
            rfsh_n: true,
            wait_sample: false,
            opcode_sample: false,
        });
        assert_eq!(
            restored.admit_action(conflicting_descriptor),
            Err(AdapterError::InvalidInput)
        );
        assert_eq!(restored.terminal_snapshot(key), Some(terminal));
        assert_eq!(restored.pending_key(), Some(next_key));

        let mut restored_again = Z80BusAdapter::restore(restored.snapshot()).unwrap();
        assert_eq!(restored_again.admit_action(action), Ok(key));
        assert_eq!(restored_again.pending_key(), Some(next_key));
    }

    #[test]
    fn cancelled_transaction_id_and_descriptor_reuse_are_rejected() {
        let action = Z80Action::M1(M1Pins {
            transaction_id: 22,
            phase: M1Phase::T1,
            address: 0x4000,
            m1_n: false,
            mreq_n: true,
            rd_n: true,
            rfsh_n: true,
            wait_sample: false,
            opcode_sample: false,
        });
        let mut adapter = Z80BusAdapter::new(0x62, 3);
        let key = adapter.admit_action(action).unwrap();
        adapter.cancel(key).unwrap();

        assert_eq!(adapter.admit_action(action), Ok(key));
        assert_eq!(
            adapter.terminal_snapshot(key).unwrap().state(),
            sun_bus_core::TransactionState::Cancelled
        );
        let different_descriptor = Z80Action::M1(M1Pins {
            transaction_id: 22,
            phase: M1Phase::T1,
            address: 0x5000,
            m1_n: false,
            mreq_n: true,
            rd_n: true,
            rfsh_n: true,
            wait_sample: false,
            opcode_sample: false,
        });
        assert_eq!(
            adapter.admit_action(different_descriptor),
            Err(AdapterError::InvalidInput)
        );
        let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
        assert_eq!(restored.admit_action(action), Ok(key));
        assert_eq!(
            restored.terminal_snapshot(key).unwrap().state(),
            sun_bus_core::TransactionState::Cancelled
        );
        assert!(!restored.has_pending_transaction());
    }

    #[test]
    fn stale_generation_is_rejected_and_pending_snapshot_is_restorable() {
        let mut cpu = Z80::new(Z80Registers::default());
        cpu.begin_instruction().unwrap();
        let action = cpu.next_action().unwrap();
        let mut adapter = Z80BusAdapter::new(9, 3);
        let key = adapter.admit_action(action).unwrap();
        let snapshot = adapter.snapshot();
        let restored = Z80BusAdapter::restore(snapshot).unwrap();
        assert_eq!(restored.pending_key(), Some(key));

        let stale = TransactionKey {
            owner: key.owner,
            id: key.id,
            generation: key.generation + 1,
        };
        assert_eq!(
            adapter.record_wait_sample(
                stale,
                0,
                WaitSource::Fixture,
                WaitBoundary::T2Falling,
                false,
            ),
            Err(AdapterError::StaleKey)
        );
    }
    #[test]
    fn adapter_explicit_failure_recovery_resumes_only_pending_effect() {
        let action = Z80Action::MemoryWrite(sun_z80_core::MemoryWritePins {
            transaction_id: 81,
            phase: MemoryWritePhase::T3,
            address: 0xC081,
            data: 0x81,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            wr_n: false,
            rfsh_n: true,
            wait_sample: false,
            commit_boundary: true,
        });
        let mut adapter = Z80BusAdapter::new(0x81, 5);
        let key = adapter.admit_action(action).unwrap();
        assert_eq!(
            adapter.fail_transaction(key, 0x82, 0x8101),
            Err(AdapterError::Ledger(TransactionError::OwnerMismatch))
        );
        adapter.fail_transaction(key, 0x81, 0x8101).unwrap();

        assert_eq!(adapter.admit_action(action), Ok(key));
        assert!(matches!(
            adapter.commit_write(key, 0, BusBoundary::MemoryWriteWrDeassert, 0x8100, || {
                Ok::<(), ()>(())
            }),
            Err(CommitError::Transaction(TransactionError::InvalidState))
        ));
        assert_eq!(
            adapter.recover_transaction(key, 0x82),
            Err(AdapterError::Ledger(TransactionError::OwnerMismatch))
        );

        let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
        restored.recover_transaction(key, 0x81).unwrap();
        restored
            .commit_write(key, 0, BusBoundary::MemoryWriteWrDeassert, 0x8100, || {
                Ok::<(), ()>(())
            })
            .unwrap();
        restored.complete(key).unwrap();
    }

    #[test]
    fn adapter_ambiguous_effect_failure_blocks_retry_and_recovery_after_restore() {
        let action = Z80Action::MemoryWrite(sun_z80_core::MemoryWritePins {
            transaction_id: 82,
            phase: MemoryWritePhase::T3,
            address: 0xC082,
            data: 0x82,
            m1_n: true,
            mreq_n: false,
            rd_n: true,
            wr_n: false,
            rfsh_n: true,
            wait_sample: false,
            commit_boundary: true,
        });
        let mut adapter = Z80BusAdapter::new(0x82, 5);
        let key = adapter.admit_action(action).unwrap();
        let effects = Cell::new(0_u8);
        let failed =
            adapter.commit_write(key, 0, BusBoundary::MemoryWriteWrDeassert, 0x8200, || {
                effects.set(effects.get() + 1);
                Err("ambiguous device failure")
            });
        assert!(matches!(
            failed,
            Err(CommitError::Effect("ambiguous device failure"))
        ));

        let mut restored = Z80BusAdapter::restore(adapter.snapshot()).unwrap();
        assert_eq!(
            restored.recover_transaction(key, 0x82),
            Err(AdapterError::Ledger(TransactionError::AmbiguousEffect))
        );
        assert!(matches!(
            restored.commit_write(key, 0, BusBoundary::MemoryWriteWrDeassert, 0x8200, || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            }),
            Err(CommitError::Transaction(TransactionError::InvalidState))
        ));
        assert_eq!(effects.get(), 1);
    }
    fn sms1_intack_authorization(
        owner: u64,
        generation: u64,
    ) -> sun_device_contracts::InterruptAcknowledgeAuthorization {
        let selector = InterruptAcknowledgeAuthorizationSelector::new(
            ProfileIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            SoftwareDeviceModelIdentity::new("sms1-ntsc-japan", 1, 1).unwrap(),
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .unwrap(),
            IoOperationId::new("sms1.vdp.interrupt-acknowledge").unwrap(),
        );
        resolve_software_compatibility_interrupt_acknowledge_authorization(
            selector,
            IoCommitRuntimeIdentity::new(owner, generation).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn intack_requires_exact_sms1_im1_authorization_and_two_automatic_tw() {
        let owner = 0xA1;
        let generation = 9;
        let mut adapter = Z80BusAdapter::new(owner, generation);
        let action = Z80Action::InterruptAcknowledge(InterruptAcknowledgePins {
            transaction_id: 22,
            phase: InterruptAcknowledgePhase::T1,
            address: 0x8123,
            refresh_address: 0x1280,
            interrupt_mode: Z80InterruptMode::Mode1,
            m1_n: false,
            iorq_n: true,
            mreq_n: true,
            rd_n: true,
            wr_n: true,
            rfsh_n: true,
            wait_sample: false,
            vector_sample: false,
            refresh_on_completion: false,
        });
        assert_eq!(
            adapter.admit_action(action),
            Err(AdapterError::MissingInterruptAcknowledgeAuthorization)
        );

        let authorization = sms1_intack_authorization(owner, generation);
        let key = adapter
            .admit_action_with_interrupt_ack_authorization(action, Some(authorization))
            .unwrap();
        assert_eq!(
            adapter.admit_action_with_interrupt_ack_authorization(action, Some(authorization)),
            Ok(key)
        );
        assert_eq!(
            key,
            TransactionKey {
                owner,
                id: 22,
                generation
            }
        );

        adapter
            .record_wait_sample(
                key,
                0,
                WaitSource::SoftwareProfile,
                WaitBoundary::T2Falling,
                false,
            )
            .unwrap();
        adapter
            .record_wait_sample(
                key,
                1,
                WaitSource::SoftwareProfile,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        adapter
            .record_wait_sample(
                key,
                2,
                WaitSource::SoftwareProfile,
                WaitBoundary::TwFalling,
                false,
            )
            .unwrap();
        adapter.complete(key).unwrap();
        assert!(!adapter.has_pending_transaction());
    }

    #[test]
    fn sms1_im1_intack_capability_cannot_authorize_im0_or_im2() {
        let owner = 0xA2;
        let generation = 4;
        let authorization = sms1_intack_authorization(owner, generation);
        let mut adapter = Z80BusAdapter::new(owner, generation);
        let action = Z80Action::InterruptAcknowledge(InterruptAcknowledgePins {
            transaction_id: 7,
            phase: InterruptAcknowledgePhase::T1,
            address: 0x2000,
            refresh_address: 0x1201,
            interrupt_mode: Z80InterruptMode::Mode0,
            m1_n: false,
            iorq_n: true,
            mreq_n: true,
            rd_n: true,
            wr_n: true,
            rfsh_n: true,
            wait_sample: false,
            vector_sample: true,
            refresh_on_completion: false,
        });
        assert_eq!(
            adapter.admit_action_with_interrupt_ack_authorization(action, Some(authorization)),
            Err(AdapterError::InvalidInterruptAcknowledgeAuthorization)
        );
        assert!(!adapter.has_pending_transaction());
    }
}

#[cfg(test)]
mod reset_generation_tests {
    use super::{AdapterError, Z80BusAdapter};
    use sun_bus_core::BusBoundary;
    use sun_z80_core::{Z80, Z80Action, Z80Registers};

    #[test]
    fn owner_reset_cancels_pending_bus_transaction_and_fences_old_key() {
        let mut cpu = Z80::new_with_identity(Z80Registers::default(), 7, 4);
        cpu.begin_instruction().unwrap();
        let action = cpu.next_action().unwrap();
        assert!(matches!(action, Z80Action::M1(_)));

        let mut adapter = Z80BusAdapter::new(7, 4);
        let key = adapter.admit_action(action).unwrap();
        let cancelled = adapter.reset_generation_for_owner(7, 4, 5).unwrap();

        assert_eq!(cancelled, Some(key));
        let snapshot = adapter.snapshot();
        assert_eq!(snapshot.generation, 5);
        assert_eq!(snapshot.pending_key, None);
        assert_eq!(snapshot.pending, None);
        assert_eq!(snapshot.terminal, None);
        assert_eq!(adapter.complete(key), Err(AdapterError::StaleKey));
    }

    #[test]
    fn reset_generation_does_not_cancel_a_sampled_bus_transaction() {
        let mut cpu = Z80::new_with_identity(Z80Registers::default(), 7, 4);
        cpu.begin_instruction().unwrap();
        let action = cpu.next_action().unwrap();
        let mut adapter = Z80BusAdapter::new(7, 4);
        let key = adapter.admit_action(action).unwrap();
        adapter
            .sample_read(key, 0, BusBoundary::M1OpcodeT3, 0)
            .unwrap();
        let before = adapter.snapshot();

        assert!(matches!(
            adapter.reset_generation_for_owner(7, 4, 5),
            Err(AdapterError::Ledger(_))
        ));
        assert_eq!(adapter.snapshot(), before);
    }

    #[test]
    fn reset_generation_rejects_wrong_owner_without_mutation() {
        let mut adapter = Z80BusAdapter::new(7, 4);
        let before = adapter.snapshot();

        assert_eq!(
            adapter.reset_generation_for_owner(8, 4, 5),
            Err(AdapterError::InvalidInput)
        );
        assert_eq!(adapter.snapshot(), before);
    }
}
