#![forbid(unsafe_code)]

//! Coarse-grained composition of CHRONOS grants, the resumable Z80 participant,
//! and its bus transaction adapter.
//!
//! This bridge is intentionally limited to one Z80 T-state per grant. It does
//! not add a global event queue, physical phase ordering, SMS memory map, or
//! device implementation. A grant advances the exact common-time domain first;
//! its CPU continuation must then be completed exactly once before another grant.

use core::fmt;

use sun_bus_core::{
    BusBoundary, BusSample, CommitError, CommitPlan, CommitReceipt, StagedCommit, StagedSample,
    TransactionKey, WaitBoundary, WaitObservation, WaitSource,
};
use sun_chronos_coordinator::{
    AdvanceConstraints, AdvanceOutcome, AdvancePlan, LimitSource, StopReason, plan_advance,
    validate_outcome,
};
use sun_chronos_time::{
    ClockDomain, ClockDomainAdvance, ClockDomainSnapshot, ClockError, MachineTime, RationalInstant,
};
use sun_device_contracts::{
    InterruptAcknowledgeAuthorization, InterruptAcknowledgeEffectDisposition, IoReadAuthorization,
    IoReadDriveDisposition, IoReadSampleBoundary,
};
use sun_z80_bus_adapter::{AdapterError, Z80BusAdapter, Z80BusAdapterSnapshot};
use sun_z80_core::{
    InterruptAcknowledgePhase, IoCyclePhase, M1Phase, MemoryReadPhase, MemoryWritePhase, Z80,
    Z80Action, Z80Error, Z80ExecutionSnapshot, Z80InternalTStateBatch, Z80ResetPolicy, Z80Snapshot,
    Z80TStateInput,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeError {
    Clock(ClockError),
    Plan,
    Outcome,
    Z80(Z80Error),
    Adapter(AdapterError),
    InstructionBoundaryPending,
    GrantAlreadyPending,
    StaleGrant,
    NonIntegralEdge {
        whole: MachineTime,
        numerator: u64,
        denominator: u64,
    },
    UnexpectedCycleCount {
        expected: u128,
        actual: u128,
    },
    GrantIdExhausted,
    Faulted,
    IdentityMismatch,
    UnexpectedIoWriteCommitPlan,
    InvalidIoWriteCommitPlan,
    UnexpectedIoReadAuthorization,
    InvalidIoReadAuthorization,
    InvalidInterruptAcknowledgeAuthorization,
    SnapshotIncompatible,
    ResetBlockedPendingEndpoint,
    ResetGenerationExhausted,
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for BridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TStateGrant {
    id: u64,
    current: MachineTime,
    at: MachineTime,
    action: Z80Action,
    key: Option<TransactionKey>,
}

impl TStateGrant {
    pub const fn id(self) -> u64 {
        self.id
    }
    pub const fn at(self) -> MachineTime {
        self.at
    }
    pub const fn action(self) -> Z80Action {
        self.action
    }
    pub const fn transaction_key(self) -> Option<TransactionKey> {
        self.key
    }
}

/// A read-only preview of a consecutive CPU-local internal T-state run.
///
/// It couples a staged Z80 continuation to the exact CHRONOS clock preview.
/// The token is transient and must be committed synchronously by the same bridge;
/// it is not an additional pending grant or snapshot state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternalTStateBatchPlan {
    cpu_batch: Z80InternalTStateBatch,
    clock_advance: ClockDomainAdvance,
    advance_plan: AdvancePlan,
    start: MachineTime,
    end: MachineTime,
}

impl InternalTStateBatchPlan {
    pub const fn tstates(self) -> u8 {
        self.cpu_batch.tstates()
    }

    pub const fn start_time(self) -> MachineTime {
        self.start
    }

    pub const fn end_time(self) -> MachineTime {
        self.end
    }
}

/// Result of an owner-authorized CPU RESET transition.
///
/// The common clock is preserved. Any cancellable adapter transaction and
/// outstanding grant are fenced by advancing the CPU/adapter generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80BridgeResetReceipt {
    pub owner: u64,
    pub old_generation: u64,
    pub new_generation: u64,
    pub reset_at: MachineTime,
    pub cancelled_transaction_key: Option<TransactionKey>,
    pub cancelled_grant_id: Option<u64>,
    pub reset_hold_tstates: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantDecision {
    Granted(TStateGrant),
    StoppedAtHorizon {
        at: MachineTime,
    },
    /// A non-horizon constraint stopped progress before the next CPU edge.
    /// The plan retains every constraint tied at the selected boundary.
    StoppedAtBoundary {
        at: MachineTime,
        plan: AdvancePlan,
    },
    /// The common-time coordinate of the next CPU edge was reached, but an
    /// obligation tied at that endpoint must be resolved before the CPU T-state
    /// is granted. The same edge is retained for a later release call.
    StoppedAtEndpoint {
        at: MachineTime,
        plan: AdvancePlan,
    },
    /// An I/O write cannot start because its device owner has not supplied a
    /// supported commit boundary. No virtual time or CPU state was advanced.
    BlockedIoWriteBoundary {
        port_address: u16,
    },
    /// An I/O read lacks an exact operation-local capability; no planning or
    /// clock preview/commit has occurred.
    BlockedIoReadAuthorization {
        port_address: u16,
    },
    /// INTACK has no matching per-profile/device operation capability; no time advanced.
    BlockedInterruptAcknowledgeAuthorization {
        transaction_id: u64,
    },
    /// INTACK cycle completed, but IM0/IM1/IM2 service is a later audited stage.
    BlockedInterruptServicePending {
        transaction_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingEndpoint {
    at: MachineTime,
    action: Z80Action,
    io_write_commit_plan: Option<CommitPlan>,
    io_read_authorization: Option<IoReadAuthorization>,
    interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
}

const Z80_CHRONOS_BRIDGE_SNAPSHOT_VERSION: u16 = 2;

/// Opaque, versioned snapshot of the CPU/adapter/clock bridge cut. Version 2
/// carries the CPU's resumable three-T-state RESET hold snapshot.
///
/// This captures the bridge-owned participants only. It is not a complete SMS
/// machine snapshot: external memory, mapper, VDP, PSG, device event sources,
/// and any owner-level replay log/cursor must be captured by their coordinator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Z80ChronosBridgeSnapshot {
    version: u16,
    clock: ClockDomainSnapshot,
    cpu: Z80Snapshot,
    adapter: Z80BusAdapterSnapshot,
    next_grant_id: u64,
    pending_grant: Option<TStateGrant>,
    pending_plan: Option<AdvancePlan>,
    pending_endpoint: Option<PendingEndpoint>,
    identity_validated: bool,
    faulted: bool,
}

impl Z80ChronosBridgeSnapshot {
    pub const fn version(self) -> u16 {
        self.version
    }

    pub const fn current_time(self) -> MachineTime {
        self.clock.time
    }

    pub const fn clock(self) -> ClockDomainSnapshot {
        self.clock
    }

    pub const fn cpu(self) -> Z80Snapshot {
        self.cpu
    }

    pub const fn adapter(self) -> Z80BusAdapterSnapshot {
        self.adapter
    }

    pub const fn has_pending_grant(self) -> bool {
        self.pending_grant.is_some()
    }

    pub const fn has_pending_endpoint(self) -> bool {
        self.pending_endpoint.is_some()
    }

    pub const fn is_faulted(self) -> bool {
        self.faulted
    }
}

/// Owns the common-time clock, CPU continuation and the single pending bus
/// transaction adapter for the current Z80 M-cycle.
#[derive(Debug)]
pub struct Z80ChronosBridge {
    clock: ClockDomain,
    cpu: Z80,
    adapter: Z80BusAdapter,
    next_grant_id: u64,
    pending_grant: Option<TStateGrant>,
    pending_plan: Option<AdvancePlan>,
    pending_endpoint: Option<PendingEndpoint>,
    identity_validated: bool,
    faulted: bool,
}

impl Z80ChronosBridge {
    pub const fn new(clock: ClockDomain, cpu: Z80, adapter: Z80BusAdapter) -> Self {
        Self {
            clock,
            cpu,
            adapter,
            next_grant_id: 0,
            pending_grant: None,
            pending_plan: None,
            pending_endpoint: None,
            identity_validated: false,
            faulted: false,
        }
    }

    pub const fn current_time(&self) -> MachineTime {
        self.clock.current_time()
    }
    pub const fn clock(&self) -> &ClockDomain {
        &self.clock
    }

    /// Assert CPU RESET at the current common-time boundary.
    ///
    /// Pending endpoints are fail-closed because their device authorization may
    /// already be at an irreversible commit boundary. Pending grants and adapter
    /// transactions are invalidated only when the bus ledger permits cancellation.
    /// CHRONOS time and the grant sequence remain monotonic; the CPU then emits
    /// three reset-hold T-states without external bus transactions.
    pub fn reset_cpu(
        &mut self,
        policy: Z80ResetPolicy,
    ) -> Result<Z80BridgeResetReceipt, BridgeError> {
        self.ensure_operational()?;
        if self.pending_endpoint.is_some() {
            return Err(BridgeError::ResetBlockedPendingEndpoint);
        }
        if self.pending_grant.is_some() != self.pending_plan.is_some() {
            return Err(BridgeError::Outcome);
        }

        let cpu_snapshot = self.cpu.snapshot();
        let old_generation = cpu_snapshot.generation;
        let new_generation = old_generation
            .checked_add(1)
            .ok_or(BridgeError::ResetGenerationExhausted)?;
        let mut staged_adapter = self.adapter;
        let cancelled_transaction_key = staged_adapter
            .reset_generation_for_owner(cpu_snapshot.owner, old_generation, new_generation)
            .map_err(BridgeError::Adapter)?;
        let mut staged_cpu = self.cpu;
        staged_cpu
            .begin_reset(new_generation, policy)
            .map_err(BridgeError::Z80)?;

        let cancelled_grant_id = self.pending_grant.map(TStateGrant::id);
        let reset_at = self.clock.current_time();
        self.cpu = staged_cpu;
        self.adapter = staged_adapter;
        self.pending_grant = None;
        self.pending_plan = None;
        self.identity_validated = true;

        Ok(Z80BridgeResetReceipt {
            owner: cpu_snapshot.owner,
            old_generation,
            new_generation,
            reset_at,
            cancelled_transaction_key,
            cancelled_grant_id,
            reset_hold_tstates: 3,
        })
    }

    /// Preview how many local Z80 clock edges the next grant would consume.
    ///
    /// This is a read-only timing query for device preflight. It mirrors the
    /// bridge's exact edge/constraint calculation without committing CHRONOS
    /// time, admitting a bus transaction, or consuming a CPU continuation.
    /// The subsequent grant repeats all validation against the live state.
    ///
    /// A pending endpoint already consumed its shared clock edge, so releasing
    /// that endpoint later returns zero additional local cycles.
    pub fn preview_next_tstate_clock_cycles(
        &self,
        constraints: AdvanceConstraints,
    ) -> Result<u128, BridgeError> {
        self.validate_operational()?;
        if self.pending_grant.is_some() || self.pending_plan.is_some() {
            return Err(BridgeError::GrantAlreadyPending);
        }

        if let Some(pending) = self.pending_endpoint {
            let current = self.clock.current_time();
            let action = self.cpu.next_action().map_err(BridgeError::Z80)?;
            if current != pending.at || action != pending.action {
                return Err(BridgeError::StaleGrant);
            }
            // Match the pending-endpoint grant path, including validation of
            // every constraint against the already-reached coordinate.
            plan_advance(current, current, constraints).map_err(|_| BridgeError::Plan)?;
            return Ok(0);
        }

        // The SMS machine may call this before begin_instruction() to preflight
        // the first edge of a fresh instruction. The clock edge is independent
        // of the CPU action; grant_next_tstate performs the action validation.
        let edge = self.clock.edge_time_after(1).map_err(BridgeError::Clock)?;
        let target = exact_machine_time(edge)?;
        let current = self.clock.current_time();
        let plan = plan_advance(current, target, constraints).map_err(|_| BridgeError::Plan)?;
        let preview_target = if plan.limit() < target {
            plan.limit()
        } else {
            target
        };
        let preview = self
            .clock
            .preview_advance_to(preview_target)
            .map_err(BridgeError::Clock)?;
        let expected = if plan.limit() < target { 0 } else { 1 };
        if preview.elapsed_cycles() != expected {
            return Err(BridgeError::UnexpectedCycleCount {
                expected,
                actual: preview.elapsed_cycles(),
            });
        }
        Ok(preview.elapsed_cycles())
    }
    /// Return an exact future CPU edge in common machine time without
    /// advancing the clock. This is used to timestamp batched PSG captures.
    pub fn edge_time_after_tstates(&self, index: u128) -> Result<MachineTime, BridgeError> {
        self.validate_operational()?;
        let edge = self
            .clock
            .edge_time_after(index)
            .map_err(BridgeError::Clock)?;
        exact_machine_time(edge)
    }

    /// Preview a maximal safe prefix of consecutive CPU-local internal T-states.
    ///
    /// Batching is unavailable while any bus transaction/grant/endpoint is
    /// pending. The selected endpoint must be strictly free of autonomous,
    /// external and causal obligations; a safe-horizon tie is permitted because
    /// no device effect or bus operation occurs inside the internal span.
    pub fn preview_internal_tstate_batch(
        &self,
        max_tstates: u8,
        constraints: AdvanceConstraints,
    ) -> Result<Option<InternalTStateBatchPlan>, BridgeError> {
        self.validate_operational()?;
        if max_tstates == 0
            || self.pending_grant.is_some()
            || self.pending_plan.is_some()
            || self.pending_endpoint.is_some()
            || self.adapter.has_pending_transaction()
        {
            return Ok(None);
        }

        let Some(candidate_batch) = self
            .cpu
            .preview_internal_tstate_batch(max_tstates)
            .map_err(BridgeError::Z80)?
        else {
            return Ok(None);
        };
        let available = candidate_batch.tstates();

        let current = self.clock.current_time();
        for tstates in (1..=available).rev() {
            let edge = self
                .clock
                .edge_time_after(u128::from(tstates))
                .map_err(BridgeError::Clock)?;
            let target = exact_machine_time(edge)?;
            let plan = plan_advance(current, target, constraints).map_err(|_| BridgeError::Plan)?;
            if plan.limit() != target || has_endpoint_obligation(plan) {
                continue;
            }

            let cpu_batch = if tstates == available {
                candidate_batch
            } else {
                self.cpu
                    .preview_internal_tstate_batch(tstates)
                    .map_err(BridgeError::Z80)?
                    .filter(|batch| batch.tstates() == tstates)
                    .ok_or(BridgeError::Outcome)?
            };
            let clock_advance = self
                .clock
                .preview_advance_to(target)
                .map_err(BridgeError::Clock)?;
            let expected = u128::from(tstates);
            if clock_advance.elapsed_cycles() != expected {
                return Err(BridgeError::UnexpectedCycleCount {
                    expected,
                    actual: clock_advance.elapsed_cycles(),
                });
            }
            validate_outcome(current, plan, AdvanceOutcome::Reached { at: target })
                .map_err(|_| BridgeError::Outcome)?;
            return Ok(Some(InternalTStateBatchPlan {
                cpu_batch,
                clock_advance,
                advance_plan: plan,
                start: current,
                end: target,
            }));
        }
        Ok(None)
    }

    /// Commit the exact CPU/CHRONOS interval previously returned by
    /// `preview_internal_tstate_batch`. No bus transaction is admitted and no
    /// device effect is replayed. A stale preview is rejected before mutation.
    pub fn commit_internal_tstate_batch(
        &mut self,
        batch: InternalTStateBatchPlan,
    ) -> Result<(), BridgeError> {
        self.ensure_operational()?;
        if self.pending_grant.is_some()
            || self.pending_plan.is_some()
            || self.pending_endpoint.is_some()
            || self.adapter.has_pending_transaction()
        {
            return Err(BridgeError::GrantAlreadyPending);
        }

        let expected = u128::from(batch.tstates());
        if self.clock.current_time() != batch.start
            || batch.end != batch.advance_plan.limit()
            || batch.end != batch.advance_plan.requested_target()
            || has_endpoint_obligation(batch.advance_plan)
            || !batch.cpu_batch.source_matches(&self.cpu)
        {
            return Err(BridgeError::StaleGrant);
        }
        validate_outcome(
            batch.start,
            batch.advance_plan,
            AdvanceOutcome::Reached { at: batch.end },
        )
        .map_err(|_| BridgeError::Outcome)?;

        let elapsed = self
            .clock
            .commit_advance(batch.clock_advance)
            .map_err(BridgeError::Clock)?;
        if elapsed != expected {
            self.faulted = true;
            return Err(BridgeError::UnexpectedCycleCount {
                expected,
                actual: elapsed,
            });
        }
        match self.cpu.commit_internal_tstate_batch(batch.cpu_batch) {
            Ok(committed) if u128::from(committed) == expected => Ok(()),
            Ok(committed) => {
                self.faulted = true;
                Err(BridgeError::UnexpectedCycleCount {
                    expected,
                    actual: u128::from(committed),
                })
            }
            Err(error) => {
                self.faulted = true;
                Err(BridgeError::Z80(error))
            }
        }
    }

    pub const fn cpu(&self) -> &Z80 {
        &self.cpu
    }

    /// Publish externally owned INT/NMI input levels without advancing CHRONOS.
    ///
    /// Device owners must call this only after their causal event has been
    /// selected and committed on the common timeline.
    pub fn set_interrupt_lines(&mut self, int_active: bool, nmi_active: bool) {
        self.cpu.set_interrupt_lines(int_active, nmi_active);
    }

    pub const fn adapter(&self) -> &Z80BusAdapter {
        &self.adapter
    }
    pub const fn is_faulted(&self) -> bool {
        self.faulted
    }

    /// Capture the bridge-owned clock, CPU, adapter and every in-flight grant/
    /// endpoint at one synchronous cut. External device state and replay cursors
    /// remain the responsibility of the machine owner.
    pub fn snapshot(&self) -> Z80ChronosBridgeSnapshot {
        Z80ChronosBridgeSnapshot {
            version: Z80_CHRONOS_BRIDGE_SNAPSHOT_VERSION,
            clock: self.clock.snapshot(),
            cpu: self.cpu.snapshot(),
            adapter: self.adapter.snapshot(),
            next_grant_id: self.next_grant_id,
            pending_grant: self.pending_grant,
            pending_plan: self.pending_plan,
            pending_endpoint: self.pending_endpoint,
            identity_validated: self.identity_validated,
            faulted: self.faulted,
        }
    }

    /// Restore a bridge snapshot only after every participant and cross-ledger
    /// invariant has been validated. The active bridge is never mutated.
    pub fn restore(snapshot: Z80ChronosBridgeSnapshot) -> Result<Self, BridgeError> {
        if snapshot.version != Z80_CHRONOS_BRIDGE_SNAPSHOT_VERSION
            || snapshot.pending_grant.is_some() != snapshot.pending_plan.is_some()
            || (snapshot.pending_endpoint.is_some()
                && (snapshot.pending_grant.is_some() || snapshot.pending_plan.is_some()))
        {
            return Err(BridgeError::SnapshotIncompatible);
        }

        let clock =
            ClockDomain::restore(snapshot.clock).map_err(|_| BridgeError::SnapshotIncompatible)?;
        let cpu = Z80::restore(snapshot.cpu).map_err(|_| BridgeError::SnapshotIncompatible)?;
        let adapter = Z80BusAdapter::restore(snapshot.adapter)
            .map_err(|_| BridgeError::SnapshotIncompatible)?;
        let cpu_state = cpu.snapshot();
        let adapter_state = adapter.snapshot();

        if cpu_state.owner != adapter_state.owner
            || cpu_state.generation != adapter_state.generation
        {
            return Err(BridgeError::SnapshotIncompatible);
        }

        let action = match cpu_state.execution {
            Z80ExecutionSnapshot::Ready => None,
            _ => Some(
                cpu.next_action()
                    .map_err(|_| BridgeError::SnapshotIncompatible)?,
            ),
        };
        if let (Some(grant), Some(plan)) = (snapshot.pending_grant, snapshot.pending_plan) {
            let action = action.ok_or(BridgeError::SnapshotIncompatible)?;
            if grant.at != clock.current_time()
                || grant.current.ticks() > grant.at.ticks()
                || grant.id.checked_add(1) != Some(snapshot.next_grant_id)
                || plan.limit().ticks() < grant.at.ticks()
                || plan.requested_target().ticks() < grant.at.ticks()
                || grant.action != action
                || grant.key != adapter_state.pending_key
            {
                return Err(BridgeError::SnapshotIncompatible);
            }
        }

        if let Some(endpoint) = snapshot.pending_endpoint {
            let action = action.ok_or(BridgeError::SnapshotIncompatible)?;
            if endpoint.at != clock.current_time() || endpoint.action != action {
                return Err(BridgeError::SnapshotIncompatible);
            }
        }

        match adapter_state.pending_key {
            Some(key) => {
                let action = action.ok_or(BridgeError::SnapshotIncompatible)?;
                if key.owner != cpu_state.owner
                    || key.generation != cpu_state.generation
                    || action_transaction_id(action) != Some(key.id)
                    || action_bus_operation(action) != adapter_state.pending_operation
                {
                    return Err(BridgeError::SnapshotIncompatible);
                }
            }
            None => {
                if snapshot
                    .pending_grant
                    .is_some_and(|grant| grant.key.is_some())
                    || action.is_some_and(|action| {
                        action_transaction_id(action).is_some() && !action_is_first_tstate(action)
                    })
                {
                    return Err(BridgeError::SnapshotIncompatible);
                }
            }
        }

        Ok(Self {
            clock,
            cpu,
            adapter,
            next_grant_id: snapshot.next_grant_id,
            pending_grant: snapshot.pending_grant,
            pending_plan: snapshot.pending_plan,
            pending_endpoint: snapshot.pending_endpoint,
            identity_validated: snapshot.identity_validated,
            faulted: snapshot.faulted,
        })
    }

    pub fn begin_instruction(&mut self) -> Result<u64, BridgeError> {
        self.ensure_operational()?;
        if self.pending_grant.is_some()
            || self.pending_plan.is_some()
            || self.pending_endpoint.is_some()
        {
            return Err(BridgeError::GrantAlreadyPending);
        }
        self.cpu.begin_instruction().map_err(BridgeError::Z80)
    }

    /// Backwards-compatible safe-horizon-only grant entry point.
    pub fn grant_next_tstate(
        &mut self,
        safe_horizon: MachineTime,
    ) -> Result<GrantDecision, BridgeError> {
        self.grant_next_tstate_with_constraints(AdvanceConstraints::new(safe_horizon))
    }

    /// Grant exactly one local T-state under the complete common-time constraints.
    ///
    /// Constraints must already be converted to the active profile's common
    /// timeline. If an obligation ties the next CPU edge, the clock coordinate
    /// advances to that edge but the CPU continuation is not consumed. A later
    /// call releases that same edge after the endpoint obligation disappears;
    /// it does not advance the clock a second time.
    pub fn grant_next_tstate_with_constraints(
        &mut self,
        constraints: AdvanceConstraints,
    ) -> Result<GrantDecision, BridgeError> {
        self.grant_next_tstate_with_io_write_commit_plan(constraints, None)
    }

    /// Grant one T-state, optionally supplying the opaque I/O-write
    /// authorization for an IoWrite T1 action. Without a supported token, the
    /// bridge returns BlockedIoWriteBoundary before advancing virtual time.
    ///
    /// The accepted boundary is operation-local completion at the CPU/bridge
    /// rendezvous. It is not a physical T3 or WR edge; sub-T-state device edges
    /// remain unsupported and must not be approximated.
    pub fn grant_next_tstate_with_io_write_commit_plan(
        &mut self,
        constraints: AdvanceConstraints,
        io_write_commit_plan: Option<CommitPlan>,
    ) -> Result<GrantDecision, BridgeError> {
        self.grant_next_tstate_with_io_authorizations(constraints, io_write_commit_plan, None)
    }

    pub fn grant_next_tstate_with_io_read_authorization(
        &mut self,
        constraints: AdvanceConstraints,
        io_read_authorization: Option<IoReadAuthorization>,
    ) -> Result<GrantDecision, BridgeError> {
        self.grant_next_tstate_with_io_authorizations(constraints, None, io_read_authorization)
    }

    pub fn grant_next_tstate_with_io_authorizations(
        &mut self,
        constraints: AdvanceConstraints,
        io_write_commit_plan: Option<CommitPlan>,
        io_read_authorization: Option<IoReadAuthorization>,
    ) -> Result<GrantDecision, BridgeError> {
        self.grant_next_tstate_with_device_authorizations(
            constraints,
            io_write_commit_plan,
            io_read_authorization,
            None,
        )
    }

    pub fn grant_next_tstate_with_device_authorizations(
        &mut self,
        constraints: AdvanceConstraints,
        io_write_commit_plan: Option<CommitPlan>,
        io_read_authorization: Option<IoReadAuthorization>,
        interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
    ) -> Result<GrantDecision, BridgeError> {
        match self.grant_next_tstate_with_device_authorizations_and_preflight(
            constraints,
            io_write_commit_plan,
            io_read_authorization,
            interrupt_ack_authorization,
            |_| Ok::<(), core::convert::Infallible>(()),
        )? {
            Ok(decision) => Ok(decision),
            Err(never) => match never {},
        }
    }

    /// Single-pass variant of `grant_next_tstate_with_device_authorizations`.
    ///
    /// Runs `preflight(elapsed_cycles)` once after planning and previewing the
    /// exact local clock edge, strictly before committing virtual time or
    /// admitting a bus transaction. If `preflight` returns `Err`, no time, CPU
    /// or adapter state is mutated.
    #[inline]
    pub fn grant_next_tstate_with_device_authorizations_and_preflight<E, F>(
        &mut self,
        constraints: AdvanceConstraints,
        io_write_commit_plan: Option<CommitPlan>,
        io_read_authorization: Option<IoReadAuthorization>,
        interrupt_ack_authorization: Option<InterruptAcknowledgeAuthorization>,
        preflight: F,
    ) -> Result<Result<GrantDecision, E>, BridgeError>
    where
        F: FnOnce(u128) -> Result<(), E>,
    {
        self.ensure_operational()?;
        if self.pending_grant.is_some() || self.pending_plan.is_some() {
            return Err(BridgeError::GrantAlreadyPending);
        }

        // An endpoint may already have been reached while its CPU T-state was
        // withheld. Re-plan at the current coordinate; retain the edge and the
        // I/O-write commit plan until all obligations tied there are resolved.
        if let Some(pending) = self.pending_endpoint {
            let current = self.clock.current_time();
            if current != pending.at {
                self.faulted = true;
                return Err(BridgeError::Outcome);
            }
            let action = self.cpu.next_action().map_err(BridgeError::Z80)?;
            if action != pending.action {
                self.faulted = true;
                return Err(BridgeError::StaleGrant);
            }
            let effective_io_plan = match (pending.io_write_commit_plan, io_write_commit_plan) {
                (Some(stored), Some(provided)) if stored != provided => {
                    return Err(BridgeError::InvalidIoWriteCommitPlan);
                }
                (Some(stored), _) => Some(stored),
                (None, provided) => provided,
            };
            let effective_read_authorization =
                match (pending.io_read_authorization, io_read_authorization) {
                    (Some(stored), Some(provided)) if stored != provided => {
                        return Err(BridgeError::InvalidIoReadAuthorization);
                    }
                    (Some(stored), _) => Some(stored),
                    (None, provided) => provided,
                };
            let effective_interrupt_ack_authorization = match (
                pending.interrupt_ack_authorization,
                interrupt_ack_authorization,
            ) {
                (Some(stored), Some(provided)) if stored != provided => {
                    return Err(BridgeError::InvalidInterruptAcknowledgeAuthorization);
                }
                (Some(stored), _) => Some(stored),
                (None, provided) => provided,
            };
            let (adapter_owner, adapter_generation) = self.adapter.identity();
            if let Some(port_address) = blocked_io_write_boundary(
                action,
                effective_io_plan,
                adapter_owner,
                adapter_generation,
            )? {
                return Ok(Ok(GrantDecision::BlockedIoWriteBoundary { port_address }));
            }
            if let Some(port_address) = blocked_io_read_authorization(
                action,
                effective_read_authorization,
                adapter_owner,
                adapter_generation,
            )? {
                return Ok(Ok(GrantDecision::BlockedIoReadAuthorization {
                    port_address,
                }));
            }
            if blocked_interrupt_ack_authorization(
                action,
                effective_interrupt_ack_authorization,
                adapter_owner,
                adapter_generation,
            )? {
                return Ok(Ok(
                    GrantDecision::BlockedInterruptAcknowledgeAuthorization {
                        transaction_id: interrupt_ack_transaction_id(action).unwrap_or_default(),
                    },
                ));
            }

            let plan =
                plan_advance(current, current, constraints).map_err(|_| BridgeError::Plan)?;
            if let Err(err) = preflight(0) {
                return Ok(Err(err));
            }
            if has_endpoint_obligation(plan) {
                let reason = stop_reason_for_plan(plan).ok_or(BridgeError::Outcome)?;
                if validate_outcome(
                    current,
                    plan,
                    AdvanceOutcome::StoppedAt {
                        at: current,
                        reason,
                    },
                )
                .is_err()
                {
                    self.faulted = true;
                    return Err(BridgeError::Outcome);
                }
                return Ok(Ok(GrantDecision::StoppedAtEndpoint { at: current, plan }));
            }

            let id = self.next_grant_id;
            let next_grant_id = id.checked_add(1).ok_or(BridgeError::GrantIdExhausted)?;
            let key = if matches!(
                action,
                Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. }
            ) {
                None
            } else {
                match self.adapter.admit_action_with_device_authorizations(
                    action,
                    effective_io_plan,
                    effective_read_authorization,
                    effective_interrupt_ack_authorization,
                ) {
                    Ok(key) => Some(key),
                    Err(error) => {
                        self.faulted = true;
                        return Err(BridgeError::Adapter(error));
                    }
                }
            };
            let grant = TStateGrant {
                id,
                current,
                at: current,
                action,
                key,
            };
            self.next_grant_id = next_grant_id;
            self.pending_endpoint = None;
            self.pending_plan = Some(plan);
            self.pending_grant = Some(grant);
            return Ok(Ok(GrantDecision::Granted(grant)));
        }

        let action = self.cpu.next_action().map_err(BridgeError::Z80)?;
        if matches!(action, Z80Action::InstructionBoundary { .. }) {
            return Err(BridgeError::InstructionBoundaryPending);
        }
        if let Z80Action::InterruptAcknowledgeComplete { transaction_id, .. } = action {
            return Ok(Ok(GrantDecision::BlockedInterruptServicePending {
                transaction_id,
            }));
        }
        if io_write_commit_plan.is_some()
            || io_read_authorization.is_some()
            || interrupt_ack_authorization.is_some()
            || matches!(
                action,
                Z80Action::IoWrite(_) | Z80Action::IoRead(_) | Z80Action::InterruptAcknowledge(_)
            )
        {
            let (adapter_owner, adapter_generation) = self.adapter.identity();
            if let Some(port_address) = blocked_io_write_boundary(
                action,
                io_write_commit_plan,
                adapter_owner,
                adapter_generation,
            )? {
                return Ok(Ok(GrantDecision::BlockedIoWriteBoundary { port_address }));
            }
            if let Some(port_address) = blocked_io_read_authorization(
                action,
                io_read_authorization,
                adapter_owner,
                adapter_generation,
            )? {
                return Ok(Ok(GrantDecision::BlockedIoReadAuthorization {
                    port_address,
                }));
            }
            if blocked_interrupt_ack_authorization(
                action,
                interrupt_ack_authorization,
                adapter_owner,
                adapter_generation,
            )? {
                return Ok(Ok(
                    GrantDecision::BlockedInterruptAcknowledgeAuthorization {
                        transaction_id: interrupt_ack_transaction_id(action).unwrap_or_default(),
                    },
                ));
            }
        }

        let edge = self.clock.edge_time_after(1).map_err(BridgeError::Clock)?;
        let target = exact_machine_time(edge)?;
        let current = self.clock.current_time();
        let plan = plan_advance(current, target, constraints).map_err(|_| BridgeError::Plan)?;

        if plan.limit() < target {
            let preview = self
                .clock
                .preview_advance_to(plan.limit())
                .map_err(BridgeError::Clock)?;
            let cycles = preview.elapsed_cycles();
            if cycles != 0 {
                return Err(BridgeError::UnexpectedCycleCount {
                    expected: 0,
                    actual: cycles,
                });
            }
            if let Err(err) = preflight(0) {
                return Ok(Err(err));
            }
            self.clock
                .commit_advance(preview)
                .map_err(BridgeError::Clock)?;
            let reason = stop_reason_for_plan(plan).ok_or(BridgeError::Outcome)?;
            if validate_outcome(
                current,
                plan,
                AdvanceOutcome::StoppedAt {
                    at: plan.limit(),
                    reason,
                },
            )
            .is_err()
            {
                self.faulted = true;
                return Err(BridgeError::Outcome);
            }
            if plan.limiting_sources().contains(LimitSource::SafeHorizon)
                && !has_endpoint_obligation(plan)
                && !plan
                    .limiting_sources()
                    .contains(LimitSource::RequestedTarget)
            {
                return Ok(Ok(GrantDecision::StoppedAtHorizon { at: plan.limit() }));
            }
            return Ok(Ok(GrantDecision::StoppedAtBoundary {
                at: plan.limit(),
                plan,
            }));
        }

        if has_endpoint_obligation(plan) {
            let preview = self
                .clock
                .preview_advance_to(target)
                .map_err(BridgeError::Clock)?;
            let cycles = preview.elapsed_cycles();
            if cycles != 1 {
                return Err(BridgeError::UnexpectedCycleCount {
                    expected: 1,
                    actual: cycles,
                });
            }
            if let Err(err) = preflight(1) {
                return Ok(Err(err));
            }
            self.clock
                .commit_advance(preview)
                .map_err(BridgeError::Clock)?;
            let reason = stop_reason_for_plan(plan).ok_or(BridgeError::Outcome)?;
            if validate_outcome(
                current,
                plan,
                AdvanceOutcome::StoppedAt { at: target, reason },
            )
            .is_err()
            {
                self.faulted = true;
                return Err(BridgeError::Outcome);
            }
            self.pending_endpoint = Some(PendingEndpoint {
                at: target,
                action,
                io_write_commit_plan,
                io_read_authorization,
                interrupt_ack_authorization,
            });
            return Ok(Ok(GrantDecision::StoppedAtEndpoint { at: target, plan }));
        }

        let id = self.next_grant_id;
        let next_grant_id = id.checked_add(1).ok_or(BridgeError::GrantIdExhausted)?;
        if self.clock.total_cycles() == u128::MAX {
            return Err(BridgeError::Clock(ClockError::ArithmeticOverflow));
        }
        if let Err(err) = preflight(1) {
            return Ok(Err(err));
        }
        let cycles = self.clock.advance_to(target).map_err(BridgeError::Clock)?;
        if cycles != 1 {
            self.faulted = true;
            return Err(BridgeError::UnexpectedCycleCount {
                expected: 1,
                actual: cycles,
            });
        }
        self.next_grant_id = next_grant_id;
        let key = if matches!(
            action,
            Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. }
        ) {
            None
        } else {
            match self.adapter.admit_action_with_device_authorizations(
                action,
                io_write_commit_plan,
                io_read_authorization,
                interrupt_ack_authorization,
            ) {
                Ok(key) => Some(key),
                Err(error) => {
                    self.faulted = true;
                    return Err(BridgeError::Adapter(error));
                }
            }
        };
        let grant = TStateGrant {
            id,
            current,
            at: target,
            action,
            key,
        };
        self.pending_plan = Some(plan);
        self.pending_grant = Some(grant);
        Ok(Ok(GrantDecision::Granted(grant)))
    }

    /// Record WAIT at the falling edge identified by the current Z80 action.
    #[inline]
    pub fn record_wait_sample(
        &mut self,
        grant: TStateGrant,
        sample_id: u32,
        source: WaitSource,
        asserted: bool,
    ) -> Result<WaitObservation, BridgeError> {
        self.validate_grant(grant)?;
        let key = grant.key.ok_or(BridgeError::StaleGrant)?;
        let boundary = match grant.action {
            Z80Action::M1(pins) => match pins.phase {
                M1Phase::T2 => WaitBoundary::T2Falling,
                M1Phase::Wait => WaitBoundary::TwFalling,
                _ => {
                    self.faulted = true;
                    return Err(BridgeError::StaleGrant);
                }
            },
            Z80Action::MemoryRead(pins) => match pins.phase {
                MemoryReadPhase::T2 => WaitBoundary::T2Falling,
                MemoryReadPhase::Wait => WaitBoundary::TwFalling,
                _ => {
                    self.faulted = true;
                    return Err(BridgeError::StaleGrant);
                }
            },
            Z80Action::MemoryWrite(pins) => match pins.phase {
                MemoryWritePhase::T2 => WaitBoundary::T2Falling,
                MemoryWritePhase::Wait => WaitBoundary::TwFalling,
                _ => {
                    self.faulted = true;
                    return Err(BridgeError::StaleGrant);
                }
            },
            Z80Action::IoRead(pins) => match pins.phase {
                IoCyclePhase::T2 => WaitBoundary::T2Falling,
                IoCyclePhase::TwAutomatic | IoCyclePhase::TwExternal => WaitBoundary::TwFalling,
                _ => {
                    self.faulted = true;
                    return Err(BridgeError::StaleGrant);
                }
            },
            Z80Action::IoWrite(pins) => match pins.phase {
                IoCyclePhase::T2 => WaitBoundary::T2Falling,
                IoCyclePhase::TwAutomatic | IoCyclePhase::TwExternal => WaitBoundary::TwFalling,
                _ => {
                    self.faulted = true;
                    return Err(BridgeError::StaleGrant);
                }
            },
            Z80Action::InterruptAcknowledge(pins) => match pins.phase {
                InterruptAcknowledgePhase::T2 => WaitBoundary::T2Falling,
                InterruptAcknowledgePhase::Tw1
                | InterruptAcknowledgePhase::Tw2
                | InterruptAcknowledgePhase::TwExternal => WaitBoundary::TwFalling,
                _ => {
                    self.faulted = true;
                    return Err(BridgeError::StaleGrant);
                }
            },
            Z80Action::InterruptAcknowledgeComplete { .. }
            | Z80Action::InternalTState { .. }
            | Z80Action::NmiInternalTState { .. }
            | Z80Action::InstructionBoundary { .. } => {
                self.faulted = true;
                return Err(BridgeError::StaleGrant);
            }
        };
        if matches!(
            grant.action,
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::TwAutomatic
        ) || matches!(
            grant.action,
            Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::TwAutomatic
        ) {
            self.adapter.record_automatic_tw(key, 0).map_err(|error| {
                self.faulted = true;
                BridgeError::Adapter(error)
            })?;
        }
        self.adapter
            .record_wait_sample(key, sample_id, source, boundary, asserted)
            .map_err(|error| {
                self.faulted = true;
                BridgeError::Adapter(error)
            })
    }

    /// Capture a byte at the sample boundary declared by the current action.
    #[inline]
    pub fn sample_read(&mut self, grant: TStateGrant, value: u8) -> Result<BusSample, BridgeError> {
        self.validate_grant(grant)?;
        let key = grant.key.ok_or(BridgeError::StaleGrant)?;
        let boundary = match grant.action {
            Z80Action::M1(pins) if pins.phase == M1Phase::T3 && pins.opcode_sample => {
                BusBoundary::M1OpcodeT3
            }
            Z80Action::MemoryRead(pins)
                if pins.phase == MemoryReadPhase::T3 && pins.data_sample =>
            {
                BusBoundary::MemoryReadT3
            }
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::T3 && pins.data_sample => {
                BusBoundary::IoReadT3Inference
            }
            Z80Action::InterruptAcknowledge(pins)
                if pins.phase == InterruptAcknowledgePhase::T3 && pins.vector_sample =>
            {
                BusBoundary::InterruptVectorT3
            }
            _ => {
                self.faulted = true;
                return Err(BridgeError::StaleGrant);
            }
        };
        self.adapter
            .sample_read(key, 0, boundary, u64::from(value))
            .map_err(|error| {
                self.faulted = true;
                BridgeError::Adapter(error)
            })
    }

    /// Commit a caller-owned memory effect at WR deassertion. An Err/panic is
    /// treated as ambiguous and faults the bridge; automatic replay is blocked.
    /// Capture a read value and any device-side read effect exactly once.
    /// The device closure is invoked only if this transaction marker has not
    /// already been sampled. It must be infallible and atomic with its value.
    pub fn sample_read_with<F>(
        &mut self,
        grant: TStateGrant,
        sample_device: F,
    ) -> Result<BusSample, BridgeError>
    where
        F: FnOnce() -> u64,
    {
        self.validate_grant(grant)?;
        let key = grant.key.ok_or(BridgeError::StaleGrant)?;
        let boundary = match grant.action {
            Z80Action::M1(pins) if pins.phase == M1Phase::T3 && pins.opcode_sample => {
                BusBoundary::M1OpcodeT3
            }
            Z80Action::MemoryRead(pins)
                if pins.phase == MemoryReadPhase::T3 && pins.data_sample =>
            {
                BusBoundary::MemoryReadT3
            }
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::T3 && pins.data_sample => {
                BusBoundary::IoReadT3Inference
            }
            Z80Action::InterruptAcknowledge(pins)
                if pins.phase == InterruptAcknowledgePhase::T3 && pins.vector_sample =>
            {
                BusBoundary::InterruptVectorT3
            }
            _ => {
                self.faulted = true;
                return Err(BridgeError::StaleGrant);
            }
        };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.adapter
                .sample_read_with(key, 0, boundary, sample_device)
        })) {
            Ok(Ok(sample)) => Ok(sample),
            Ok(Err(error)) => {
                self.faulted = true;
                Err(BridgeError::Adapter(error))
            }
            Err(payload) => {
                self.faulted = true;
                std::panic::resume_unwind(payload);
            }
        }
    }

    /// Stage a side-effectful device read against cloned device state.
    /// On failure, the original device state remains intact and explicit owner
    /// recovery is required before the pending SAMPLE marker can be retried.
    pub fn sample_read_staged<S, E, F>(
        &mut self,
        grant: TStateGrant,
        device_state: &mut S,
        failure_code: u16,
        sample_device: F,
    ) -> Result<BusSample, CommitError<E>>
    where
        S: Clone,
        F: FnOnce(&mut S) -> Result<u64, E>,
    {
        if self.validate_grant(grant).is_err() {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::StaleTransaction,
            ));
        }
        let key = match grant.key {
            Some(key) => key,
            None => {
                self.faulted = true;
                return Err(CommitError::Transaction(
                    sun_bus_core::TransactionError::StaleTransaction,
                ));
            }
        };
        let boundary = match grant.action {
            Z80Action::M1(pins) if pins.phase == M1Phase::T3 && pins.opcode_sample => {
                BusBoundary::M1OpcodeT3
            }
            Z80Action::MemoryRead(pins)
                if pins.phase == MemoryReadPhase::T3 && pins.data_sample =>
            {
                BusBoundary::MemoryReadT3
            }
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::T3 && pins.data_sample => {
                BusBoundary::IoReadT3Inference
            }
            Z80Action::InterruptAcknowledge(pins)
                if pins.phase == InterruptAcknowledgePhase::T3 && pins.vector_sample =>
            {
                BusBoundary::InterruptVectorT3
            }
            _ => {
                self.faulted = true;
                return Err(CommitError::Transaction(
                    sun_bus_core::TransactionError::WrongBoundary,
                ));
            }
        };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.adapter.sample_read_staged(
                key,
                StagedSample::new(0, boundary, failure_code),
                device_state,
                sample_device,
            )
        })) {
            Ok(Ok(sample)) => Ok(sample),
            Ok(Err(error)) => {
                self.faulted = true;
                Err(error)
            }
            Err(payload) => {
                self.faulted = true;
                std::panic::resume_unwind(payload);
            }
        }
    }

    pub fn commit_write<E, F>(
        &mut self,
        grant: TStateGrant,
        effect_id: u64,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        F: FnOnce() -> Result<(), E>,
    {
        if self.validate_grant(grant).is_err() {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::StaleTransaction,
            ));
        }
        let key = match grant.key {
            Some(key) => key,
            None => {
                self.faulted = true;
                return Err(CommitError::Transaction(
                    sun_bus_core::TransactionError::StaleTransaction,
                ));
            }
        };
        if !matches!(
            grant.action,
            Z80Action::MemoryWrite(pins)
                if pins.phase == MemoryWritePhase::T3 && pins.commit_boundary
        ) {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::WrongBoundary,
            ));
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.adapter.commit_write(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                effect_id,
                apply_effect,
            )
        })) {
            Ok(Ok(receipt)) => Ok(receipt),
            Ok(Err(error)) => {
                self.faulted = true;
                Err(error)
            }
            Err(payload) => {
                self.faulted = true;
                std::panic::resume_unwind(payload);
            }
        }
    }

    /// Stage a fallible memory write against cloned device state. A failed
    /// transform leaves the original state untouched and requires explicit
    /// owner recovery before the pending marker can be retried.
    pub fn commit_write_staged<S, E, F>(
        &mut self,
        grant: TStateGrant,
        effect_id: u64,
        device_state: &mut S,
        failure_code: u16,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        S: Clone,
        F: FnOnce(&mut S) -> Result<(), E>,
    {
        if self.validate_grant(grant).is_err() {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::StaleTransaction,
            ));
        }
        let key = match grant.key {
            Some(key) => key,
            None => {
                self.faulted = true;
                return Err(CommitError::Transaction(
                    sun_bus_core::TransactionError::StaleTransaction,
                ));
            }
        };
        if !matches!(
            grant.action,
            Z80Action::MemoryWrite(pins)
                if pins.phase == MemoryWritePhase::T3 && pins.commit_boundary
        ) {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::WrongBoundary,
            ));
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.adapter.commit_write_staged(
                key,
                StagedCommit::new(
                    0,
                    BusBoundary::MemoryWriteWrDeassert,
                    effect_id,
                    failure_code,
                ),
                device_state,
                apply_effect,
            )
        })) {
            Ok(Ok(receipt)) => Ok(receipt),
            Ok(Err(error)) => {
                self.faulted = true;
                Err(error)
            }
            Err(payload) => {
                self.faulted = true;
                std::panic::resume_unwind(payload);
            }
        }
    }

    /// Explicit owner failure command. The adapter retains its applied
    /// prefix and marks the transaction Failed; no pending effect is executed.
    pub fn fail_bus_transaction(
        &mut self,
        grant: TStateGrant,
        owner: u64,
        failure_code: u16,
    ) -> Result<(), BridgeError> {
        if self.pending_grant != Some(grant) || self.pending_plan.is_none() {
            return Err(BridgeError::StaleGrant);
        }
        let key = grant.key.ok_or(BridgeError::StaleGrant)?;
        self.adapter
            .fail_transaction(key, owner, failure_code)
            .map_err(BridgeError::Adapter)?;
        self.faulted = true;
        Ok(())
    }

    /// Recover a Failed bus transaction through an explicit owner command.
    /// This preserves the current grant/time coordinate; it does not apply the
    /// pending effect. Ambiguous effects remain unrecoverable automatically.
    pub fn recover_failed_bus_transaction(
        &mut self,
        grant: TStateGrant,
        owner: u64,
    ) -> Result<(), BridgeError> {
        if self.pending_grant != Some(grant) || self.pending_plan.is_none() {
            return Err(BridgeError::StaleGrant);
        }
        let key = grant.key.ok_or(BridgeError::StaleGrant)?;
        self.adapter
            .recover_transaction(key, owner)
            .map_err(BridgeError::Adapter)?;
        self.faulted = false;
        Ok(())
    }

    /// Commit one infallible, indivisible memory effect at WR deassertion.
    /// A panic is retained as an ambiguous Failed effect by the bus ledger.
    pub fn commit_write_infallible<F>(
        &mut self,
        grant: TStateGrant,
        effect_id: u64,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<core::convert::Infallible>>
    where
        F: FnOnce(),
    {
        if self.validate_grant(grant).is_err() {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::StaleTransaction,
            ));
        }
        let key = match grant.key {
            Some(key) => key,
            None => {
                self.faulted = true;
                return Err(CommitError::Transaction(
                    sun_bus_core::TransactionError::StaleTransaction,
                ));
            }
        };
        if !matches!(
            grant.action,
            Z80Action::MemoryWrite(pins)
                if pins.phase == MemoryWritePhase::T3 && pins.commit_boundary
        ) {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::WrongBoundary,
            ));
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.adapter.commit_write_infallible(
                key,
                0,
                BusBoundary::MemoryWriteWrDeassert,
                effect_id,
                apply_effect,
            )
        })) {
            Ok(Ok(receipt)) => Ok(receipt),
            Ok(Err(error)) => {
                self.faulted = true;
                Err(error)
            }
            Err(payload) => {
                self.faulted = true;
                std::panic::resume_unwind(payload);
            }
        }
    }

    /// Commit an I/O write at the operation-local CPU/bridge completion
    /// rendezvous. The caller must have supplied the matching opaque plan when
    /// granting IoWrite T1. This is not a physical edge or sub-T-state model.
    pub fn commit_io_write<E, F>(
        &mut self,
        grant: TStateGrant,
        boundary: BusBoundary,
        effect_id: u64,
        apply_effect: F,
    ) -> Result<CommitReceipt, CommitError<E>>
    where
        F: FnOnce() -> Result<(), E>,
    {
        if self.validate_grant(grant).is_err() {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::StaleTransaction,
            ));
        }
        let key = match grant.key {
            Some(key) => key,
            None => {
                self.faulted = true;
                return Err(CommitError::Transaction(
                    sun_bus_core::TransactionError::StaleTransaction,
                ));
            }
        };
        if !matches!(
            grant.action,
            Z80Action::IoWrite(pins)
                if pins.phase == IoCyclePhase::T3
                    && pins.device_commit_pending
                    && boundary == BusBoundary::IoWriteOperationCompletion
        ) {
            self.faulted = true;
            return Err(CommitError::Transaction(
                sun_bus_core::TransactionError::WrongBoundary,
            ));
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.adapter
                .commit_write(key, 0, boundary, effect_id, apply_effect)
        })) {
            Ok(Ok(receipt)) => Ok(receipt),
            Ok(Err(error)) => {
                self.faulted = true;
                Err(error)
            }
            Err(payload) => {
                self.faulted = true;
                std::panic::resume_unwind(payload);
            }
        }
    }

    /// Complete the CPU continuation associated with a consumed grant.
    /// Any CPU protocol error after time was committed is terminal; this bridge
    /// will not issue another grant or replay the elapsed interval.
    #[inline]
    pub fn complete_grant(
        &mut self,
        grant: TStateGrant,
        input: Z80TStateInput,
    ) -> Result<(), BridgeError> {
        self.complete_grant_with_interrupt_vector_sample(grant, input, None)
    }

    /// Complete a T-state with the independently sampled INTACK vector byte.
    /// The sample receipt is distinct from the ordinary T-state input because
    /// IM1 has no vector SAMPLE while IM0/IM2 require exactly one.
    #[inline]
    pub fn complete_grant_with_interrupt_vector_sample(
        &mut self,
        grant: TStateGrant,
        input: Z80TStateInput,
        vector_sample: Option<BusSample>,
    ) -> Result<(), BridgeError> {
        self.ensure_operational()?;
        self.validate_grant(grant)?;

        let plan = self.pending_plan.ok_or(BridgeError::StaleGrant)?;
        let result = match grant.action {
            Z80Action::M1(_) => {
                if vector_sample.is_some() {
                    return Err(BridgeError::StaleGrant);
                }
                self.cpu.complete_m1_tstate(input)
            }
            Z80Action::MemoryRead(_) => {
                if vector_sample.is_some() {
                    return Err(BridgeError::StaleGrant);
                }
                self.cpu.complete_memory_read_tstate(input)
            }
            Z80Action::MemoryWrite(_) => {
                if vector_sample.is_some() {
                    return Err(BridgeError::StaleGrant);
                }
                self.cpu.complete_memory_write_tstate(input)
            }
            Z80Action::IoRead(_) => {
                if vector_sample.is_some() {
                    return Err(BridgeError::StaleGrant);
                }
                self.cpu.complete_io_read_tstate(input)
            }
            Z80Action::IoWrite(_) => {
                if vector_sample.is_some() {
                    return Err(BridgeError::StaleGrant);
                }
                self.cpu.complete_io_write_tstate(input)
            }
            Z80Action::InterruptAcknowledge(_) => self
                .cpu
                .complete_interrupt_acknowledge_tstate(input, vector_sample),
            Z80Action::InterruptAcknowledgeComplete { .. } => {
                return Err(BridgeError::InstructionBoundaryPending);
            }
            Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. } => {
                if vector_sample.is_some() {
                    return Err(BridgeError::StaleGrant);
                }
                self.cpu.complete_internal_tstate(input)
            }
            Z80Action::InstructionBoundary { .. } => {
                return Err(BridgeError::InstructionBoundaryPending);
            }
        };
        if let Err(error) = result {
            self.faulted = true;
            self.pending_grant = None;
            self.pending_plan = None;
            return Err(BridgeError::Z80(error));
        }

        let transaction_complete = match grant.action {
            Z80Action::M1(pins) => pins.phase == M1Phase::T4,
            Z80Action::MemoryRead(pins) => pins.transaction_complete,
            Z80Action::MemoryWrite(pins) => pins.phase == MemoryWritePhase::T3,
            Z80Action::IoRead(pins) => pins.phase == IoCyclePhase::T3,
            Z80Action::IoWrite(pins) => pins.phase == IoCyclePhase::T3,
            Z80Action::InterruptAcknowledge(pins) => pins.phase == InterruptAcknowledgePhase::T4,
            Z80Action::InterruptAcknowledgeComplete { .. } => false,
            Z80Action::InternalTState { .. }
            | Z80Action::NmiInternalTState { .. }
            | Z80Action::InstructionBoundary { .. } => false,
        };
        if transaction_complete
            && let Some(key) = grant.key
            && let Err(error) = self.adapter.complete(key)
        {
            self.faulted = true;
            self.pending_grant = None;
            self.pending_plan = None;
            return Err(BridgeError::Adapter(error));
        }

        if validate_outcome(
            grant.current,
            plan,
            AdvanceOutcome::Reached { at: grant.at },
        )
        .is_err()
        {
            self.faulted = true;
            self.pending_grant = None;
            self.pending_plan = None;
            return Err(BridgeError::Outcome);
        }

        self.pending_grant = None;
        self.pending_plan = None;
        Ok(())
    }

    /// Check CHRONOS runway for an uninterrupted `tstates`-cycle M-cycle, run
    /// `preflight(tstates)` before mutating time, and commit the exact clock
    /// advance if no horizon/deadline/external/causal obligation intervenes.
    ///
    /// Returns `Ok(Ok(Some(())))` when CHRONOS committed the full `tstates`
    /// interval, `Ok(Ok(None))` when a boundary/obligation requires falling
    /// back to single-T-state stepping, and `Ok(Err(e))` when `preflight`
    /// declined before any mutation.
    #[inline]
    fn try_commit_uninterrupted_m_cycle_clock<E, F>(
        &mut self,
        tstates: u8,
        constraints: AdvanceConstraints,
        preflight: F,
    ) -> Result<Result<Option<()>, E>, BridgeError>
    where
        F: FnOnce(u128) -> Result<(), E>,
    {
        self.ensure_operational()?;
        if self.pending_grant.is_some()
            || self.pending_plan.is_some()
            || self.pending_endpoint.is_some()
            || self.adapter.has_pending_transaction()
        {
            return Ok(Ok(None));
        }
        let Some(next_grant_id) = self.next_grant_id.checked_add(u64::from(tstates)) else {
            return Ok(Ok(None));
        };
        let tstates_u128 = u128::from(tstates);
        if self
            .clock
            .total_cycles()
            .checked_add(tstates_u128)
            .is_none()
        {
            return Ok(Ok(None));
        }
        let edge = self
            .clock
            .edge_time_after(tstates_u128)
            .map_err(BridgeError::Clock)?;
        let target = exact_machine_time(edge)?;
        let current = self.clock.current_time();
        let plan = plan_advance(current, target, constraints).map_err(|_| BridgeError::Plan)?;
        if plan.limit() != target || has_endpoint_obligation(plan) {
            return Ok(Ok(None));
        }
        if let Err(err) = preflight(tstates_u128) {
            return Ok(Err(err));
        }
        let cycles = self.clock.advance_to(target).map_err(BridgeError::Clock)?;
        if cycles != tstates_u128 {
            self.faulted = true;
            return Err(BridgeError::UnexpectedCycleCount {
                expected: tstates_u128,
                actual: cycles,
            });
        }
        self.next_grant_id = next_grant_id;
        Ok(Ok(Some(())))
    }

    /// Execute a complete uninterrupted 4-T-state M1 opcode fetch as a single
    /// CHRONOS interval when no boundary, obligation, or active WAIT intervenes.
    #[inline]
    pub fn try_execute_uninterrupted_m1<E, F>(
        &mut self,
        transaction_id: u64,
        address: u16,
        wait_source: WaitSource,
        opcode: u8,
        constraints: AdvanceConstraints,
        preflight: F,
    ) -> Result<Result<bool, E>, BridgeError>
    where
        F: FnOnce(u128) -> Result<(), E>,
    {
        if wait_source == WaitSource::AutomaticTw {
            return Ok(Ok(false));
        }
        match self.try_commit_uninterrupted_m_cycle_clock(4, constraints, preflight)? {
            Ok(Some(())) => {}
            Ok(None) => return Ok(Ok(false)),
            Err(err) => return Ok(Err(err)),
        }
        let (wait_obs, sample) = match self.adapter.record_completed_opcode_fetch(
            transaction_id,
            address,
            wait_source,
            opcode,
        ) {
            Ok(pair) => pair,
            Err(error) => {
                self.faulted = true;
                return Err(BridgeError::Adapter(error));
            }
        };
        if let Err(error) = self.cpu.complete_uninterrupted_m1(wait_obs, sample) {
            self.faulted = true;
            return Err(BridgeError::Z80(error));
        }
        Ok(Ok(true))
    }

    /// Execute a complete uninterrupted 3-T-state MemoryRead as a single
    /// CHRONOS interval when no boundary, obligation, or active WAIT intervenes.
    #[inline]
    pub fn try_execute_uninterrupted_memory_read<E, F>(
        &mut self,
        transaction_id: u64,
        address: u16,
        wait_source: WaitSource,
        value: u8,
        constraints: AdvanceConstraints,
        preflight: F,
    ) -> Result<Result<bool, E>, BridgeError>
    where
        F: FnOnce(u128) -> Result<(), E>,
    {
        if wait_source == WaitSource::AutomaticTw || !self.cpu.is_three_tstate_memory_read_t1() {
            return Ok(Ok(false));
        }
        match self.try_commit_uninterrupted_m_cycle_clock(3, constraints, preflight)? {
            Ok(Some(())) => {}
            Ok(None) => return Ok(Ok(false)),
            Err(err) => return Ok(Err(err)),
        }
        let (wait_obs, sample) = match self.adapter.record_completed_memory_read(
            transaction_id,
            address,
            wait_source,
            value,
        ) {
            Ok(pair) => pair,
            Err(error) => {
                self.faulted = true;
                return Err(BridgeError::Adapter(error));
            }
        };
        if let Err(error) = self
            .cpu
            .complete_uninterrupted_memory_read(wait_obs, sample)
        {
            self.faulted = true;
            return Err(BridgeError::Z80(error));
        }
        Ok(Ok(true))
    }

    /// Execute a complete uninterrupted 3-T-state infallible MemoryWrite as a
    /// single CHRONOS interval when no boundary, obligation, or active WAIT
    /// intervenes.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn try_execute_uninterrupted_memory_write_infallible<E, F, W>(
        &mut self,
        transaction_id: u64,
        address: u16,
        data: u8,
        effect_id: u64,
        wait_source: WaitSource,
        constraints: AdvanceConstraints,
        preflight: F,
        apply_effect: W,
    ) -> Result<Result<bool, E>, BridgeError>
    where
        F: FnOnce(u128) -> Result<(), E>,
        W: FnOnce(),
    {
        if wait_source == WaitSource::AutomaticTw {
            return Ok(Ok(false));
        }
        match self.try_commit_uninterrupted_m_cycle_clock(3, constraints, preflight)? {
            Ok(Some(())) => {}
            Ok(None) => return Ok(Ok(false)),
            Err(err) => return Ok(Err(err)),
        }
        let (wait_obs, receipt) = match self.adapter.record_completed_memory_write_infallible(
            transaction_id,
            address,
            data,
            effect_id,
            wait_source,
            apply_effect,
        ) {
            Ok(pair) => pair,
            Err(error) => {
                self.faulted = true;
                return Err(BridgeError::Adapter(error));
            }
        };
        if let Err(error) = self
            .cpu
            .complete_uninterrupted_memory_write(wait_obs, receipt)
        {
            self.faulted = true;
            return Err(BridgeError::Z80(error));
        }
        Ok(Ok(true))
    }

    /// Execute a complete uninterrupted 4-T-state infallible IoWrite as a
    /// single CHRONOS interval when no boundary, obligation, or active WAIT
    /// intervenes.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn try_execute_uninterrupted_io_write_infallible<E, F, W>(
        &mut self,
        transaction_id: u64,
        port_address: u16,
        data: u8,
        effect_id: u64,
        commit_plan: sun_bus_core::CommitPlan,
        wait_source: WaitSource,
        constraints: AdvanceConstraints,
        preflight: F,
        apply_effect: W,
    ) -> Result<Result<bool, E>, BridgeError>
    where
        F: FnOnce(u128) -> Result<(), E>,
        W: FnOnce(),
    {
        if wait_source == WaitSource::AutomaticTw {
            return Ok(Ok(false));
        }
        match self.try_commit_uninterrupted_m_cycle_clock(4, constraints, preflight)? {
            Ok(Some(())) => {}
            Ok(None) => return Ok(Ok(false)),
            Err(err) => return Ok(Err(err)),
        }
        let (wait_obs_t2, wait_obs_tw, receipt) =
            match self.adapter.record_completed_io_write_infallible(
                transaction_id,
                port_address,
                data,
                effect_id,
                commit_plan,
                wait_source,
                apply_effect,
            ) {
                Ok(triple) => triple,
                Err(error) => {
                    self.faulted = true;
                    return Err(BridgeError::Adapter(error));
                }
            };
        if let Err(error) =
            self.cpu
                .complete_uninterrupted_io_write(wait_obs_t2, wait_obs_tw, receipt)
        {
            self.faulted = true;
            return Err(BridgeError::Z80(error));
        }
        Ok(Ok(true))
    }

    pub fn acknowledge_instruction_boundary(&mut self) -> Result<u8, BridgeError> {
        self.ensure_operational()?;
        if self.pending_grant.is_some()
            || self.pending_plan.is_some()
            || self.pending_endpoint.is_some()
        {
            return Err(BridgeError::GrantAlreadyPending);
        }
        self.cpu
            .acknowledge_instruction_boundary()
            .map_err(BridgeError::Z80)
    }

    fn validate_operational(&self) -> Result<(), BridgeError> {
        if self.faulted {
            return Err(BridgeError::Faulted);
        }
        if !self.identity_validated {
            let cpu = self.cpu.snapshot();
            let adapter = self.adapter.snapshot();
            if cpu.owner != adapter.owner || cpu.generation != adapter.generation {
                return Err(BridgeError::IdentityMismatch);
            }
        }
        Ok(())
    }

    fn ensure_operational(&mut self) -> Result<(), BridgeError> {
        self.validate_operational()?;
        self.identity_validated = true;
        Ok(())
    }

    #[inline]
    fn validate_grant(&mut self, grant: TStateGrant) -> Result<(), BridgeError> {
        self.ensure_operational()?;
        if let Some(pending) = self.pending_grant
            && pending.id == grant.id
            && pending == grant
            && self.pending_plan.is_some()
        {
            Ok(())
        } else {
            Err(BridgeError::StaleGrant)
        }
    }
}

