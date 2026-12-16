//! Owner-managed deadline lifecycle primitives.
//!
//! This module owns deadline identity and lifecycle only. It deliberately does
//! not choose an agenda, select the next timestamp, compute A(E), close a
//! watermark, or infer physical ordering for simultaneous non-commutative
//! effects. The admission/watermark layer issues the private proof tokens used
//! by cancellation and claim operations.

use core::fmt;

use crate::{OwnedDeadline, TemporalIdentity};
use sun_chronos_time::MachineTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadlineStatus {
    Scheduled,
    CancelPending,
    Cancelled,
    Superseded,
    Claimed,
    Dispatched,
    Completed,
    Failed,
}

impl DeadlineStatus {
    const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Cancelled | Self::Superseded | Self::Completed | Self::Failed
        )
    }

    const fn is_active(self) -> bool {
        !self.is_terminal()
    }
}

/// Owner-supplied metadata. The effect itself remains owned by the device;
/// CHRONOS carries only its stable identity and temporal descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadlineRegistration {
    pub deadline: OwnedDeadline,
    pub microstep: u32,
    pub commutative: bool,
}

impl DeadlineRegistration {
    pub const fn new(deadline: OwnedDeadline) -> Self {
        Self {
            deadline,
            microstep: 0,
            commutative: false,
        }
    }

    pub const fn with_microstep(mut self, microstep: u32) -> Self {
        self.microstep = microstep;
        self
    }

    pub const fn commutative(mut self, commutative: bool) -> Self {
        self.commutative = commutative;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadlineError {
    InvalidDescriptor,
    GenerationNotIncreasing,
    ActiveGenerationExists,
    UnknownGeneration,
    OwnerMismatch,
    LateCancellation,
    LateInput,
    IndeterminateCausalOrder,
    PendingCancellation,
    PendingEarlierMicrostep,
    PendingEarlierDeadline,
    NoDeadlineAtInstant,
    NonCommutativeSimultaneousTie,
    InvalidTransition,
    MicrostepLimitExceeded,
    CapacityExceeded,
    AllocationFailed,
    InvalidSnapshot,
}

impl fmt::Display for DeadlineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DeadlineError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DeadlineRecord {
    registration: DeadlineRegistration,
    status: DeadlineStatus,
    failure_code: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CancellationRecord {
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
}

/// Admission proof created only by the coordinator's A(E)/cancellation
/// admission layer. A device cannot manufacture an admitted cancellation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmittedCancellation {
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
}

impl AdmittedCancellation {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "production construction remains staged until verified operation-specific token issuance"
        )
    )]
    pub(crate) const fn new(
        identity: TemporalIdentity,
        at: MachineTime,
        microstep: Option<u32>,
    ) -> Self {
        Self {
            identity,
            at,
            microstep,
        }
    }
}

/// Admission proof for replacing one exact deadline generation.
/// This is deliberately distinct from cancellation authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmittedReplacement {
    identity: TemporalIdentity,
    at: MachineTime,
    microstep: Option<u32>,
}

impl AdmittedReplacement {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "production construction remains staged until verified operation-specific token issuance"
        )
    )]
    pub(crate) const fn new(
        identity: TemporalIdentity,
        at: MachineTime,
        microstep: Option<u32>,
    ) -> Self {
        Self {
            identity,
            at,
            microstep,
        }
    }
}

/// Opaque permission from the admission layer to claim one exact causal instant.
/// It is not a closed watermark: the admission layer may close W only after all
/// due claims and cancellation arbitrations through its target are complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaimPermit {
    at: MachineTime,
}