fn action_transaction_id(action: Z80Action) -> Option<u64> {
    match action {
        Z80Action::M1(pins) => Some(pins.transaction_id),
        Z80Action::MemoryRead(pins) => Some(pins.transaction_id),
        Z80Action::MemoryWrite(pins) => Some(pins.transaction_id),
        Z80Action::IoRead(pins) => Some(pins.transaction_id),
        Z80Action::IoWrite(pins) => Some(pins.transaction_id),
        Z80Action::InterruptAcknowledge(pins) => Some(pins.transaction_id),
        Z80Action::InterruptAcknowledgeComplete { .. } => None,
        Z80Action::InternalTState { .. }
        | Z80Action::NmiInternalTState { .. }
        | Z80Action::InstructionBoundary { .. } => None,
    }
}

fn action_bus_operation(action: Z80Action) -> Option<sun_bus_core::BusOperation> {
    match action {
        Z80Action::M1(_) => Some(sun_bus_core::BusOperation::OpcodeFetch),
        Z80Action::MemoryRead(_) => Some(sun_bus_core::BusOperation::MemoryRead),
        Z80Action::MemoryWrite(_) => Some(sun_bus_core::BusOperation::MemoryWrite),
        Z80Action::IoRead(_) => Some(sun_bus_core::BusOperation::IoRead),
        Z80Action::IoWrite(_) => Some(sun_bus_core::BusOperation::IoWrite),
        Z80Action::InterruptAcknowledge(_) => {
            Some(sun_bus_core::BusOperation::InterruptAcknowledge)
        }
        Z80Action::InterruptAcknowledgeComplete { .. }
        | Z80Action::InternalTState { .. }
        | Z80Action::NmiInternalTState { .. }
        | Z80Action::InstructionBoundary { .. } => None,
    }
}

fn action_is_first_tstate(action: Z80Action) -> bool {
    match action {
        Z80Action::M1(pins) => pins.phase == M1Phase::T1,
        Z80Action::MemoryRead(pins) => pins.phase == MemoryReadPhase::T1,
        Z80Action::MemoryWrite(pins) => pins.phase == MemoryWritePhase::T1,
        Z80Action::IoRead(pins) => pins.phase == IoCyclePhase::T1,
        Z80Action::IoWrite(pins) => pins.phase == IoCyclePhase::T1,
        Z80Action::InterruptAcknowledge(pins) => pins.phase == InterruptAcknowledgePhase::T1,
        Z80Action::InterruptAcknowledgeComplete { .. }
        | Z80Action::InternalTState { .. }
        | Z80Action::NmiInternalTState { .. }
        | Z80Action::InstructionBoundary { .. } => false,
    }
}

fn interrupt_ack_transaction_id(action: Z80Action) -> Option<u64> {
    match action {
        Z80Action::InterruptAcknowledge(pins) => Some(pins.transaction_id),
        Z80Action::InterruptAcknowledgeComplete { transaction_id, .. } => Some(transaction_id),
        _ => None,
    }
}

fn blocked_interrupt_ack_authorization(
    action: Z80Action,
    authorization: Option<InterruptAcknowledgeAuthorization>,
    owner: u64,
    generation: u64,
) -> Result<bool, BridgeError> {
    match action {
        Z80Action::InterruptAcknowledge(pins) => {
            let Some(authorization) = authorization else {
                return Ok(true);
            };
            let mode = match pins.interrupt_mode {
                sun_z80_core::Z80InterruptMode::Mode0 => 0,
                sun_z80_core::Z80InterruptMode::Mode1 => 1,
                sun_z80_core::Z80InterruptMode::Mode2 => 2,
            };
            if authorization.owner_id() != owner
                || authorization.generation() != generation
                || authorization.operation().as_str() != "sms1.vdp.interrupt-acknowledge"
                || authorization.basis()
                    != sun_device_contracts::IoAuthorizationBasis::SoftwareCompatibility
                || authorization.evidence_review_disposition()
                    != sun_device_contracts::EvidenceReviewDisposition::Accepted
                || !authorization.authorizes_mode(mode)
                || authorization.effect_disposition() != InterruptAcknowledgeEffectDisposition::None
                || authorization.requires_vector_sample() != pins.vector_sample
            {
                return Err(BridgeError::InvalidInterruptAcknowledgeAuthorization);
            }
            Ok(false)
        }
        _ if authorization.is_some() => Err(BridgeError::InvalidInterruptAcknowledgeAuthorization),
        _ => Ok(false),
    }
}