impl ClaimPermit {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the owner-managed admission layer is the next implementation slice"
        )
    )]
    pub(crate) const fn new(at: MachineTime) -> Self {
        Self { at }
    }

    pub const fn at(self) -> MachineTime {
        self.at
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimedDeadlines {
    at: MachineTime,
    microstep: u32,
    identities: Vec<TemporalIdentity>,
}

impl ClaimedDeadlines {
    pub const fn at(&self) -> MachineTime {
        self.at
    }

    /// Identities are in canonical serialization order only. This order does
    /// not assert physical precedence between simultaneous effects.
    pub const fn microstep(&self) -> u32 {
        self.microstep
    }

    pub fn identities(&self) -> &[TemporalIdentity] {
        &self.identities
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchResult {
    Dispatched,
    AlreadyDispatched,
    StaleIgnored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionResult {
    Completed,
    AlreadyCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationResult {
    PendingArbitration,
    AlreadyPending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadlineView {
    pub registration: DeadlineRegistration,
    pub status: DeadlineStatus,
    pub failure_code: Option<u16>,
}

/// Serializable lifecycle state. Its fields remain private so restore always
/// passes through structural validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadlineSnapshot {
    records: Vec<DeadlineRecord>,
    cancellations: Vec<CancellationRecord>,
    max_deadlines: usize,
    max_cancellations: usize,
    max_microsteps: u32,
}

#[derive(Debug)]
pub struct DeadlineBook {
    records: Vec<DeadlineRecord>,
    cancellations: Vec<CancellationRecord>,
    max_deadlines: usize,
    max_cancellations: usize,
    max_microsteps: u32,
}

impl DeadlineBook {
    pub fn new(max_deadlines: usize, max_cancellations: usize, max_microsteps: u32) -> Self {
        Self {
            records: Vec::new(),
            cancellations: Vec::new(),
            max_deadlines,
            max_cancellations,
            max_microsteps,
        }
    }

    #[cfg(test)]
    fn publish(&mut self, registration: DeadlineRegistration) -> Result<(), DeadlineError> {
        let identity = registration.deadline.identity;
        if registration.microstep > self.max_microsteps {
            return Err(DeadlineError::MicrostepLimitExceeded);
        }
        if self
            .records
            .iter()
            .any(|record| record.registration.deadline.identity == identity)
        {
            return Err(DeadlineError::InvalidDescriptor);
        }

        let mut highest_generation = None;
        let mut active_generation_exists = false;
        for record in &self.records {
            let prior = record.registration.deadline.identity;
            if prior.owner == identity.owner && prior.id == identity.id {
                highest_generation =
                    Some(highest_generation.map_or(prior.generation, |current: u64| {
                        current.max(prior.generation)
                    }));
                active_generation_exists |= record.status.is_active();
            }
        }
        // Reject stale/replayed generations before reporting a live predecessor.
        // A caller cannot use an active generation to mask a non-monotonic request.
        if highest_generation.is_some_and(|highest| identity.generation <= highest) {
            return Err(DeadlineError::GenerationNotIncreasing);
        }
        if active_generation_exists {
            return Err(DeadlineError::ActiveGenerationExists);
        }
        if self.records.len() >= self.max_deadlines {
            return Err(DeadlineError::CapacityExceeded);
        }
        self.records
            .try_reserve(1)
            .map_err(|_| DeadlineError::AllocationFailed)?;
        self.records.push(DeadlineRecord {
            registration,
            status: DeadlineStatus::Scheduled,
            failure_code: None,
        });
        Ok(())
    }

    /// Test-only fixture path. Production callers must not bypass admission.
    #[cfg(test)]
    pub(crate) fn publish_for_test(
        &mut self,
        registration: DeadlineRegistration,
    ) -> Result<(), DeadlineError> {
        self.publish(registration)
    }

    /// Records a cancellation already admitted by the global causal-admission
    /// layer. This method does not calculate A(E) or inspect participant progress.
    pub fn request_cancel(
        &mut self,
        request: AdmittedCancellation,
    ) -> Result<CancellationResult, DeadlineError> {
        let index = self
            .records
            .iter()
            .position(|record| record.registration.deadline.identity == request.identity)
            .ok_or(DeadlineError::UnknownGeneration)?;
        let record = self.records[index];
        if request
            .microstep
            .is_some_and(|level| level > self.max_microsteps)
        {
            return Err(DeadlineError::MicrostepLimitExceeded);
        }
        if record.registration.deadline.identity.owner != request.identity.owner {
            return Err(DeadlineError::OwnerMismatch);
        }
        if record.status == DeadlineStatus::CancelPending {
            return if self.cancellations.iter().any(|pending| {
                pending.identity == request.identity
                    && pending.at == request.at
                    && pending.microstep == request.microstep
            }) {
                Ok(CancellationResult::AlreadyPending)
            } else {
                Err(DeadlineError::InvalidDescriptor)
            };
        }
        if record.status != DeadlineStatus::Scheduled {
            return Err(DeadlineError::LateCancellation);
        }

        let deadline_at = record.registration.deadline.at;
        if request.at > deadline_at {
            return Err(DeadlineError::LateCancellation);
        }
        if request.at == deadline_at {
            if request
                .microstep
                .is_some_and(|level| level > self.max_microsteps)
            {
                return Err(DeadlineError::MicrostepLimitExceeded);
            }
            // A numeric microstep alone is not profile-owned causal evidence.
            // Keep C=D blocked until the admission layer carries a validated
            // relation binding for the active profile/revision.
            return Err(DeadlineError::IndeterminateCausalOrder);
        }

        if self.cancellations.len() >= self.max_cancellations {
            return Err(DeadlineError::CapacityExceeded);
        }
        self.cancellations
            .try_reserve(1)
            .map_err(|_| DeadlineError::AllocationFailed)?;
        self.cancellations.push(CancellationRecord {
            identity: request.identity,
            at: request.at,
            microstep: request.microstep,
        });
        self.records[index].status = DeadlineStatus::CancelPending;
        Ok(CancellationResult::PendingArbitration)
    }

    /// Atomically supersedes an admitted predecessor and publishes its successor.
    /// The replacement proof must already establish admission against A(E);
    /// this method validates the successor before changing either generation.
    pub fn replace(
        &mut self,
        request: AdmittedReplacement,
        successor: DeadlineRegistration,
    ) -> Result<(), DeadlineError> {
        let old_index = self
            .records
            .iter()
            .position(|record| record.registration.deadline.identity == request.identity)
            .ok_or(DeadlineError::UnknownGeneration)?;
        let old = self.records[old_index];
        let old_identity = old.registration.deadline.identity;
        let new_identity = successor.deadline.identity;

        // Validate the complete successor descriptor before temporal mutation.
        if new_identity.owner != old_identity.owner
            || new_identity.id != old_identity.id
            || new_identity.generation <= old_identity.generation
            || successor.microstep > self.max_microsteps
        {
            return Err(DeadlineError::InvalidDescriptor);
        }
        if old.status != DeadlineStatus::Scheduled {
            return Err(DeadlineError::InvalidTransition);
        }
        let mut highest_generation = old_identity.generation;
        for record in &self.records {
            let prior = record.registration.deadline.identity;
            if prior.owner == old_identity.owner && prior.id == old_identity.id {
                highest_generation = highest_generation.max(prior.generation);
            }
        }
        if new_identity.generation <= highest_generation {
            return Err(DeadlineError::GenerationNotIncreasing);
        }

        if request
            .microstep
            .is_some_and(|level| level > self.max_microsteps)
        {
            return Err(DeadlineError::MicrostepLimitExceeded);
        }
        let old_at = old.registration.deadline.at;
        if request.at > old_at {
            return Err(DeadlineError::LateCancellation);
        }
        if request.at == old_at {
            if request
                .microstep
                .is_some_and(|level| level > self.max_microsteps)
            {
                return Err(DeadlineError::MicrostepLimitExceeded);
            }
            // Replacement uses its own admission class, but the same-instant
            // causal relation still requires profile-owned evidence.
            return Err(DeadlineError::IndeterminateCausalOrder);
        }
        if successor.deadline.at < request.at {
            return Err(DeadlineError::LateInput);
        }
        if successor.deadline.at == request.at {
            return Err(DeadlineError::IndeterminateCausalOrder);
        }
        if self.records.len() >= self.max_deadlines {
            return Err(DeadlineError::CapacityExceeded);
        }
        self.records
            .try_reserve(1)
            .map_err(|_| DeadlineError::AllocationFailed)?;

        // All validation and reservation succeeded; publish both transitions.
        self.records[old_index].status = DeadlineStatus::Superseded;
        self.records.push(DeadlineRecord {
            registration: successor,
            status: DeadlineStatus::Scheduled,
            failure_code: None,
        });
        Ok(())
    }

    /// Applies all previously admitted cancellation requests as one atomic
    /// lifecycle transition. Admission/frontier checks happen before this call.
    pub fn arbitrate_cancellations(&mut self) -> Result<Vec<TemporalIdentity>, DeadlineError> {
        for cancellation in &self.cancellations {
            let Some(record) = self
                .records
                .iter()
                .find(|record| record.registration.deadline.identity == cancellation.identity)
            else {
                return Err(DeadlineError::InvalidSnapshot);
            };
            if record.status != DeadlineStatus::CancelPending
                || cancellation.at > record.registration.deadline.at
            {
                return Err(DeadlineError::InvalidSnapshot);
            }
        }

        let mut cancelled = Vec::new();
        cancelled
            .try_reserve(self.cancellations.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        for cancellation in &self.cancellations {
            cancelled.push(cancellation.identity);
        }
        for identity in &cancelled {
            let record = self
                .records
                .iter_mut()
                .find(|record| record.registration.deadline.identity == *identity)
                .ok_or(DeadlineError::InvalidSnapshot)?;
            record.status = DeadlineStatus::Cancelled;
        }
        self.cancellations.clear();
        cancelled.sort_by_key(|identity| (identity.owner, identity.id, identity.generation));
        Ok(cancelled)
    }

    /// Claims the earliest pending microstep at exactly `at` as a simultaneous batch.
    /// Timestamp selection and watermark closure are owned by the admission
    /// layer; this method never scans for or chooses the next agenda timestamp.
    /// The permit authorizes a claim at exactly this instant, before the caller
    /// may close a watermark through it.
    pub fn claim_at(
        &mut self,
        at: MachineTime,
        permit: ClaimPermit,
    ) -> Result<ClaimedDeadlines, DeadlineError> {
        if permit.at != at {
            return Err(DeadlineError::InvalidDescriptor);
        }
        if self.cancellations.iter().any(|cancellation| {
            self.records.iter().any(|record| {
                record.registration.deadline.identity == cancellation.identity
                    && record.registration.deadline.at <= permit.at
            })
        }) {
            return Err(DeadlineError::PendingCancellation);
        }

        let mut indices = Vec::new();
        indices
            .try_reserve(self.records.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        for (index, record) in self.records.iter().enumerate() {
            if record.registration.deadline.at == at && record.status == DeadlineStatus::Scheduled {
                indices.push(index);
            }
        }
        if indices.is_empty() {
            return Err(DeadlineError::NoDeadlineAtInstant);
        }
        if self.records.iter().any(|record| {
            record.status == DeadlineStatus::Scheduled && record.registration.deadline.at < at
        }) {
            return Err(DeadlineError::InvalidTransition);
        }
        if self.records.iter().any(|record| {
            record.registration.deadline.at < at
                && matches!(
                    record.status,
                    DeadlineStatus::Claimed | DeadlineStatus::Dispatched | DeadlineStatus::Failed
                )
        }) {
            return Err(DeadlineError::PendingEarlierDeadline);
        }

        let selected_microstep = indices
            .iter()
            .map(|index| self.records[*index].registration.microstep)
            .min()
            .ok_or(DeadlineError::NoDeadlineAtInstant)?;

        for record in &self.records {
            if record.registration.deadline.at != at {
                continue;
            }
            if matches!(
                record.status,
                DeadlineStatus::Claimed
                    | DeadlineStatus::Dispatched
                    | DeadlineStatus::Completed
                    | DeadlineStatus::Failed
            ) {
                if record.registration.microstep >= selected_microstep {
                    return Err(DeadlineError::InvalidTransition);
                }
                if record.status != DeadlineStatus::Completed {
                    return Err(DeadlineError::PendingEarlierMicrostep);
                }
            }
        }

        indices.retain(|index| self.records[*index].registration.microstep == selected_microstep);
        if indices.len() > 1
            && indices
                .iter()
                .any(|index| !self.records[*index].registration.commutative)
        {
            return Err(DeadlineError::NonCommutativeSimultaneousTie);
        }

        let mut identities = Vec::new();
        identities
            .try_reserve(indices.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        for index in &indices {
            identities.push(self.records[*index].registration.deadline.identity);
        }
        identities.sort_by_key(|identity| (identity.owner, identity.id, identity.generation));

        for index in indices {
            self.records[index].status = DeadlineStatus::Claimed;
        }
        Ok(ClaimedDeadlines {
            at,
            microstep: selected_microstep,
            identities,
        })
    }

    pub fn dispatch(
        &mut self,
        identity: TemporalIdentity,
    ) -> Result<DispatchResult, DeadlineError> {
        let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.registration.deadline.identity == identity)
        else {
            return Ok(DispatchResult::StaleIgnored);
        };
        match record.status {
            DeadlineStatus::Claimed => {
                record.status = DeadlineStatus::Dispatched;
                Ok(DispatchResult::Dispatched)
            }
            DeadlineStatus::Dispatched | DeadlineStatus::Completed => {
                Ok(DispatchResult::AlreadyDispatched)
            }
            DeadlineStatus::Cancelled | DeadlineStatus::Superseded | DeadlineStatus::Failed => {
                Ok(DispatchResult::StaleIgnored)
            }
            _ => Err(DeadlineError::InvalidTransition),
        }
    }

    pub fn complete(
        &mut self,
        identity: TemporalIdentity,
    ) -> Result<CompletionResult, DeadlineError> {
        let record = self
            .records
            .iter_mut()
            .find(|record| record.registration.deadline.identity == identity)
            .ok_or(DeadlineError::UnknownGeneration)?;
        match record.status {
            DeadlineStatus::Dispatched => {
                record.status = DeadlineStatus::Completed;
                Ok(CompletionResult::Completed)
            }
            DeadlineStatus::Completed => Ok(CompletionResult::AlreadyCompleted),
            _ => Err(DeadlineError::InvalidTransition),
        }
    }

    /// Records terminal owner failure. Partial-effect/recovery semantics remain
    /// with the owning transaction/ledger contract; this does not imply rollback.
    pub fn fail(
        &mut self,
        identity: TemporalIdentity,
        failure_code: u16,
    ) -> Result<(), DeadlineError> {
        let record = self
            .records
            .iter_mut()
            .find(|record| record.registration.deadline.identity == identity)
            .ok_or(DeadlineError::UnknownGeneration)?;
        if !matches!(
            record.status,
            DeadlineStatus::Claimed | DeadlineStatus::Dispatched
        ) {
            return Err(DeadlineError::InvalidTransition);
        }
        record.status = DeadlineStatus::Failed;
        record.failure_code = Some(failure_code);
        Ok(())
    }

    pub fn status(&self, identity: TemporalIdentity) -> Option<DeadlineStatus> {
        self.records
            .iter()
            .find(|record| record.registration.deadline.identity == identity)
            .map(|record| record.status)
    }

    /// Returns a canonical identity-ordered view; the order is serialization
    /// stability only and does not imply event precedence.
    pub fn active_deadlines(&self) -> Result<Vec<DeadlineView>, DeadlineError> {
        let mut active = Vec::new();
        active
            .try_reserve(self.records.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        active.extend(
            self.records
                .iter()
                .filter(|record| record.status.is_active())
                .map(|record| DeadlineView {
                    registration: record.registration,
                    status: record.status,
                    failure_code: record.failure_code,
                }),
        );
        active.sort_by_key(|view| {
            let identity = view.registration.deadline.identity;
            (identity.owner, identity.id, identity.generation)
        });
        Ok(active)
    }

    /// Returns unresolved deadline records due at or before `target`.
    ///
    /// This is a read-only closure preflight, not proof of machine-wide causal
    /// closure. Participant attestations and the coordinator-owned watermark
    /// lifecycle remain separate requirements. Failed records conservatively
    /// block because this book does not own a complete partial-effect ledger.
    ///
    /// Results use canonical identity order for deterministic serialization;
    /// that order does not imply temporal or physical precedence.
    pub fn closure_blockers_through(
        &self,
        target: MachineTime,
    ) -> Result<Vec<DeadlineView>, DeadlineError> {
        let mut blockers = Vec::new();
        blockers
            .try_reserve(self.records.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        blockers.extend(
            self.records
                .iter()
                .filter(|record| {
                    record.registration.deadline.at <= target
                        && matches!(
                            record.status,
                            DeadlineStatus::Scheduled
                                | DeadlineStatus::CancelPending
                                | DeadlineStatus::Claimed
                                | DeadlineStatus::Dispatched
                                | DeadlineStatus::Failed
                        )
                })
                .map(|record| DeadlineView {
                    registration: record.registration,
                    status: record.status,
                    failure_code: record.failure_code,
                }),
        );
        blockers.sort_by_key(|view| {
            let identity = view.registration.deadline.identity;
            (identity.owner, identity.id, identity.generation)
        });
        Ok(blockers)
    }

    pub fn try_snapshot(&self) -> Result<DeadlineSnapshot, DeadlineError> {
        let mut records = Vec::new();
        records
            .try_reserve(self.records.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        records.extend_from_slice(&self.records);
        records.sort_by_key(|record| {
            let identity = record.registration.deadline.identity;
            (identity.owner, identity.id, identity.generation)
        });

        let mut cancellations = Vec::new();
        cancellations
            .try_reserve(self.cancellations.len())
            .map_err(|_| DeadlineError::AllocationFailed)?;
        cancellations.extend_from_slice(&self.cancellations);
        cancellations.sort_by_key(|item| {
            (
                item.identity.owner,
                item.identity.id,
                item.identity.generation,
                item.at.ticks(),
            )
        });

        Ok(DeadlineSnapshot {
            records,
            cancellations,
            max_deadlines: self.max_deadlines,
            max_cancellations: self.max_cancellations,
            max_microsteps: self.max_microsteps,
        })
    }

    /// Validates a complete snapshot before replacing the active book.
    pub fn restore(&mut self, snapshot: DeadlineSnapshot) -> Result<(), DeadlineError> {
        validate_snapshot(&snapshot)?;
        self.records = snapshot.records;
        self.cancellations = snapshot.cancellations;
        self.max_deadlines = snapshot.max_deadlines;
        self.max_cancellations = snapshot.max_cancellations;
        self.max_microsteps = snapshot.max_microsteps;
        Ok(())
    }

    pub fn pending_cancellations(&self) -> usize {
        self.cancellations.len()
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

fn validate_snapshot(snapshot: &DeadlineSnapshot) -> Result<(), DeadlineError> {
    if snapshot.records.len() > snapshot.max_deadlines
        || snapshot.cancellations.len() > snapshot.max_cancellations
    {
        return Err(DeadlineError::InvalidSnapshot);
    }
    for (index, record) in snapshot.records.iter().enumerate() {
        if record.registration.microstep > snapshot.max_microsteps {
            return Err(DeadlineError::InvalidSnapshot);
        }
        if snapshot.records[..index].iter().any(|prior| {
            prior.registration.deadline.identity == record.registration.deadline.identity
        }) {
            return Err(DeadlineError::InvalidSnapshot);
        }
        let identity = record.registration.deadline.identity;
        let mut active_count = 0usize;
        let mut highest_generation = identity.generation;
        for other in &snapshot.records {
            let other_id = other.registration.deadline.identity;
            if other_id.owner == identity.owner && other_id.id == identity.id {
                highest_generation = highest_generation.max(other_id.generation);
                if other.status.is_active() {
                    active_count += 1;
                }
            }
        }
        if active_count > 1
            || (identity.generation != highest_generation && record.status.is_active())
        {
            return Err(DeadlineError::InvalidSnapshot);
        }
        let matching = snapshot
            .cancellations
            .iter()
            .filter(|cancellation| cancellation.identity == identity)
            .count();
        if (record.status == DeadlineStatus::CancelPending) != (matching == 1)
            || (record.status == DeadlineStatus::Failed) != record.failure_code.is_some()
            || (record.status != DeadlineStatus::Failed && record.failure_code.is_some())
        {
            return Err(DeadlineError::InvalidSnapshot);
        }
        if matching > 1 {
            return Err(DeadlineError::InvalidSnapshot);
        }
    }
    for cancellation in &snapshot.cancellations {
        let Some(record) = snapshot
            .records
            .iter()
            .find(|record| record.registration.deadline.identity == cancellation.identity)
        else {
            return Err(DeadlineError::InvalidSnapshot);
        };
        if record.status != DeadlineStatus::CancelPending
            || cancellation.at > record.registration.deadline.at
            || cancellation
                .microstep
                .is_some_and(|level| level > snapshot.max_microsteps)
        {
            return Err(DeadlineError::InvalidSnapshot);
        }
        if cancellation.at == record.registration.deadline.at {
            let Some(level) = cancellation.microstep else {
                return Err(DeadlineError::InvalidSnapshot);
            };
            if level >= record.registration.microstep || level > snapshot.max_microsteps {
                return Err(DeadlineError::InvalidSnapshot);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sun_chronos_time::MachineTime;

    fn time(ticks: u128) -> MachineTime {
        MachineTime::from_ticks(ticks)
    }

    fn identity(owner: u64, id: u64, generation: u64) -> TemporalIdentity {
        TemporalIdentity {
            owner,
            id,
            generation,
        }
    }

    fn registration(owner: u64, id: u64, generation: u64, at: u128) -> DeadlineRegistration {
        DeadlineRegistration::new(OwnedDeadline {
            identity: identity(owner, id, generation),
            at: time(at),
        })
    }

    fn claim_permit(at: u128) -> ClaimPermit {
        ClaimPermit::new(time(at))
    }

    fn admitted(
        identity: TemporalIdentity,
        at: u128,
        microstep: Option<u32>,
    ) -> AdmittedCancellation {
        AdmittedCancellation::new(identity, time(at), microstep)
    }

    fn admitted_replacement(
        identity: TemporalIdentity,
        at: u128,
        microstep: Option<u32>,
    ) -> AdmittedReplacement {
        AdmittedReplacement::new(identity, time(at), microstep)
    }

    #[test]
    fn generation_must_increase_after_a_terminal_generation() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let first = registration(1, 7, 3, 20);
        let id1 = first.deadline.identity;
        book.publish(first).unwrap();
        assert_eq!(
            book.publish(registration(1, 7, 4, 30)),
            Err(DeadlineError::ActiveGenerationExists)
        );
        book.request_cancel(admitted(id1, 10, None)).unwrap();
        book.arbitrate_cancellations().unwrap();
        book.publish(registration(1, 7, 4, 30)).unwrap();
        assert_eq!(
            book.publish(registration(1, 7, 4, 40)),
            Err(DeadlineError::InvalidDescriptor)
        );
        assert_eq!(
            book.publish(registration(1, 7, 2, 40)),
            Err(DeadlineError::GenerationNotIncreasing)
        );
    }

    #[test]
    fn replacement_is_atomic_and_fences_the_old_generation() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let old = registration(1, 12, 1, 20);
        let old_id = old.deadline.identity;
        book.publish(old).unwrap();

        let invalid_successor = registration(1, 12, 2, 9);
        assert_eq!(
            book.replace(admitted_replacement(old_id, 10, None), invalid_successor),
            Err(DeadlineError::LateInput)
        );
        assert_eq!(book.status(old_id), Some(DeadlineStatus::Scheduled));

        let successor = registration(1, 12, 2, 30);
        let new_id = successor.deadline.identity;
        book.replace(admitted_replacement(old_id, 10, None), successor)
            .unwrap();
        assert_eq!(book.status(old_id), Some(DeadlineStatus::Superseded));
        assert_eq!(book.status(new_id), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.dispatch(old_id), Ok(DispatchResult::StaleIgnored));
    }

    #[test]
    fn cancellation_is_pending_until_arbitrated_and_suppresses_late_claim() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let item = registration(2, 9, 1, 20);
        let identity = item.deadline.identity;
        book.publish(item).unwrap();
        assert_eq!(
            book.request_cancel(admitted(identity, 12, None)),
            Ok(CancellationResult::PendingArbitration)
        );
        assert_eq!(book.status(identity), Some(DeadlineStatus::CancelPending));
        assert_eq!(
            book.claim_at(time(20), claim_permit(20)),
            Err(DeadlineError::PendingCancellation)
        );
        assert_eq!(book.arbitrate_cancellations().unwrap(), vec![identity]);
        assert_eq!(book.status(identity), Some(DeadlineStatus::Cancelled));
        assert_eq!(
            book.claim_at(time(20), claim_permit(20)),
            Err(DeadlineError::NoDeadlineAtInstant)
        );
    }

    #[test]
    fn same_instant_cancellation_requires_profile_owned_relation_evidence() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let item = registration(2, 10, 1, 20).with_microstep(3);
        let identity = item.deadline.identity;
        book.publish(item).unwrap();
        assert_eq!(
            book.request_cancel(admitted(identity, 20, None)),
            Err(DeadlineError::IndeterminateCausalOrder)
        );
        assert_eq!(
            book.request_cancel(admitted(identity, 20, Some(3))),
            Err(DeadlineError::IndeterminateCausalOrder)
        );
        assert_eq!(
            book.request_cancel(admitted(identity, 20, Some(2))),
            Err(DeadlineError::IndeterminateCausalOrder)
        );
        assert_eq!(book.status(identity), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.pending_cancellations(), 0);
    }

    #[test]
    fn same_instant_replacement_requires_profile_owned_relation_evidence() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let old = registration(2, 14, 1, 20).with_microstep(3);
        let old_id = old.deadline.identity;
        let successor = registration(2, 14, 2, 30);
        let new_id = successor.deadline.identity;
        book.publish(old).unwrap();

        assert_eq!(
            book.replace(admitted_replacement(old_id, 20, Some(2)), successor),
            Err(DeadlineError::IndeterminateCausalOrder)
        );
        assert_eq!(book.status(old_id), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.status(new_id), None);
    }

    #[test]
    fn cancellation_microstep_budget_is_checked_before_temporal_ordering() {
        let mut book = DeadlineBook::new(8, 8, 2);
        let item = registration(2, 13, 1, 20);
        let identity = item.deadline.identity;
        book.publish(item).unwrap();
        assert_eq!(
            book.request_cancel(admitted(identity, 10, Some(3))),
            Err(DeadlineError::MicrostepLimitExceeded)
        );
        assert_eq!(book.status(identity), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.pending_cancellations(), 0);
    }

    #[test]
    fn cancellation_after_deadline_never_suppresses_the_event() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let item = registration(2, 11, 1, 20);
        let identity = item.deadline.identity;
        book.publish(item).unwrap();
        assert_eq!(
            book.request_cancel(admitted(identity, 21, None)),
            Err(DeadlineError::LateCancellation)
        );
        assert_eq!(book.status(identity), Some(DeadlineStatus::Scheduled));
    }

    #[test]
    fn claim_cannot_skip_an_earlier_scheduled_deadline() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let earlier = registration(3, 1, 1, 10);
        let later = registration(3, 2, 1, 20);
        let earlier_id = earlier.deadline.identity;
        let later_id = later.deadline.identity;
        book.publish(later).unwrap();
        book.publish(earlier).unwrap();

        assert_eq!(
            book.claim_at(time(20), claim_permit(20)),
            Err(DeadlineError::InvalidTransition)
        );
        assert_eq!(book.status(earlier_id), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.status(later_id), Some(DeadlineStatus::Scheduled));
        book.claim_at(time(10), claim_permit(10)).unwrap();
        assert_eq!(
            book.claim_at(time(20), claim_permit(20)),
            Err(DeadlineError::PendingEarlierDeadline)
        );
        book.dispatch(earlier_id).unwrap();
        book.complete(earlier_id).unwrap();
        book.claim_at(time(20), claim_permit(20)).unwrap();
    }

    #[test]
    fn active_deadline_view_is_stable_and_excludes_terminal_generations() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let cancelled = registration(2, 9, 1, 20);
        let cancelled_id = cancelled.deadline.identity;
        let active = registration(1, 7, 1, 30);
        let active_id = active.deadline.identity;
        book.publish(cancelled).unwrap();
        book.publish(active).unwrap();
        book.request_cancel(admitted(cancelled_id, 10, None))
            .unwrap();
        book.arbitrate_cancellations().unwrap();

        let view = book.active_deadlines().unwrap();
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].registration.deadline.identity, active_id);
        assert_eq!(view[0].status, DeadlineStatus::Scheduled);
    }

    #[test]
    fn snapshot_and_active_view_are_canonical_across_publication_permutations() {
        let mut left = DeadlineBook::new(8, 8, 8);
        let mut right = DeadlineBook::new(8, 8, 8);
        let a = registration(3, 2, 1, 40);
        let b = registration(1, 9, 1, 50);
        left.publish(a).unwrap();
        left.publish(b).unwrap();
        right.publish(b).unwrap();
        right.publish(a).unwrap();

        assert_eq!(left.try_snapshot().unwrap(), right.try_snapshot().unwrap());
        assert_eq!(
            left.active_deadlines().unwrap(),
            right.active_deadlines().unwrap()
        );
    }

    #[test]
    fn simultaneous_commutative_deadlines_are_claimed_as_one_identity_set() {
        let mut left = DeadlineBook::new(8, 8, 8);
        let mut right = DeadlineBook::new(8, 8, 8);
        let a = registration(3, 2, 1, 40).commutative(true);
        let b = registration(1, 9, 1, 40).commutative(true);
        left.publish(a).unwrap();
        left.publish(b).unwrap();
        right.publish(b).unwrap();
        right.publish(a).unwrap();
        let l = left.claim_at(time(40), claim_permit(40)).unwrap();
        let r = right.claim_at(time(40), claim_permit(40)).unwrap();
        assert_eq!(l.identities(), r.identities());
        assert_eq!(l.identities().len(), 2);
    }

    #[test]
    fn distinct_microsteps_claim_in_order_and_wait_for_prior_completion() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let first = registration(3, 10, 1, 40).with_microstep(0);
        let second = registration(3, 11, 1, 40).with_microstep(1);
        let first_id = first.deadline.identity;
        let second_id = second.deadline.identity;
        book.publish(first).unwrap();
        book.publish(second).unwrap();

        let first_claim = book.claim_at(time(40), claim_permit(40)).unwrap();
        assert_eq!(first_claim.microstep(), 0);
        assert_eq!(first_claim.identities(), &[first_id]);
        assert_eq!(book.status(second_id), Some(DeadlineStatus::Scheduled));
        assert_eq!(
            book.claim_at(time(40), claim_permit(40)),
            Err(DeadlineError::PendingEarlierMicrostep)
        );

        book.dispatch(first_id).unwrap();
        book.complete(first_id).unwrap();
        let second_claim = book.claim_at(time(40), claim_permit(40)).unwrap();
        assert_eq!(second_claim.microstep(), 1);
        assert_eq!(second_claim.identities(), &[second_id]);
    }

    #[test]
    fn simultaneous_noncommutative_deadlines_remain_indeterminate_atomically() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let a = registration(3, 2, 1, 40).commutative(false);
        let b = registration(1, 9, 1, 40).commutative(true);
        let a_id = a.deadline.identity;
        let b_id = b.deadline.identity;
        book.publish(a).unwrap();
        book.publish(b).unwrap();
        assert_eq!(
            book.claim_at(time(40), claim_permit(40)),
            Err(DeadlineError::NonCommutativeSimultaneousTie)
        );
        assert_eq!(book.status(a_id), Some(DeadlineStatus::Scheduled));
        assert_eq!(book.status(b_id), Some(DeadlineStatus::Scheduled));
    }

    #[test]
    fn stale_generation_cannot_be_dispatched_after_replacement() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let old = registration(4, 5, 1, 20);
        let old_id = old.deadline.identity;
        book.publish(old).unwrap();
        book.request_cancel(admitted(old_id, 10, None)).unwrap();
        book.arbitrate_cancellations().unwrap();
        let new = registration(4, 5, 2, 30);
        let new_id = new.deadline.identity;
        book.publish(new).unwrap();
        assert_eq!(book.dispatch(old_id), Ok(DispatchResult::StaleIgnored));
        book.claim_at(time(30), claim_permit(30)).unwrap();
        assert_eq!(book.dispatch(new_id), Ok(DispatchResult::Dispatched));
        assert_eq!(book.dispatch(new_id), Ok(DispatchResult::AlreadyDispatched));
    }

    #[test]
    fn dispatch_and_completion_are_idempotent_and_exactly_once() {
        let mut book = DeadlineBook::new(8, 8, 8);
        let item = registration(5, 6, 1, 12);
        let identity = item.deadline.identity;
        book.publish(item).unwrap();
        book.claim_at(time(12), claim_permit(12)).unwrap();
        assert_eq!(
            book.complete(identity),
            Err(DeadlineError::InvalidTransition)
        );
        assert_eq!(book.dispatch(identity), Ok(DispatchResult::Dispatched));
        assert_eq!(
            book.dispatch(identity),
            Ok(DispatchResult::AlreadyDispatched)
        );
        assert_eq!(book.complete(identity), Ok(CompletionResult::Completed));
        assert_eq!(
            book.complete(identity),
            Ok(CompletionResult::AlreadyCompleted)
        );
    }

    #[test]
    fn snapshot_restore_preserves_pending_cancellation_and_generation_history() {
        let mut original = DeadlineBook::new(8, 8, 8);
        let item = registration(6, 7, 1, 50);
        let identity = item.deadline.identity;
        original.publish(item).unwrap();
        original
            .request_cancel(admitted(identity, 30, None))
            .unwrap();
        let snapshot = original.try_snapshot().unwrap();

        let mut restored = DeadlineBook::new(1, 1, 1);
        restored.restore(snapshot).unwrap();
        assert_eq!(
            restored.status(identity),
            Some(DeadlineStatus::CancelPending)
        );
        assert_eq!(restored.pending_cancellations(), 1);
        assert_eq!(restored.arbitrate_cancellations().unwrap(), vec![identity]);
        restored.publish(registration(6, 7, 2, 70)).unwrap();
    }

    #[test]
    fn invalid_snapshot_is_rejected_without_replacing_live_state() {
        let mut source = DeadlineBook::new(8, 8, 8);
        source.publish(registration(7, 8, 1, 20)).unwrap();
        let mut snapshot = source.try_snapshot().unwrap();
        snapshot.records[0].status = DeadlineStatus::CancelPending;

        let mut target = DeadlineBook::new(8, 8, 8);
        let sentinel = registration(9, 10, 1, 30);
        let sentinel_id = sentinel.deadline.identity;
        target.publish(sentinel).unwrap();
        assert_eq!(
            target.restore(snapshot),
            Err(DeadlineError::InvalidSnapshot)
        );
        assert_eq!(target.status(sentinel_id), Some(DeadlineStatus::Scheduled));
    }

    #[test]
    fn capacity_exhaustion_is_atomic() {
        let mut book = DeadlineBook::new(1, 1, 4);
        book.publish(registration(8, 1, 1, 10)).unwrap();
        assert_eq!(
            book.publish(registration(8, 2, 1, 20)),
            Err(DeadlineError::CapacityExceeded)
        );
        assert_eq!(book.len(), 1);
    }

    #[test]
    fn closure_guard_reports_only_unresolved_lifecycle_states() {
        let target = time(10);

        let mut scheduled = DeadlineBook::new(4, 4, 4);
        let scheduled_item = registration(1, 1, 1, 10);
        scheduled.publish(scheduled_item).unwrap();
        assert_eq!(
            scheduled.closure_blockers_through(target).unwrap(),
            vec![DeadlineView {
                registration: scheduled_item,
                status: DeadlineStatus::Scheduled,
                failure_code: None,
            }]
        );

        let mut cancel_pending = DeadlineBook::new(4, 4, 4);
        let cancel_item = registration(1, 2, 1, 10);
        let cancel_id = cancel_item.deadline.identity;
        cancel_pending.publish(cancel_item).unwrap();
        cancel_pending
            .request_cancel(admitted(cancel_id, 9, None))
            .unwrap();
        assert_eq!(
            cancel_pending.closure_blockers_through(target).unwrap()[0].status,
            DeadlineStatus::CancelPending
        );

        let mut claimed = DeadlineBook::new(4, 4, 4);
        let claimed_item = registration(1, 3, 1, 10);
        let claimed_id = claimed_item.deadline.identity;
        claimed.publish(claimed_item).unwrap();
        claimed.claim_at(target, claim_permit(10)).unwrap();
        assert_eq!(
            claimed.closure_blockers_through(target).unwrap()[0].status,
            DeadlineStatus::Claimed
        );

        let mut dispatched = DeadlineBook::new(4, 4, 4);
        let dispatched_item = registration(1, 4, 1, 10);
        let dispatched_id = dispatched_item.deadline.identity;
        dispatched.publish(dispatched_item).unwrap();
        dispatched.claim_at(target, claim_permit(10)).unwrap();
        dispatched.dispatch(dispatched_id).unwrap();
        assert_eq!(
            dispatched.closure_blockers_through(target).unwrap()[0].status,
            DeadlineStatus::Dispatched
        );

        let mut failed = DeadlineBook::new(4, 4, 4);
        let failed_item = registration(1, 5, 1, 10);
        let failed_id = failed_item.deadline.identity;
        failed.publish(failed_item).unwrap();
        failed.claim_at(target, claim_permit(10)).unwrap();
        failed.fail(failed_id, 0x21).unwrap();
        assert_eq!(
            failed.closure_blockers_through(target).unwrap()[0].status,
            DeadlineStatus::Failed
        );

        let mut completed = DeadlineBook::new(4, 4, 4);
        let completed_item = registration(1, 6, 1, 10);
        let completed_id = completed_item.deadline.identity;
        completed.publish(completed_item).unwrap();
        completed.claim_at(target, claim_permit(10)).unwrap();
        completed.dispatch(completed_id).unwrap();
        completed.complete(completed_id).unwrap();
        assert!(
            completed
                .closure_blockers_through(target)
                .unwrap()
                .is_empty()
        );

        let mut cancelled = DeadlineBook::new(4, 4, 4);
        let cancelled_item = registration(1, 7, 1, 10);
        let cancelled_id = cancelled_item.deadline.identity;
        cancelled.publish(cancelled_item).unwrap();
        cancelled
            .request_cancel(admitted(cancelled_id, 9, None))
            .unwrap();
        cancelled.arbitrate_cancellations().unwrap();
        assert!(
            cancelled
                .closure_blockers_through(target)
                .unwrap()
                .is_empty()
        );

        let mut superseded = DeadlineBook::new(4, 4, 4);
        let superseded_item = registration(1, 8, 1, 10);
        let superseded_id = superseded_item.deadline.identity;
        superseded.publish(superseded_item).unwrap();
        superseded
            .replace(
                admitted_replacement(superseded_id, 9, None),
                registration(1, 8, 2, 11),
            )
            .unwrap();
        assert!(
            superseded
                .closure_blockers_through(target)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn closure_guard_uses_inclusive_target_and_excludes_future_deadlines() {
        let mut book = DeadlineBook::new(4, 4, 4);
        let at_target = registration(2, 1, 1, 10);
        let after_target = registration(2, 2, 1, 11);
        book.publish(after_target).unwrap();
        book.publish(at_target).unwrap();

        let blockers = book.closure_blockers_through(time(10)).unwrap();
        assert_eq!(blockers.len(), 1);
        assert_eq!(
            blockers[0].registration.deadline.identity,
            at_target.deadline.identity
        );
    }

    #[test]
    fn closure_guard_is_canonical_and_does_not_mutate_deadline_state() {
        let entries = [
            registration(3, 9, 1, 30),
            registration(1, 7, 1, 10),
            registration(2, 8, 1, 20),
        ];
        let mut left = DeadlineBook::new(8, 8, 8);
        let mut right = DeadlineBook::new(8, 8, 8);
        for entry in entries {
            left.publish(entry).unwrap();
        }
        for entry in entries.into_iter().rev() {
            right.publish(entry).unwrap();
        }

        let left_before = left.try_snapshot().unwrap();
        let right_before = right.try_snapshot().unwrap();
        let left_blockers = left.closure_blockers_through(time(30)).unwrap();
        let right_blockers = right.closure_blockers_through(time(30)).unwrap();

        assert_eq!(left_blockers, right_blockers);
        assert_eq!(left.try_snapshot().unwrap(), left_before);
        assert_eq!(right.try_snapshot().unwrap(), right_before);
        assert_eq!(
            left_blockers
                .iter()
                .map(|view| view.registration.deadline.identity.owner)
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn failure_is_terminal_and_preserved_by_snapshot() {
        let mut book = DeadlineBook::new(4, 4, 4);
        let item = registration(9, 1, 1, 10);
        let identity = item.deadline.identity;
        book.publish(item).unwrap();
        book.claim_at(time(10), claim_permit(10)).unwrap();
        book.fail(identity, 0x21).unwrap();
        assert_eq!(book.status(identity), Some(DeadlineStatus::Failed));
        let snapshot = book.try_snapshot().unwrap();
        let mut restored = DeadlineBook::new(0, 0, 0);
        restored.restore(snapshot).unwrap();
        assert_eq!(restored.status(identity), Some(DeadlineStatus::Failed));
    }
}