fn blocked_io_write_boundary(
    action: Z80Action,
    commit_plan: Option<CommitPlan>,
    owner: u64,
    generation: u64,
) -> Result<Option<u16>, BridgeError> {
    match action {
        Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::T1 => {
            let Some(plan) = commit_plan else {
                return Ok(Some(pins.port_address));
            };
            let key = TransactionKey {
                owner,
                id: pins.transaction_id,
                generation,
            };
            if !plan.authorizes_io_write(key, pins.port_address) {
                return Err(BridgeError::InvalidIoWriteCommitPlan);
            }
            Ok(None)
        }
        _ if commit_plan.is_some() => Err(BridgeError::UnexpectedIoWriteCommitPlan),
        _ => Ok(None),
    }
}

fn blocked_io_read_authorization(
    action: Z80Action,
    authorization: Option<IoReadAuthorization>,
    owner: u64,
    generation: u64,
) -> Result<Option<u16>, BridgeError> {
    match action {
        Z80Action::IoRead(pins) => {
            let Some(authorization) = authorization else {
                return Ok(Some(pins.port_address));
            };
            if authorization.owner_id() != owner
                || authorization.generation() != generation
                || !authorization.authorizes_port_read(pins.port_address)
                || authorization.sample_boundary() != IoReadSampleBoundary::T3Inference
                || !(authorization.drive_disposition() == IoReadDriveDisposition::FullByteDriven
                    || (authorization.basis()
                        == sun_device_contracts::IoAuthorizationBasis::SoftwareCompatibility
                        && authorization.drive_disposition()
                            == IoReadDriveDisposition::SoftwareCompatibilityByte))
            {
                return Ok(Some(pins.port_address));
            }
            Ok(None)
        }
        _ if authorization.is_some() => Err(BridgeError::UnexpectedIoReadAuthorization),
        _ => Ok(None),
    }
}

fn has_endpoint_obligation(plan: AdvancePlan) -> bool {
    plan.limiting_deadline().is_some()
        || plan.limiting_external_boundary().is_some()
        || plan.limiting_causal_boundary().is_some()
}

/// Selects a stable diagnostic reason only. All tied sources and identities
/// remain present in AdvancePlan; this selection is not physical precedence.
fn stop_reason_for_plan(plan: AdvancePlan) -> Option<StopReason> {
    if let Some(identity) = plan.limiting_deadline() {
        return Some(StopReason::AutonomousDeadline(identity));
    }
    if let Some(identity) = plan.limiting_external_boundary() {
        return Some(StopReason::ExternalBoundary(identity));
    }
    if let Some(identity) = plan.limiting_causal_boundary() {
        return Some(StopReason::CausalBoundary(identity));
    }
    if plan.limiting_sources().contains(LimitSource::SafeHorizon) {
        return Some(StopReason::SafeHorizon);
    }
    None
}

fn exact_machine_time(edge: RationalInstant) -> Result<MachineTime, BridgeError> {
    if edge.fractional_numerator() != 0 {
        return Err(BridgeError::NonIntegralEdge {
            whole: edge.whole_ticks(),
            numerator: edge.fractional_numerator(),
            denominator: edge.fractional_denominator(),
        });
    }
    Ok(edge.whole_ticks())
}

#[cfg(test)]
mod tests {
    use super::{BridgeError, GrantDecision, Z80ChronosBridge};
    use std::cell::Cell;
    use sun_bus_core::{BusBoundary, CommitPlan, EvidenceClass, WaitSource};
    use sun_chronos_coordinator::{
        AdvanceConstraints, LimitSource, OwnedBoundary, OwnedDeadline, TemporalIdentity,
    };
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{
        DeviceIdentity, DeviceRevision, EvidenceClass as DeviceEvidenceClass,
        IoCommitAuthorization, IoCommitAuthorizationSelector, IoCommitRuntimeIdentity, IoDirection,
        IoOperationId, IoReadAuthorization, IoReadAuthorizationSelector, IoReadDriveDisposition,
        IoReadEffectDisposition, IoReadEffectId, IoReadOperationContract, IoReadSampleBoundary,
        PortMatch, ProfileIdentity, SoftwareDeviceModelIdentity, TestEvidence,
    };
    use sun_z80_core::{IoCyclePhase, M1Phase, Z80, Z80Action, Z80Registers, Z80TStateInput};

    fn io_write_authorization(owner_id: u64, port_address: u16) -> IoCommitAuthorization {
        IoCommitAuthorization::test_fixture(
            IoCommitAuthorizationSelector::new(
                ProfileIdentity::new("sms1-bridge-test", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-bridge-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-bridge-test", DeviceRevision::Exact(1)).unwrap(),
                IoOperationId::new("vdp-control-write-test").unwrap(),
                PortMatch::new(port_address, u16::MAX).unwrap(),
                IoDirection::Write,
            ),
            TestEvidence {
                digest: [0xA5; 32],
                class: DeviceEvidenceClass::Observation,
                source_locator: "test://bridge/io-write",
                source_revision: "bridge-fixture-1",
                observation_scenario: Some("one-control-write"),
            },
            IoCommitRuntimeIdentity::new(owner_id, 1).unwrap(),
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
                ProfileIdentity::new("sms1-bridge-read-test", 1, 1).unwrap(),
                SoftwareDeviceModelIdentity::new("sms1-bridge-read-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms-vdp-bridge-read-test", DeviceRevision::Exact(1)).unwrap(),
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
                source_locator: "test://bridge/io-read",
                source_revision: "bridge-read-fixture-1",
                observation_scenario: Some("exact-port-read"),
            },
            IoCommitRuntimeIdentity::new(owner_id, generation).unwrap(),
        )
        .unwrap()
    }

    fn bridge(numerator: u64, denominator: u64) -> Z80ChronosBridge {
        let ratio = ClockRatio::new(numerator, denominator).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let cpu = Z80::new_with_identity(Z80Registers::default(), 0x5A, 1);
        let adapter = sun_z80_bus_adapter::Z80BusAdapter::new(0x5A, 1);
        Z80ChronosBridge::new(clock, cpu, adapter)
    }

    fn bridge_with_registers(
        numerator: u64,
        denominator: u64,
        registers: Z80Registers,
    ) -> Z80ChronosBridge {
        let ratio = ClockRatio::new(numerator, denominator).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let cpu = Z80::new_with_identity(registers, 0x5A, 1);
        let adapter = sun_z80_bus_adapter::Z80BusAdapter::new(0x5A, 1);
        Z80ChronosBridge::new(clock, cpu, adapter)
    }

    fn run_grant_with_memory(bridge: &mut Z80ChronosBridge, memory: &[(u16, u8)]) {
        let grant = grant_unconstrained(bridge);
        let action = grant.action();
        let mut input = Z80TStateInput::default();

        match action {
            Z80Action::M1(pins) if pins.wait_sample => {
                input.wait_observation = Some(
                    bridge
                        .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                        .unwrap(),
                );
            }
            Z80Action::MemoryRead(pins) if pins.wait_sample => {
                input.wait_observation = Some(
                    bridge
                        .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                        .unwrap(),
                );
            }
            _ => {}
        }

        match action {
            Z80Action::M1(pins) if pins.opcode_sample => {
                let data = memory
                    .iter()
                    .find(|(address, _)| *address == pins.address)
                    .map(|(_, data)| *data)
                    .expect("opcode address must be present in deterministic test memory");
                input.opcode_sample = Some(bridge.sample_read(grant, data).unwrap());
            }
            Z80Action::MemoryRead(pins) if pins.data_sample => {
                let data = memory
                    .iter()
                    .find(|(address, _)| *address == pins.address)
                    .map(|(_, data)| *data)
                    .expect("operand address must be present in deterministic test memory");
                input.memory_sample = Some(bridge.sample_read(grant, data).unwrap());
            }
            _ => {}
        }

        bridge.complete_grant(grant, input).unwrap();
    }

    fn run_grant(bridge: &mut Z80ChronosBridge, horizon: u128, wait_id: u32) {
        let grant = match bridge
            .grant_next_tstate(MachineTime::from_ticks(horizon))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        let mut input = Z80TStateInput::default();
        if matches!(
            grant.action(),
            Z80Action::M1(pins) if pins.wait_sample
        ) {
            input.wait_observation = Some(
                bridge
                    .record_wait_sample(grant, wait_id, WaitSource::Fixture, false)
                    .unwrap(),
            );
        }
        if matches!(
            grant.action(),
            Z80Action::M1(pins) if pins.opcode_sample
        ) {
            input.opcode_sample = Some(bridge.sample_read(grant, 0x00).unwrap());
        }
        bridge.complete_grant(grant, input).unwrap();
    }

    fn grant_unconstrained(bridge: &mut Z80ChronosBridge) -> super::TStateGrant {
        grant_unconstrained_with_read_effect(bridge, IoReadEffectDisposition::NoStateMutation)
    }

    fn grant_unconstrained_with_read_effect(
        bridge: &mut Z80ChronosBridge,
        effect: IoReadEffectDisposition,
    ) -> super::TStateGrant {
        let action = bridge.cpu().next_action().unwrap();
        let decision = match action {
            Z80Action::IoRead(pins) => {
                let identity = bridge.adapter().snapshot();
                bridge
                    .grant_next_tstate_with_io_read_authorization(
                        AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
                        Some(io_read_authorization(
                            identity.owner,
                            identity.generation,
                            pins.port_address,
                            effect,
                        )),
                    )
                    .unwrap()
            }
            _ => bridge
                .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
                .unwrap(),
        };
        match decision {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        }
    }

    fn execute_m1(bridge: &mut Z80ChronosBridge, opcode: u8) {
        for _ in 0..4 {
            let grant = grant_unconstrained(bridge);
            let mut input = Z80TStateInput::default();
            match grant.action() {
                Z80Action::M1(pins) if pins.wait_sample => {
                    input.wait_observation = Some(
                        bridge
                            .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                            .unwrap(),
                    );
                }
                Z80Action::M1(pins) if pins.opcode_sample => {
                    input.opcode_sample = Some(bridge.sample_read(grant, opcode).unwrap());
                }
                _ => {}
            }
            bridge.complete_grant(grant, input).unwrap();
        }
    }

    fn execute_immediate_operand(bridge: &mut Z80ChronosBridge, value: u8) {
        for _ in 0..3 {
            let grant = grant_unconstrained(bridge);
            let mut input = Z80TStateInput::default();
            match grant.action() {
                Z80Action::MemoryRead(pins) if pins.wait_sample => {
                    input.wait_observation = Some(
                        bridge
                            .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                            .unwrap(),
                    );
                }
                Z80Action::MemoryRead(pins) if pins.data_sample => {
                    input.memory_sample = Some(bridge.sample_read(grant, value).unwrap());
                }
                _ => {}
            }
            bridge.complete_grant(grant, input).unwrap();
        }
    }

    #[test]
    fn grants_one_m1_tstate_and_requires_completion_before_next_grant() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        let grant = match bridge
            .grant_next_tstate(MachineTime::from_ticks(3))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        assert_eq!(grant.at(), MachineTime::from_ticks(3));
        assert!(matches!(
            grant.action(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T1
        ));
        assert_eq!(
            bridge.grant_next_tstate(MachineTime::from_ticks(6)),
            Err(BridgeError::GrantAlreadyPending)
        );
        bridge
            .complete_grant(grant, Z80TStateInput::default())
            .unwrap();
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T2
        ));
    }

    #[test]
    fn horizon_before_edge_advances_no_cpu_cycle_and_can_resume() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        assert_eq!(
            bridge
                .grant_next_tstate(MachineTime::from_ticks(2))
                .unwrap(),
            GrantDecision::StoppedAtHorizon {
                at: MachineTime::from_ticks(2)
            }
        );
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(2));
        assert_eq!(bridge.clock().total_cycles(), 0);
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T1
        ));
        assert!(matches!(
            bridge
                .grant_next_tstate(MachineTime::from_ticks(3))
                .unwrap(),
            GrantDecision::Granted(_)
        ));
    }

    #[test]
    fn fractional_edge_is_rejected_without_mutating_clock_or_cpu() {
        let mut bridge = bridge(2, 3);
        bridge.begin_instruction().unwrap();
        let before = bridge.clock().snapshot();
        assert!(matches!(
            bridge.grant_next_tstate(MachineTime::from_ticks(2)),
            Err(BridgeError::NonIntegralEdge { .. })
        ));
        assert_eq!(bridge.clock().snapshot(), before);
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T1
        ));
    }

    #[test]
    fn protocol_error_after_grant_poison_bridge_without_replaying_time() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        let grant = match bridge
            .grant_next_tstate(MachineTime::from_ticks(3))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        assert_eq!(bridge.sample_read(grant, 0), Err(BridgeError::StaleGrant));
        assert!(bridge.is_faulted());
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(3));
        assert_eq!(
            bridge.grant_next_tstate(MachineTime::from_ticks(6)),
            Err(BridgeError::Faulted)
        );
    }

    #[test]
    fn m1_nop_runs_under_exact_chronos_grants_and_adapter_samples() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        run_grant(&mut bridge, 100, 0);
        run_grant(&mut bridge, 100, 0);
        run_grant(&mut bridge, 100, 0);
        run_grant(&mut bridge, 100, 0);
        assert_eq!(bridge.acknowledge_instruction_boundary(), Ok(0x00));
        assert_eq!(bridge.cpu().registers().pc, 1);
        assert_eq!(bridge.cpu().registers().r, 1);
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(12));
    }
    #[test]
    fn ld_a_immediate_uses_adapter_sample_under_chronos_grants() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();

        for _ in 0..4 {
            let grant = match bridge
                .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
                .unwrap()
            {
                GrantDecision::Granted(grant) => grant,
                other => panic!("expected grant, got {other:?}"),
            };
            let mut input = Z80TStateInput::default();
            match grant.action() {
                Z80Action::M1(pins) if pins.wait_sample => {
                    input.wait_observation = Some(
                        bridge
                            .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                            .unwrap(),
                    );
                }
                Z80Action::M1(pins) if pins.opcode_sample => {
                    input.opcode_sample = Some(bridge.sample_read(grant, 0x3E).unwrap());
                }
                _ => {}
            }
            bridge.complete_grant(grant, input).unwrap();
        }

        for phase in 0..3 {
            let grant = match bridge
                .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
                .unwrap()
            {
                GrantDecision::Granted(grant) => grant,
                other => panic!("expected grant, got {other:?}"),
            };
            let mut input = Z80TStateInput::default();
            match grant.action() {
                Z80Action::MemoryRead(pins) if pins.wait_sample => {
                    input.wait_observation = Some(
                        bridge
                            .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                            .unwrap(),
                    );
                }
                Z80Action::MemoryRead(pins) if pins.data_sample => {
                    input.memory_sample = Some(bridge.sample_read(grant, 0x42).unwrap());
                }
                _ => {}
            }
            bridge.complete_grant(grant, input).unwrap();
            if phase == 2 {
                break;
            }
        }

        assert_eq!(bridge.acknowledge_instruction_boundary(), Ok(0x3E));
        assert_eq!(bridge.cpu().registers().a, 0x42);
        assert_eq!(bridge.cpu().registers().pc, 2);
        assert!(!bridge.adapter().has_pending_transaction());
    }

    #[test]
    fn ld_hl_a_commits_write_effect_exactly_once() {
        let initial = Z80Registers {
            a: 0xA5,
            hl: 0xC123,
            ..Z80Registers::default()
        };
        let ratio = ClockRatio::new(1, 3).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let cpu = Z80::new_with_identity(initial, 0x5A, 1);
        let adapter = sun_z80_bus_adapter::Z80BusAdapter::new(0x5A, 1);
        let mut bridge = Z80ChronosBridge::new(clock, cpu, adapter);
        bridge.begin_instruction().unwrap();

        for _ in 0..4 {
            let grant = match bridge
                .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
                .unwrap()
            {
                GrantDecision::Granted(grant) => grant,
                other => panic!("expected grant, got {other:?}"),
            };
            let mut input = Z80TStateInput::default();
            match grant.action() {
                Z80Action::M1(pins) if pins.wait_sample => {
                    input.wait_observation = Some(
                        bridge
                            .record_wait_sample(grant, 0, WaitSource::Fixture, false)
                            .unwrap(),
                    );
                }
                Z80Action::M1(pins) if pins.opcode_sample => {
                    input.opcode_sample = Some(bridge.sample_read(grant, 0x77).unwrap());
                }
                _ => {}
            }
            bridge.complete_grant(grant, input).unwrap();
        }

        let first = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        bridge
            .complete_grant(first, Z80TStateInput::default())
            .unwrap();

        let second = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        let wait = bridge
            .record_wait_sample(second, 0, WaitSource::Fixture, false)
            .unwrap();
        bridge
            .complete_grant(
                second,
                Z80TStateInput {
                    wait_observation: Some(wait),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let third = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        let mut device_state = vec![0_u8];
        let failed =
            bridge.commit_write_staged(third, 0xC123_A500, &mut device_state, 0x5101, |state| {
                state.push(0xA5);
                Err("staged device failure")
            });
        assert!(matches!(
            failed,
            Err(sun_bus_core::CommitError::Effect("staged device failure"))
        ));
        assert_eq!(device_state, vec![0]);
        assert!(bridge.is_faulted());

        bridge.recover_failed_bus_transaction(third, 0x5A).unwrap();
        let receipt = bridge
            .commit_write_staged(third, 0xC123_A500, &mut device_state, 0x5101, |state| {
                state.push(0xA5);
                Ok::<(), ()>(())
            })
            .unwrap();
        let retry = bridge
            .commit_write_staged(third, 0xC123_A500, &mut device_state, 0x5101, |state| {
                state.push(0xFF);
                Ok::<(), ()>(())
            })
            .unwrap();
        assert_eq!(receipt, retry);
        assert_eq!(device_state, vec![0, 0xA5]);
        bridge
            .complete_grant(
                third,
                Z80TStateInput {
                    memory_commit: Some(receipt),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        assert_eq!(bridge.acknowledge_instruction_boundary(), Ok(0x77));
        assert_eq!(device_state, vec![0, 0xA5]);
        assert!(!bridge.adapter().has_pending_transaction());
    }

    #[test]
    fn in_a_immediate_runs_through_chronos_and_samples_only_at_io_t3() {
        let initial = Z80Registers {
            pc: 0x4000,
            a: 0xA5,
            ..Z80Registers::default()
        };
        let clock = ClockDomain::new(ClockRatio::new(1, 3).unwrap(), MachineTime::ZERO);
        let cpu = Z80::new_with_identity(initial, 0x5A, 1);
        let adapter = sun_z80_bus_adapter::Z80BusAdapter::new(0x5A, 1);
        let mut bridge = Z80ChronosBridge::new(clock, cpu, adapter);
        bridge.begin_instruction().unwrap();

        execute_m1(&mut bridge, 0xDB);
        execute_immediate_operand(&mut bridge, 0xBE);

        let t1 = grant_unconstrained(&mut bridge);
        assert!(matches!(
            t1.action(),
            Z80Action::IoRead(pins)
                if pins.phase == IoCyclePhase::T1
                    && pins.port_address == 0xA5BE
                    && pins.iorq_n
                    && pins.rd_n
        ));
        bridge
            .complete_grant(t1, Z80TStateInput::default())
            .unwrap();

        let t2 = grant_unconstrained(&mut bridge);
        assert!(matches!(
            t2.action(),
            Z80Action::IoRead(pins)
                if pins.phase == IoCyclePhase::T2 && pins.wait_sample && !pins.iorq_n && !pins.rd_n
        ));
        let wait_t2 = bridge
            .record_wait_sample(t2, 0, WaitSource::Fixture, true)
            .unwrap();
        bridge
            .complete_grant(
                t2,
                Z80TStateInput {
                    wait_observation: Some(wait_t2),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let tw = grant_unconstrained(&mut bridge);
        assert!(matches!(
            tw.action(),
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::TwAutomatic
        ));
        let wait_tw = bridge
            .record_wait_sample(tw, 1, WaitSource::Fixture, false)
            .unwrap();
        bridge
            .complete_grant(
                tw,
                Z80TStateInput {
                    wait_observation: Some(wait_tw),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let t3 = grant_unconstrained(&mut bridge);
        assert!(matches!(
            t3.action(),
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::T3 && pins.data_sample
        ));
        let sample = bridge.sample_read(t3, 0x5A).unwrap();
        let retry = bridge.sample_read(t3, 0x5A).unwrap();
        assert_eq!(sample, retry);
        assert_eq!(sample.value(), 0x5A);
        bridge
            .complete_grant(
                t3,
                Z80TStateInput {
                    io_sample: Some(sample),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        assert_eq!(bridge.acknowledge_instruction_boundary(), Ok(0xDB));
        assert_eq!(bridge.cpu().registers().a, 0x5A);
        assert_eq!(bridge.cpu().registers().pc, 0x4002);
        assert_eq!(bridge.clock().total_cycles(), 11);
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(33));
        assert!(!bridge.adapter().has_pending_transaction());
    }

    #[test]
    fn bridge_routes_stateful_io_read_through_staged_sample() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        execute_m1(&mut bridge, 0xDB);
        execute_immediate_operand(&mut bridge, 0xBE);

        let effect = IoReadEffectDisposition::StatefulSample {
            effect: IoReadEffectId::new("vdp-read-status-ack").unwrap(),
        };
        let t1 = grant_unconstrained_with_read_effect(&mut bridge, effect);
        assert!(matches!(
            t1.action(),
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::T1
        ));
        bridge
            .complete_grant(t1, Z80TStateInput::default())
            .unwrap();

        let t2 = grant_unconstrained_with_read_effect(&mut bridge, effect);
        let wait_t2 = bridge
            .record_wait_sample(t2, 0, WaitSource::Fixture, false)
            .unwrap();
        bridge
            .complete_grant(
                t2,
                Z80TStateInput {
                    wait_observation: Some(wait_t2),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let tw = grant_unconstrained_with_read_effect(&mut bridge, effect);
        let wait_tw = bridge
            .record_wait_sample(tw, 1, WaitSource::Fixture, false)
            .unwrap();
        bridge
            .complete_grant(
                tw,
                Z80TStateInput {
                    wait_observation: Some(wait_tw),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let t3 = grant_unconstrained_with_read_effect(&mut bridge, effect);
        let mut device_state = 0_u8;
        let sample = bridge
            .sample_read_staged(t3, &mut device_state, 0x5001, |staged| {
                *staged += 1;
                Ok::<u64, ()>(0xE0)
            })
            .unwrap();
        let retry = bridge
            .sample_read_staged(t3, &mut device_state, 0x5001, |staged| {
                *staged += 1;
                Ok::<u64, ()>(0x00)
            })
            .unwrap();
        assert_eq!(sample, retry);
        assert_eq!(sample.value(), 0xE0);
        assert_eq!(device_state, 1);
        bridge
            .complete_grant(
                t3,
                Z80TStateInput {
                    io_sample: Some(sample),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();
        assert_eq!(bridge.cpu().registers().a, 0xE0);
        assert_eq!(bridge.acknowledge_instruction_boundary(), Ok(0xDB));
    }

    #[test]
    fn io_read_without_matching_capability_blocks_before_plan_or_clock_mutation() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        execute_m1(&mut bridge, 0xDB);
        execute_immediate_operand(&mut bridge, 0xBE);
        let action = bridge.cpu().next_action().unwrap();
        let port_address = match action {
            Z80Action::IoRead(pins) if pins.phase == IoCyclePhase::T1 => pins.port_address,
            other => panic!("expected IoRead T1, got {other:?}"),
        };
        let before_time = bridge.current_time();
        let before_cycles = bridge.clock().total_cycles();
        let before_adapter = bridge.adapter().snapshot();

        assert_eq!(
            bridge.grant_next_tstate(MachineTime::from_ticks(u128::MAX)),
            Ok(GrantDecision::BlockedIoReadAuthorization { port_address })
        );
        assert_eq!(bridge.current_time(), before_time);
        assert_eq!(bridge.clock().total_cycles(), before_cycles);
        assert_eq!(bridge.adapter().snapshot(), before_adapter);
        assert_eq!(bridge.cpu().next_action().unwrap(), action);
        assert!(!bridge.is_faulted());

        let identity = bridge.adapter().snapshot();
        let mismatched = io_read_authorization(
            identity.owner,
            identity.generation,
            port_address ^ 1,
            IoReadEffectDisposition::NoStateMutation,
        );
        assert_eq!(
            bridge.grant_next_tstate_with_io_read_authorization(
                AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
                Some(mismatched),
            ),
            Ok(GrantDecision::BlockedIoReadAuthorization { port_address })
        );
        assert_eq!(bridge.current_time(), before_time);
        assert_eq!(bridge.clock().total_cycles(), before_cycles);
        assert_eq!(bridge.adapter().snapshot(), before_adapter);
        assert_eq!(bridge.cpu().next_action().unwrap(), action);
        assert!(!bridge.is_faulted());
    }

    #[test]
    fn out_immediate_a_requires_typed_authorization_before_advancing_time() {
        let initial = Z80Registers {
            pc: 0x5000,
            a: 0x66,
            ..Z80Registers::default()
        };
        let clock = ClockDomain::new(ClockRatio::new(1, 3).unwrap(), MachineTime::ZERO);
        let cpu = Z80::new_with_identity(initial, 0x5A, 1);
        let adapter = sun_z80_bus_adapter::Z80BusAdapter::new(0x5A, 1);
        let mut bridge = Z80ChronosBridge::new(clock, cpu, adapter);
        bridge.begin_instruction().unwrap();

        execute_m1(&mut bridge, 0xD3);
        execute_immediate_operand(&mut bridge, 0xBE);
        let before_block = bridge.current_time();
        assert_eq!(
            bridge
                .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
                .unwrap(),
            GrantDecision::BlockedIoWriteBoundary {
                port_address: 0x66BE
            }
        );
        assert_eq!(bridge.current_time(), before_block);
        assert_eq!(bridge.clock().total_cycles(), 7);

        let invalid_authorizations = [
            io_write_authorization(0x99, 0x66BE),
            io_write_authorization(0x5A, 0x66BF),
        ];
        for authorization in invalid_authorizations {
            let invalid = CommitPlan {
                marker_id: 0,
                boundary: BusBoundary::IoWriteOperationCompletion,
                evidence: EvidenceClass::Observation,
                authorization: Some(authorization),
            };
            assert_eq!(
                bridge.grant_next_tstate_with_io_write_commit_plan(
                    AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
                    Some(invalid),
                ),
                Err(BridgeError::InvalidIoWriteCommitPlan)
            );
            assert_eq!(bridge.current_time(), before_block);
            assert_eq!(bridge.clock().total_cycles(), 7);
            assert!(matches!(
                bridge.cpu().next_action().unwrap(),
                Z80Action::IoWrite(pins)
                    if pins.phase == IoCyclePhase::T1 && pins.port_address == 0x66BE
            ));
        }

        let plan = CommitPlan {
            marker_id: 0,
            boundary: BusBoundary::IoWriteOperationCompletion,
            evidence: EvidenceClass::Observation,
            authorization: Some(io_write_authorization(0x5A, 0x66BE)),
        };
        let t1 = match bridge
            .grant_next_tstate_with_io_write_commit_plan(
                AdvanceConstraints::new(MachineTime::from_ticks(u128::MAX)),
                Some(plan),
            )
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected I/O write T1 grant, got {other:?}"),
        };
        assert!(matches!(
            t1.action(),
            Z80Action::IoWrite(pins)
                if pins.phase == IoCyclePhase::T1
                    && pins.port_address == 0x66BE
                    && pins.data == 0x66
        ));
        bridge
            .complete_grant(t1, Z80TStateInput::default())
            .unwrap();

        let t2 = grant_unconstrained(&mut bridge);
        let wait_t2 = bridge
            .record_wait_sample(t2, 0, WaitSource::Fixture, false)
            .unwrap();
        bridge
            .complete_grant(
                t2,
                Z80TStateInput {
                    wait_observation: Some(wait_t2),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let tw = grant_unconstrained(&mut bridge);
        assert!(matches!(
            tw.action(),
            Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::TwAutomatic
        ));
        let wait_tw = bridge
            .record_wait_sample(tw, 1, WaitSource::Fixture, false)
            .unwrap();
        bridge
            .complete_grant(
                tw,
                Z80TStateInput {
                    wait_observation: Some(wait_tw),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let t3 = grant_unconstrained(&mut bridge);
        assert!(matches!(
            t3.action(),
            Z80Action::IoWrite(pins) if pins.phase == IoCyclePhase::T3 && pins.device_commit_pending
        ));
        let effects = Cell::new(0_u8);
        let receipt = bridge
            .commit_io_write(t3, plan.boundary, 0x6601, || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            })
            .unwrap();
        let retry = bridge
            .commit_io_write(t3, plan.boundary, 0x6601, || {
                effects.set(effects.get() + 1);
                Ok::<(), ()>(())
            })
            .unwrap();
        assert_eq!(receipt, retry);
        assert_eq!(effects.get(), 1);
        bridge
            .complete_grant(
                t3,
                Z80TStateInput {
                    io_commit: Some(receipt),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        assert_eq!(bridge.acknowledge_instruction_boundary(), Ok(0xD3));
        assert_eq!(bridge.cpu().registers().a, 0x66);
        assert_eq!(bridge.cpu().registers().pc, 0x5002);
        assert_eq!(bridge.clock().total_cycles(), 11);
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(33));
        assert_eq!(effects.get(), 1);
        assert!(!bridge.adapter().has_pending_transaction());
    }

    #[test]
    fn wait_assertion_and_tw_release_preserve_transaction_identity() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();

        let t1 = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        bridge
            .complete_grant(t1, Z80TStateInput::default())
            .unwrap();

        let t2 = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        let key = t2.transaction_key().unwrap();
        let asserted = bridge
            .record_wait_sample(t2, 0, WaitSource::External, true)
            .unwrap();
        bridge
            .complete_grant(
                t2,
                Z80TStateInput {
                    wait_observation: Some(asserted),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        let tw = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        assert_eq!(tw.transaction_key(), Some(key));
        let released = bridge
            .record_wait_sample(tw, 1, WaitSource::External, false)
            .unwrap();
        bridge
            .complete_grant(
                tw,
                Z80TStateInput {
                    wait_observation: Some(released),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T3
        ));
    }

    #[test]
    fn deadline_at_next_edge_stops_before_cpu_grant_and_releases_same_edge() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        let deadline = OwnedDeadline {
            identity: TemporalIdentity {
                owner: 10,
                id: 20,
                generation: 1,
            },
            at: MachineTime::from_ticks(3),
        };
        let constrained =
            AdvanceConstraints::new(MachineTime::from_ticks(3)).with_deadline(deadline);

        let first = bridge
            .grant_next_tstate_with_constraints(constrained)
            .unwrap();
        let plan = match first {
            GrantDecision::StoppedAtEndpoint { at, plan } => {
                assert_eq!(at, MachineTime::from_ticks(3));
                plan
            }
            other => panic!("expected endpoint stop, got {other:?}"),
        };
        assert_eq!(plan.limiting_deadline(), Some(deadline.identity));
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(3));
        assert_eq!(bridge.clock().total_cycles(), 1);
        assert!(!bridge.adapter().has_pending_transaction());
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T1
        ));

        // The obligation is still present: retrying must not advance time.
        assert!(matches!(
            bridge
                .grant_next_tstate_with_constraints(constrained)
                .unwrap(),
            GrantDecision::StoppedAtEndpoint { .. }
        ));
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(3));
        assert_eq!(bridge.clock().total_cycles(), 1);

        // Once the owner removes the resolved deadline, the same edge is
        // granted without another clock advance.
        let released = bridge
            .grant_next_tstate_with_constraints(AdvanceConstraints::new(MachineTime::from_ticks(3)))
            .unwrap();
        let grant = match released {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected released edge, got {other:?}"),
        };
        assert_eq!(grant.at(), MachineTime::from_ticks(3));
        assert!(matches!(
            grant.action(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T1
        ));
        assert_eq!(bridge.clock().total_cycles(), 1);
        bridge
            .complete_grant(grant, Z80TStateInput::default())
            .unwrap();
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(3));
        assert_eq!(bridge.clock().total_cycles(), 1);
    }

    #[test]
    fn tied_endpoint_obligations_are_preserved_without_precedence() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        let deadline = TemporalIdentity {
            owner: 1,
            id: 2,
            generation: 3,
        };
        let external = TemporalIdentity {
            owner: 4,
            id: 5,
            generation: 6,
        };
        let causal = TemporalIdentity {
            owner: 7,
            id: 8,
            generation: 9,
        };
        let constraints = AdvanceConstraints::new(MachineTime::from_ticks(3))
            .with_deadline(OwnedDeadline {
                identity: deadline,
                at: MachineTime::from_ticks(3),
            })
            .with_external_boundary(OwnedBoundary {
                identity: external,
                at: MachineTime::from_ticks(3),
            })
            .with_causal_limit(OwnedBoundary {
                identity: causal,
                at: MachineTime::from_ticks(3),
            });

        let decision = bridge
            .grant_next_tstate_with_constraints(constraints)
            .unwrap();
        let plan = match decision {
            GrantDecision::StoppedAtEndpoint { plan, .. } => plan,
            other => panic!("expected endpoint stop, got {other:?}"),
        };
        let sources = plan.limiting_sources();
        assert!(sources.contains(LimitSource::AutonomousDeadline));
        assert!(sources.contains(LimitSource::ExternalBoundary));
        assert!(sources.contains(LimitSource::CausalLimit));
        assert_eq!(plan.limiting_deadline(), Some(deadline));
        assert_eq!(plan.limiting_external_boundary(), Some(external));
        assert_eq!(plan.limiting_causal_boundary(), Some(causal));
        assert_eq!(bridge.clock().total_cycles(), 1);
        assert!(!bridge.adapter().has_pending_transaction());
    }

    #[test]
    fn external_boundary_before_edge_stops_without_consuming_cpu_cycle() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        let boundary = OwnedBoundary {
            identity: TemporalIdentity {
                owner: 22,
                id: 23,
                generation: 1,
            },
            at: MachineTime::from_ticks(2),
        };
        let decision = bridge
            .grant_next_tstate_with_constraints(
                AdvanceConstraints::new(MachineTime::from_ticks(3))
                    .with_external_boundary(boundary),
            )
            .unwrap();
        assert!(matches!(
            decision,
            GrantDecision::StoppedAtBoundary { at, .. }
                if at == MachineTime::from_ticks(2)
        ));
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(2));
        assert_eq!(bridge.clock().total_cycles(), 0);
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T1
        ));

        let released = bridge
            .grant_next_tstate_with_constraints(AdvanceConstraints::new(MachineTime::from_ticks(3)))
            .unwrap();
        assert!(matches!(
            released,
            GrantDecision::Granted(grant) if grant.at() == MachineTime::from_ticks(3)
        ));
        assert_eq!(bridge.clock().total_cycles(), 1);
    }

    #[test]
    fn cpu_and_adapter_identity_must_match() {
        let ratio = ClockRatio::new(1, 3).unwrap();
        let clock = ClockDomain::new(ratio, MachineTime::ZERO);
        let cpu = Z80::new_with_identity(Z80Registers::default(), 1, 4);
        let adapter = sun_z80_bus_adapter::Z80BusAdapter::new(2, 4);
        let mut bridge = Z80ChronosBridge::new(clock, cpu, adapter);
        assert_eq!(
            bridge.begin_instruction(),
            Err(BridgeError::IdentityMismatch)
        );
    }

    #[test]
    fn completed_grant_cannot_be_reused() {
        let mut bridge = bridge(1, 3);
        bridge.begin_instruction().unwrap();
        let grant = match bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        {
            GrantDecision::Granted(grant) => grant,
            other => panic!("expected grant, got {other:?}"),
        };
        bridge
            .complete_grant(grant, Z80TStateInput::default())
            .unwrap();
        assert_eq!(
            bridge.complete_grant(grant, Z80TStateInput::default()),
            Err(BridgeError::StaleGrant)
        );
    }

    #[test]
    fn bridge_snapshot_round_trips_idle_state() {
        let bridge = bridge(1, 3);
        let snapshot = bridge.snapshot();

        assert_eq!(snapshot.version(), 2);
        assert!(
            ClockDomain::restore(snapshot.clock).is_ok(),
            "clock snapshot"
        );
        assert!(Z80::restore(snapshot.cpu).is_ok(), "CPU snapshot");
        assert!(
            sun_z80_bus_adapter::Z80BusAdapter::restore(snapshot.adapter).is_ok(),
            "adapter snapshot"
        );
        assert_eq!(snapshot.cpu.owner, snapshot.adapter.owner);
        assert_eq!(snapshot.cpu.generation, snapshot.adapter.generation);
        let restored = Z80ChronosBridge::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), snapshot);
    }

    #[test]
    fn bridge_snapshot_restores_pending_grant_and_adapter_transaction() {
        let mut original = bridge(1, 3);
        original.begin_instruction().unwrap();
        let grant = grant_unconstrained(&mut original);
        let snapshot = original.snapshot();

        assert!(snapshot.has_pending_grant());
        assert!(!snapshot.has_pending_endpoint());
        let mut restored = Z80ChronosBridge::restore(snapshot).unwrap();
        assert_eq!(restored.current_time(), grant.at());
        assert_eq!(restored.cpu().next_action().unwrap(), grant.action());
        assert_eq!(
            restored.adapter().snapshot().pending_key,
            grant.transaction_key()
        );

        restored
            .complete_grant(grant, Z80TStateInput::default())
            .unwrap();
        assert!(matches!(
            restored.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T2
        ));
    }

    #[test]
    fn bridge_snapshot_restores_pending_adapter_between_tstates() {
        let mut original = bridge(1, 3);
        original.begin_instruction().unwrap();
        let first = grant_unconstrained(&mut original);
        original
            .complete_grant(first, Z80TStateInput::default())
            .unwrap();

        let snapshot = original.snapshot();
        assert!(!snapshot.has_pending_grant());
        assert!(!snapshot.has_pending_endpoint());
        assert!(snapshot.adapter().pending_key.is_some());

        let mut restored = Z80ChronosBridge::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), snapshot);
        run_grant(&mut restored, u128::MAX, 0);
        assert!(matches!(
            restored.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T3
        ));
    }

    #[test]
    fn bridge_snapshot_restores_pending_endpoint_without_double_advancing() {
        let mut original = bridge(1, 3);
        original.begin_instruction().unwrap();
        let deadline = OwnedDeadline {
            identity: TemporalIdentity {
                owner: 10,
                id: 20,
                generation: 1,
            },
            at: MachineTime::from_ticks(3),
        };
        let constraints =
            AdvanceConstraints::new(MachineTime::from_ticks(3)).with_deadline(deadline);

        assert!(matches!(
            original
                .grant_next_tstate_with_constraints(constraints)
                .unwrap(),
            GrantDecision::StoppedAtEndpoint { .. }
        ));
        let snapshot = original.snapshot();
        assert!(!snapshot.has_pending_grant());
        assert!(snapshot.has_pending_endpoint());
        assert_eq!(snapshot.clock().total_cycles, 1);

        let mut restored = Z80ChronosBridge::restore(snapshot).unwrap();
        assert_eq!(restored.current_time(), MachineTime::from_ticks(3));
        assert_eq!(restored.clock().total_cycles(), 1);
        assert!(matches!(
            restored
                .grant_next_tstate_with_constraints(constraints)
                .unwrap(),
            GrantDecision::StoppedAtEndpoint { .. }
        ));
        assert_eq!(restored.clock().total_cycles(), 1);

        let released = restored
            .grant_next_tstate_with_constraints(AdvanceConstraints::new(MachineTime::from_ticks(3)))
            .unwrap();
        let GrantDecision::Granted(grant) = released else {
            panic!("expected the retained endpoint to release as one grant");
        };
        assert_eq!(grant.at(), MachineTime::from_ticks(3));
        assert_eq!(restored.clock().total_cycles(), 1);
        restored
            .complete_grant(grant, Z80TStateInput::default())
            .unwrap();
        assert_eq!(restored.clock().total_cycles(), 1);
    }

    #[test]
    fn bridge_snapshot_restore_preserves_tstate_partition_for_nop() {
        let mut uninterrupted = bridge(1, 3);
        let mut partitioned = bridge(1, 3);
        uninterrupted.begin_instruction().unwrap();
        partitioned.begin_instruction().unwrap();

        for _ in 0..4 {
            run_grant(&mut uninterrupted, u128::MAX, 0);
            run_grant(&mut partitioned, u128::MAX, 0);

            let cut = partitioned.snapshot();
            partitioned = Z80ChronosBridge::restore(cut).unwrap();
            assert_eq!(partitioned.snapshot(), uninterrupted.snapshot());
        }

        assert_eq!(
            uninterrupted.cpu().next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x00 }
        );
        assert_eq!(
            partitioned.cpu().next_action().unwrap(),
            Z80Action::InstructionBoundary { opcode: 0x00 }
        );
        uninterrupted.acknowledge_instruction_boundary().unwrap();
        partitioned.acknowledge_instruction_boundary().unwrap();
        assert_eq!(partitioned.snapshot(), uninterrupted.snapshot());
    }

    #[test]
    fn bridge_snapshot_restore_rejects_inconsistent_or_mismatched_state() {
        let mut original = bridge(1, 3);
        original.begin_instruction().unwrap();
        let _grant = grant_unconstrained(&mut original);
        let original_snapshot = original.snapshot();

        let mut missing_plan = original_snapshot;
        missing_plan.pending_plan = None;
        assert!(matches!(
            Z80ChronosBridge::restore(missing_plan),
            Err(BridgeError::SnapshotIncompatible)
        ));

        let mut wrong_version = original_snapshot;
        wrong_version.version = 1;
        assert!(matches!(
            Z80ChronosBridge::restore(wrong_version),
            Err(BridgeError::SnapshotIncompatible)
        ));

        let mut wrong_identity = original_snapshot;
        wrong_identity.adapter.owner = wrong_identity.adapter.owner.wrapping_add(1);
        assert!(matches!(
            Z80ChronosBridge::restore(wrong_identity),
            Err(BridgeError::SnapshotIncompatible)
        ));

        assert_eq!(original.snapshot(), original_snapshot);
    }

    #[test]
    fn bridge_snapshot_restores_pending_endpoint_with_open_adapter_transaction() {
        let mut original = bridge(1, 3);
        original.begin_instruction().unwrap();
        run_grant(&mut original, 3, 0);
        run_grant(&mut original, 6, 0);

        let deadline = OwnedDeadline {
            identity: TemporalIdentity {
                owner: 10,
                id: 21,
                generation: 1,
            },
            at: MachineTime::from_ticks(9),
        };
        let constraints =
            AdvanceConstraints::new(MachineTime::from_ticks(9)).with_deadline(deadline);
        assert!(matches!(
            original
                .grant_next_tstate_with_constraints(constraints)
                .unwrap(),
            GrantDecision::StoppedAtEndpoint { .. }
        ));

        let snapshot = original.snapshot();
        assert!(snapshot.has_pending_endpoint());
        assert!(!snapshot.has_pending_grant());
        assert!(snapshot.adapter().pending_key.is_some());

        let mut restored = Z80ChronosBridge::restore(snapshot).unwrap();
        assert_eq!(restored.snapshot(), snapshot);
        assert_eq!(restored.clock().total_cycles(), 3);
        assert!(matches!(
            restored
                .grant_next_tstate_with_constraints(constraints)
                .unwrap(),
            GrantDecision::StoppedAtEndpoint { .. }
        ));
        assert_eq!(restored.clock().total_cycles(), 3);

        let GrantDecision::Granted(grant) = restored
            .grant_next_tstate_with_constraints(AdvanceConstraints::new(MachineTime::from_ticks(9)))
            .unwrap()
        else {
            panic!("expected retained M1 T3 endpoint to release");
        };
        assert!(matches!(
            grant.action(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T3 && pins.opcode_sample
        ));
        let opcode_sample = restored.sample_read(grant, 0x00).unwrap();
        restored
            .complete_grant(
                grant,
                Z80TStateInput {
                    opcode_sample: Some(opcode_sample),
                    ..Z80TStateInput::default()
                },
            )
            .unwrap();

        assert!(matches!(
            restored.cpu().next_action().unwrap(),
            Z80Action::M1(pins) if pins.phase == M1Phase::T4
        ));
        assert_eq!(
            restored.adapter().snapshot().pending_key,
            snapshot.adapter().pending_key
        );
    }

    #[test]
    fn bridge_snapshot_restore_preserves_partition_for_immediate_and_jump_operands() {
        for (initial_pc, memory, expected_a, expected_pc) in [
            (0x2000, vec![(0x2000, 0x3E), (0x2001, 0x42)], 0x42, 0x2002),
            (
                0x2100,
                vec![(0x2100, 0xC3), (0x2101, 0x34), (0x2102, 0x12)],
                0x00,
                0x1234,
            ),
        ] {
            let registers = Z80Registers {
                pc: initial_pc,
                ..Z80Registers::default()
            };
            let mut uninterrupted = bridge_with_registers(1, 3, registers);
            let mut partitioned = bridge_with_registers(1, 3, registers);
            uninterrupted.begin_instruction().unwrap();
            partitioned.begin_instruction().unwrap();

            loop {
                let uninterrupted_action = uninterrupted.cpu().next_action().unwrap();
                assert_eq!(
                    partitioned.cpu().next_action().unwrap(),
                    uninterrupted_action
                );
                if matches!(uninterrupted_action, Z80Action::InstructionBoundary { .. }) {
                    break;
                }

                run_grant_with_memory(&mut uninterrupted, &memory);
                run_grant_with_memory(&mut partitioned, &memory);
                partitioned = Z80ChronosBridge::restore(partitioned.snapshot()).unwrap();
                assert_eq!(partitioned.snapshot(), uninterrupted.snapshot());
            }

            assert_eq!(uninterrupted.cpu().registers().a, expected_a);
            assert_eq!(partitioned.cpu().registers().a, expected_a);
            assert_eq!(uninterrupted.cpu().registers().pc, expected_pc);
            assert_eq!(partitioned.cpu().registers().pc, expected_pc);
            uninterrupted.acknowledge_instruction_boundary().unwrap();
            partitioned.acknowledge_instruction_boundary().unwrap();
            assert_eq!(partitioned.snapshot(), uninterrupted.snapshot());
        }
    }
    #[test]
    fn internal_tstate_batch_is_partition_invariant_at_safe_horizon() {
        let registers = Z80Registers {
            bc: 0x00FF,
            ..Z80Registers::default()
        };
        let mut whole = bridge_with_registers(1, 1, registers);
        whole.begin_instruction().unwrap();
        execute_m1(&mut whole, 0x03); // INC BC: M1 + two CPU-local internal T-states.

        let whole_batch = whole
            .preview_internal_tstate_batch(2, AdvanceConstraints::new(MachineTime::from_ticks(6)))
            .unwrap()
            .expect("both internal T-states fit the exact safe horizon");
        assert_eq!(whole_batch.tstates(), 2);
        whole.commit_internal_tstate_batch(whole_batch).unwrap();

        let mut partitioned = bridge_with_registers(1, 1, registers);
        partitioned.begin_instruction().unwrap();
        execute_m1(&mut partitioned, 0x03);

        let first_batch = partitioned
            .preview_internal_tstate_batch(2, AdvanceConstraints::new(MachineTime::from_ticks(5)))
            .unwrap()
            .expect("one internal T-state fits before the horizon");
        assert_eq!(first_batch.tstates(), 1);
        partitioned
            .commit_internal_tstate_batch(first_batch)
            .unwrap();
        assert_eq!(partitioned.current_time(), MachineTime::from_ticks(5));
        assert!(
            partitioned
                .preview_internal_tstate_batch(
                    1,
                    AdvanceConstraints::new(MachineTime::from_ticks(5)),
                )
                .unwrap()
                .is_none(),
            "the next T-state must remain pending beyond the closed horizon"
        );
        assert_eq!(
            partitioned
                .grant_next_tstate_with_constraints(AdvanceConstraints::new(
                    MachineTime::from_ticks(5),
                ))
                .unwrap(),
            GrantDecision::StoppedAtHorizon {
                at: MachineTime::from_ticks(5),
            }
        );

        let resumed = partitioned
            .preview_internal_tstate_batch(1, AdvanceConstraints::new(MachineTime::from_ticks(6)))
            .unwrap()
            .expect("the same cursor resumes after the horizon advances");
        assert_eq!(resumed.tstates(), 1);
        partitioned.commit_internal_tstate_batch(resumed).unwrap();

        assert_eq!(whole.snapshot(), partitioned.snapshot());
        assert_eq!(whole.cpu().registers().bc, 0x0100);
        assert_eq!(whole.current_time(), MachineTime::from_ticks(6));
    }

    #[test]
    fn internal_batch_never_consumes_a_memory_bus_action() {
        let mut bridge = bridge(1, 1);
        bridge.begin_instruction().unwrap();
        execute_m1(&mut bridge, 0x7E); // LD A,(HL) requires a real memory-read cycle.
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::MemoryRead(_)
        ));
        assert!(
            bridge
                .preview_internal_tstate_batch(
                    16,
                    AdvanceConstraints::new(MachineTime::from_ticks(100)),
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(4));
    }

    #[test]
    fn stale_internal_batch_does_not_advance_the_common_clock() {
        let mut bridge = bridge_with_registers(1, 1, Z80Registers::default());
        bridge.begin_instruction().unwrap();
        execute_m1(&mut bridge, 0x03);
        let batch = bridge
            .preview_internal_tstate_batch(2, AdvanceConstraints::new(MachineTime::from_ticks(6)))
            .unwrap()
            .unwrap();

        // The core token rejects stale CPU state directly; the bridge also
        // rejects it before committing the paired common-time clock preview.
        let mut cpu = *bridge.cpu();
        let cpu_batch = cpu.preview_internal_tstate_batch(2).unwrap().unwrap();
        cpu.set_interrupt_lines(true, false);
        assert_eq!(
            cpu.commit_internal_tstate_batch(cpu_batch),
            Err(sun_z80_core::Z80Error::StaleInternalBatch)
        );

        bridge.set_interrupt_lines(true, false);
        assert_eq!(
            bridge.commit_internal_tstate_batch(batch),
            Err(BridgeError::StaleGrant)
        );
        assert_eq!(bridge.current_time(), MachineTime::from_ticks(4));
        assert!(matches!(
            bridge.cpu().next_action().unwrap(),
            Z80Action::InternalTState { .. }
        ));
    }
    #[test]
    fn internal_batch_never_crosses_deadline_external_or_causal_endpoint() {
        let identity = sun_chronos_coordinator::TemporalIdentity {
            owner: 7,
            id: 11,
            generation: 1,
        };
        let boundary = MachineTime::from_ticks(5);
        let constraints = [
            AdvanceConstraints::new(MachineTime::from_ticks(6)).with_deadline(
                sun_chronos_coordinator::OwnedDeadline {
                    identity,
                    at: boundary,
                },
            ),
            AdvanceConstraints::new(MachineTime::from_ticks(6)).with_external_boundary(
                sun_chronos_coordinator::OwnedBoundary {
                    identity,
                    at: boundary,
                },
            ),
            AdvanceConstraints::new(MachineTime::from_ticks(6)).with_causal_limit(
                sun_chronos_coordinator::OwnedBoundary {
                    identity,
                    at: boundary,
                },
            ),
        ];

        for constraint in constraints {
            let mut bridge = bridge(1, 1);
            bridge.begin_instruction().unwrap();
            execute_m1(&mut bridge, 0x03);
            let before = bridge.snapshot();
            assert!(
                bridge
                    .preview_internal_tstate_batch(2, constraint)
                    .unwrap()
                    .is_none(),
                "an owned endpoint at T5 must not be consumed by a CPU-local batch"
            );
            assert_eq!(bridge.snapshot(), before);
            assert_eq!(bridge.current_time(), MachineTime::from_ticks(4));
        }
    }
}

#[cfg(test)]
mod reset_tests {
    use super::*;

    fn bridge() -> Z80ChronosBridge {
        let clock = ClockDomain::new(
            sun_chronos_time::ClockRatio::new(1, 1).unwrap(),
            MachineTime::ZERO,
        );
        let cpu = Z80::new_with_identity(sun_z80_core::Z80Registers::default(), 7, 4);
        Z80ChronosBridge::new(clock, cpu, Z80BusAdapter::new(7, 4))
    }

    #[test]
    fn reset_fences_pending_grant_and_transaction_without_rewinding_chronos() {
        let mut bridge = bridge();
        bridge.begin_instruction().unwrap();
        let GrantDecision::Granted(grant) = bridge
            .grant_next_tstate(MachineTime::from_ticks(u128::MAX))
            .unwrap()
        else {
            panic!("expected first M1 T-state grant");
        };
        let reset_at = bridge.current_time();
        let old_key = grant.transaction_key();

        let receipt = bridge
            .reset_cpu(Z80ResetPolicy::unknown_extension_state())
            .unwrap();

        assert_eq!(receipt.old_generation, 4);
        assert_eq!(receipt.new_generation, 5);
        assert_eq!(receipt.reset_at, reset_at);
        assert_eq!(receipt.cancelled_grant_id, Some(grant.id()));
        assert_eq!(receipt.cancelled_transaction_key, old_key);
        assert_eq!(receipt.reset_hold_tstates, 3);
        assert_eq!(bridge.current_time(), reset_at);

        let snapshot = bridge.snapshot();
        assert_eq!(snapshot.cpu().generation, 5);
        assert_eq!(snapshot.adapter().generation, 5);
        assert!(!snapshot.has_pending_grant());
        assert_eq!(
            snapshot.cpu().execution,
            Z80ExecutionSnapshot::ResetHold {
                remaining_tstates: 3,
            }
        );
    }

    #[test]
    fn reset_fails_closed_at_pending_device_endpoint_without_mutation() {
        let mut bridge = bridge();
        bridge.begin_instruction().unwrap();
        let action = bridge.cpu.next_action().unwrap();
        bridge.pending_endpoint = Some(PendingEndpoint {
            at: bridge.current_time(),
            action,
            io_write_commit_plan: None,
            io_read_authorization: None,
            interrupt_ack_authorization: None,
        });
        let before = bridge.snapshot();

        assert_eq!(
            bridge.reset_cpu(Z80ResetPolicy::unknown_extension_state()),
            Err(BridgeError::ResetBlockedPendingEndpoint)
        );
        assert_eq!(bridge.snapshot(), before);
    }

    #[test]
    fn bridge_uninterrupted_vs_partitioned_wait_and_snapshot_equivalence() {
        // Mixed BASE / ED (including reserved ED CB) / DD / CB program.
        let program: &[u8] = &[
            0x3E, 0x15, // LD A, 0x15
            0x06, 0x02, // LD B, 2
            0x21, 0x00, 0xC0, // LD HL, 0xC000
            0x77, // LD (HL), A
            0xED, 0xCB, // reserved ED CB (8T NOP)
            0xCB, 0x00, // RLC B
            0xDD, 0x21, 0x04, 0xC0, // LD IX, 0xC004
            0xDD, 0x36, 0x01, 0xA5, // LD (IX+1), 0xA5
            0x10, 0xFE, // DJNZ -2 (loops until B == 0)
            0x00, // NOP
        ];
        let start_pc = 0x0100u16;
        let end_pc = start_pc + program.len() as u16;

        let make_bridge = || {
            let clock = ClockDomain::new(
                sun_chronos_time::ClockRatio::new(1, 1).unwrap(),
                MachineTime::ZERO,
            );
            let cpu = Z80::new_with_identity_and_architectural_state(
                sun_z80_core::Z80Registers {
                    pc: start_pc,
                    sp: 0xDFF0,
                    r: 0x80,
                    ..sun_z80_core::Z80Registers::default()
                },
                sun_z80_core::Z80ArchitecturalState::synthetic_zeroed(),
                7,
                1,
            );
            Z80ChronosBridge::new(clock, cpu, Z80BusAdapter::new(7, 1))
        };

        // Run 1: Continuous uninterrupted fast-path execution.
        let mut ram_fast = [0u8; 65536];
        ram_fast[usize::from(start_pc)..usize::from(end_pc)].copy_from_slice(program);
        let mut bridge_fast = make_bridge();
        let big_horizon = AdvanceConstraints::new(MachineTime::from_ticks(1_000_000));
        while bridge_fast.cpu.registers().pc != end_pc {
            bridge_fast.begin_instruction().unwrap();
            loop {
                match bridge_fast.cpu.next_action().unwrap() {
                    Z80Action::M1(pins) if pins.phase == M1Phase::T1 => {
                        let byte = ram_fast[usize::from(pins.address)];
                        let executed = bridge_fast
                            .try_execute_uninterrupted_m1(
                                pins.transaction_id,
                                pins.address,
                                WaitSource::Fixture,
                                byte,
                                big_horizon,
                                |_| Ok::<(), ()>(()),
                            )
                            .unwrap()
                            .unwrap();
                        assert!(executed);
                    }
                    Z80Action::MemoryRead(pins)
                        if bridge_fast.cpu.is_three_tstate_memory_read_t1() =>
                    {
                        let byte = ram_fast[usize::from(pins.address)];
                        let executed = bridge_fast
                            .try_execute_uninterrupted_memory_read(
                                pins.transaction_id,
                                pins.address,
                                WaitSource::Fixture,
                                byte,
                                big_horizon,
                                |_| Ok::<(), ()>(()),
                            )
                            .unwrap()
                            .unwrap();
                        assert!(executed);
                    }
                    Z80Action::MemoryWrite(pins) if pins.phase == MemoryWritePhase::T1 => {
                        let executed = bridge_fast
                            .try_execute_uninterrupted_memory_write_infallible(
                                pins.transaction_id,
                                pins.address,
                                pins.data,
                                pins.transaction_id,
                                WaitSource::Fixture,
                                big_horizon,
                                |_| Ok::<(), ()>(()),
                                || {
                                    ram_fast[usize::from(pins.address)] = pins.data;
                                },
                            )
                            .unwrap()
                            .unwrap();
                        assert!(executed);
                    }
                    Z80Action::InstructionBoundary { .. } => {
                        bridge_fast.acknowledge_instruction_boundary().unwrap();
                        break;
                    }
                    _ => {
                        let GrantDecision::Granted(grant) = bridge_fast
                            .grant_next_tstate(MachineTime::from_ticks(1_000_000))
                            .unwrap()
                        else {
                            panic!("expected grant");
                        };
                        bridge_fast
                            .complete_grant(grant, Z80TStateInput::default())
                            .unwrap();
                    }
                }
            }
        }

        // Run 2: Partitioned 1-T-state-horizon stepped execution with snapshot/restore
        // every 7 T-states, and Run 3: stepped execution with injected external WAITs.
        let run_stepped = |inject_wait: bool| {
            let mut ram = [0u8; 65536];
            ram[usize::from(start_pc)..usize::from(end_pc)].copy_from_slice(program);
            let mut br = make_bridge();
            let mut wait_tstates = 0u64;
            let mut step_counter = 0u64;
            let mut wait_sample_counts = std::collections::HashMap::<TransactionKey, u32>::new();

            while br.cpu.registers().pc != end_pc {
                br.begin_instruction().unwrap();
                loop {
                    if matches!(
                        br.cpu.next_action().unwrap(),
                        Z80Action::InstructionBoundary { .. }
                    ) {
                        br.acknowledge_instruction_boundary().unwrap();
                        break;
                    }
                    let next_horizon = MachineTime::from_ticks(br.current_time().ticks() + 1);
                    let GrantDecision::Granted(grant) = br.grant_next_tstate(next_horizon).unwrap()
                    else {
                        panic!("expected 1-T-state grant");
                    };
                    let input = match grant.action() {
                        Z80Action::M1(pins) => match pins.phase {
                            M1Phase::T1 | M1Phase::T4 => Z80TStateInput::default(),
                            M1Phase::T2 | M1Phase::Wait => {
                                let k = grant.transaction_key().unwrap();
                                let sid = *wait_sample_counts.get(&k).unwrap_or(&0);
                                wait_sample_counts.insert(k, sid + 1);
                                let assert_wait = inject_wait && pins.phase == M1Phase::T2;
                                if assert_wait {
                                    wait_tstates += 1;
                                }
                                let obs = br
                                    .record_wait_sample(
                                        grant,
                                        sid,
                                        WaitSource::Fixture,
                                        assert_wait,
                                    )
                                    .unwrap();
                                Z80TStateInput {
                                    wait_observation: Some(obs),
                                    ..Z80TStateInput::default()
                                }
                            }
                            M1Phase::T3 => {
                                let sample = br
                                    .sample_read(grant, ram[usize::from(pins.address)])
                                    .unwrap();
                                Z80TStateInput {
                                    opcode_sample: Some(sample),
                                    ..Z80TStateInput::default()
                                }
                            }
                        },
                        Z80Action::MemoryRead(pins) => match pins.phase {
                            MemoryReadPhase::T1 | MemoryReadPhase::T4 => Z80TStateInput::default(),
                            MemoryReadPhase::T2 | MemoryReadPhase::Wait => {
                                let k = grant.transaction_key().unwrap();
                                let sid = *wait_sample_counts.get(&k).unwrap_or(&0);
                                wait_sample_counts.insert(k, sid + 1);
                                let assert_wait = inject_wait && pins.phase == MemoryReadPhase::T2;
                                if assert_wait {
                                    wait_tstates += 1;
                                }
                                let obs = br
                                    .record_wait_sample(
                                        grant,
                                        sid,
                                        WaitSource::Fixture,
                                        assert_wait,
                                    )
                                    .unwrap();
                                Z80TStateInput {
                                    wait_observation: Some(obs),
                                    ..Z80TStateInput::default()
                                }
                            }
                            MemoryReadPhase::T3 => {
                                let sample = br
                                    .sample_read(grant, ram[usize::from(pins.address)])
                                    .unwrap();
                                Z80TStateInput {
                                    memory_sample: Some(sample),
                                    ..Z80TStateInput::default()
                                }
                            }
                        },
                        Z80Action::MemoryWrite(pins) => match pins.phase {
                            MemoryWritePhase::T1 => Z80TStateInput::default(),
                            MemoryWritePhase::T2 | MemoryWritePhase::Wait => {
                                let k = grant.transaction_key().unwrap();
                                let sid = *wait_sample_counts.get(&k).unwrap_or(&0);
                                wait_sample_counts.insert(k, sid + 1);
                                let assert_wait = inject_wait && pins.phase == MemoryWritePhase::T2;
                                if assert_wait {
                                    wait_tstates += 1;
                                }
                                let obs = br
                                    .record_wait_sample(
                                        grant,
                                        sid,
                                        WaitSource::Fixture,
                                        assert_wait,
                                    )
                                    .unwrap();
                                Z80TStateInput {
                                    wait_observation: Some(obs),
                                    ..Z80TStateInput::default()
                                }
                            }
                            MemoryWritePhase::T3 => {
                                let receipt = br
                                    .commit_write_infallible(grant, pins.transaction_id, || {
                                        ram[usize::from(pins.address)] = pins.data;
                                    })
                                    .unwrap();
                                Z80TStateInput {
                                    memory_commit: Some(receipt),
                                    ..Z80TStateInput::default()
                                }
                            }
                        },
                        Z80Action::InternalTState { .. } | Z80Action::NmiInternalTState { .. } => {
                            Z80TStateInput::default()
                        }
                        other => panic!("unexpected action: {other:?}"),
                    };
                    br.complete_grant(grant, input).unwrap();
                    step_counter += 1;
                    if step_counter.is_multiple_of(7) {
                        let snap = br.snapshot();
                        br = Z80ChronosBridge::restore(snap).unwrap();
                    }
                }
            }
            (br, ram, wait_tstates)
        };

        let (bridge_stepped, ram_stepped, _) = run_stepped(false);
        let (bridge_wait, ram_wait, wait_tstates) = run_stepped(true);

        assert_eq!(bridge_fast.current_time(), bridge_stepped.current_time());
        assert_eq!(bridge_fast.cpu.registers(), bridge_stepped.cpu.registers());
        assert_eq!(
            bridge_fast.cpu.architectural_state(),
            bridge_stepped.cpu.architectural_state()
        );
        assert_eq!(ram_fast, ram_stepped);

        assert!(wait_tstates > 0);
        assert_eq!(
            bridge_wait.current_time().ticks(),
            bridge_stepped.current_time().ticks() + u128::from(wait_tstates)
        );
        assert_eq!(bridge_wait.cpu.registers(), bridge_stepped.cpu.registers());
        assert_eq!(
            bridge_wait.cpu.architectural_state(),
            bridge_stepped.cpu.architectural_state()
        );
        assert_eq!(ram_wait, ram_stepped);
    }
}
