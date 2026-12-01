use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use super::{
    ClockDomain, ClockRatio, EventKey, MachineTime, RationalDeadline, RationalInstant,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReserveStage {
    SortedEvents,
    HeapEntries,
    ActiveIndex,
    CompactHeap,
    DispatchBuffer,
    SnapshotBuffer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CapacityError {
    CapacityExceeded,
    StaleGeneration,
    ReservationFailed(ReserveStage),
}

#[derive(Default)]
struct ReserveFailpoint {
    fail_next: Option<ReserveStage>,
}

impl ReserveFailpoint {
    fn set(&mut self, stage: ReserveStage) {
        self.fail_next = Some(stage);
    }

    fn before(&mut self, stage: ReserveStage) -> Result<(), CapacityError> {
        if self.fail_next == Some(stage) {
            self.fail_next = None;
            return Err(CapacityError::ReservationFailed(stage));
        }
        Ok(())
    }
}

struct FallibleSortedVecAgenda {
    events: Vec<RationalDeadline>,
    max_pending: usize,
    failpoint: ReserveFailpoint,
}

impl FallibleSortedVecAgenda {
    fn new(max_pending: usize) -> Self {
        Self {
            events: Vec::new(),
            max_pending,
            failpoint: ReserveFailpoint::default(),
        }
    }

    fn set_failpoint(&mut self, stage: ReserveStage) {
        self.failpoint.set(stage);
    }

    fn schedule(&mut self, event: RationalDeadline) -> Result<(), CapacityError> {
        let key = event.event_key();
        let existing = self
            .events
            .iter()
            .position(|current| current.event_key() == key);

        if let Some(index) = existing {
            if self.events[index].generation >= event.generation {
                return Err(CapacityError::StaleGeneration);
            }
        } else {
            if self.events.len() >= self.max_pending {
                return Err(CapacityError::CapacityExceeded);
            }
            if self.events.len() == self.events.capacity() {
                self.failpoint.before(ReserveStage::SortedEvents)?;
                self.events
                    .try_reserve(1)
                    .map_err(|_| CapacityError::ReservationFailed(ReserveStage::SortedEvents))?;
            }
        }

        if let Some(index) = existing {
            self.events.remove(index);
        }
        let insertion = self
            .events
            .binary_search(&event)
            .unwrap_or_else(|index| index);
        self.events.insert(insertion, event);
        Ok(())
    }

    fn cancel(
        &mut self,
        owner: u32,
        id: u64,
        generation: u64,
    ) -> bool {
        let Some(index) = self.events.iter().position(|event| {
            event.owner == owner && event.id == id && event.generation == generation
        }) else {
            return false;
        };
        self.events.remove(index);
        true
    }

    fn snapshot_into(
        &mut self,
        output: &mut Vec<RationalDeadline>,
    ) -> Result<(), CapacityError> {
        let additional = self.events.len();
        if output.capacity().saturating_sub(output.len()) < additional {
            self.failpoint.before(ReserveStage::SnapshotBuffer)?;
            output
                .try_reserve(additional)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::SnapshotBuffer))?;
        }
        output.extend(self.events.iter().cloned());
        Ok(())
    }

    fn dispatch_through_into(
        &mut self,
        horizon: RationalInstant,
        output: &mut Vec<RationalDeadline>,
    ) -> Result<usize, CapacityError> {
        let due_count = self.events.partition_point(|event| event.at <= horizon);
        if output.capacity().saturating_sub(output.len()) < due_count {
            self.failpoint.before(ReserveStage::DispatchBuffer)?;
            output
                .try_reserve(due_count)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::DispatchBuffer))?;
        }
        output.extend(self.events.drain(..due_count));
        Ok(due_count)
    }

    fn pending_len(&self) -> usize {
        self.events.len()
    }

    fn logical_snapshot(&self) -> Vec<RationalDeadline> {
        self.events.clone()
    }
}

struct FallibleBinaryHeapAgenda {
    heap: BinaryHeap<Reverse<RationalDeadline>>,
    active: HashMap<EventKey, RationalDeadline>,
    max_pending: usize,
    max_heap_entries: usize,
    max_stale: usize,
    failpoint: ReserveFailpoint,
}

impl FallibleBinaryHeapAgenda {
    fn new(max_pending: usize, max_heap_entries: usize, max_stale: usize) -> Self {
        Self {
            heap: BinaryHeap::new(),
            active: HashMap::new(),
            max_pending,
            max_heap_entries,
            max_stale,
            failpoint: ReserveFailpoint::default(),
        }
    }

    fn set_failpoint(&mut self, stage: ReserveStage) {
        self.failpoint.set(stage);
    }

    fn schedule(&mut self, event: RationalDeadline) -> Result<(), CapacityError> {
        let key = event.event_key();
        let existing = self.active.get(&key);
        if existing.is_some_and(|current| current.generation >= event.generation) {
            return Err(CapacityError::StaleGeneration);
        }

        let is_new = existing.is_none();
        let new_active_len = self
            .active
            .len()
            .checked_add(if is_new { 1 } else { 0 })
            .ok_or(CapacityError::CapacityExceeded)?;
        if is_new && self.active.len() >= self.max_pending {
            return Err(CapacityError::CapacityExceeded);
        }
        if new_active_len > self.max_heap_entries {
            return Err(CapacityError::CapacityExceeded);
        }

        let stale = self.stale_len();
        let compaction_needed = (stale > 0 && stale >= self.max_stale)
            || (!is_new && self.heap.len() >= self.max_heap_entries)
            || (self.heap.len() >= self.max_heap_entries && stale > 0);

        if compaction_needed {
            if is_new && self.active.len() == self.active.capacity() {
                self.failpoint.before(ReserveStage::ActiveIndex)?;
                self.active
                    .try_reserve(1)
                    .map_err(|_| CapacityError::ReservationFailed(ReserveStage::ActiveIndex))?;
            }

            let mut compacted = BinaryHeap::new();
            self.failpoint.before(ReserveStage::CompactHeap)?;
            compacted
                .try_reserve(new_active_len)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::CompactHeap))?;

            for current in self.active.values() {
                if current.event_key() != key {
                    compacted.push(Reverse(current.clone()));
                }
            }
            compacted.push(Reverse(event.clone()));

            self.heap = compacted;
            self.active.insert(key, event);
            return Ok(());
        }

        if self.heap.len() >= self.max_heap_entries {
            return Err(CapacityError::CapacityExceeded);
        }
        if self.heap.len() == self.heap.capacity() {
            self.failpoint.before(ReserveStage::HeapEntries)?;
            self.heap
                .try_reserve(1)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::HeapEntries))?;
        }
        if is_new && self.active.len() == self.active.capacity() {
            self.failpoint.before(ReserveStage::ActiveIndex)?;
            self.active
                .try_reserve(1)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::ActiveIndex))?;
        }

        self.active.insert(key, event.clone());
        self.heap.push(Reverse(event));
        Ok(())
    }

    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool {
        let key = (owner, id);
        if !self
            .active
            .get(&key)
            .is_some_and(|event| event.generation == generation)
        {
            return false;
        }
        self.active.remove(&key);
        true
    }


    fn snapshot_into(
        &mut self,
        output: &mut Vec<RationalDeadline>,
    ) -> Result<(), CapacityError> {
        let additional = self.active.len();
        if output.capacity().saturating_sub(output.len()) < additional {
            self.failpoint.before(ReserveStage::SnapshotBuffer)?;
            output
                .try_reserve(additional)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::SnapshotBuffer))?;
        }
        let start = output.len();
        output.extend(self.active.values().cloned());
        output[start..].sort_unstable();
        Ok(())
    }

    fn dispatch_through_into(
        &mut self,
        horizon: RationalInstant,
        output: &mut Vec<RationalDeadline>,
    ) -> Result<usize, CapacityError> {
        let additional = self.active.len();
        if output.capacity().saturating_sub(output.len()) < additional {
            self.failpoint.before(ReserveStage::DispatchBuffer)?;
            output
                .try_reserve(additional)
                .map_err(|_| CapacityError::ReservationFailed(ReserveStage::DispatchBuffer))?;
        }

        let mut dispatched = 0;
        while self
            .heap
            .peek()
            .is_some_and(|Reverse(event)| event.at <= horizon)
        {
            let Reverse(event) = self.heap.pop().expect("peeked heap entry must exist");
            if self.active.get(&event.event_key()) == Some(&event) {
                self.active.remove(&event.event_key());
                output.push(event);
                dispatched += 1;
            }
        }
        Ok(dispatched)
    }

    fn pending_len(&self) -> usize {
        self.active.len()
    }

    fn heap_len(&self) -> usize {
        self.heap.len()
    }

    fn stale_len(&self) -> usize {
        self.heap.len().saturating_sub(self.active.len())
    }

    fn logical_snapshot(&self) -> Vec<RationalDeadline> {
        let mut events: Vec<_> = self.active.values().cloned().collect();
        events.sort();
        events
    }
}

fn domain() -> ClockDomain {
    ClockDomain::new(ClockRatio::new(3, 2).unwrap(), MachineTime::ZERO)
}

fn deadline(
    domain: &ClockDomain,
    index: u128,
    owner: u32,
    id: u64,
    generation: u64,
) -> RationalDeadline {
    RationalDeadline {
        at: domain.edge_time_after(index.max(1)).unwrap(),
        owner,
        id,
        generation,
        payload: id ^ u64::from(owner) ^ generation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_vector_reservation_and_capacity_failures_are_atomic() {
        let clock = domain();
        let first = deadline(&clock, 1, 1, 1, 1);
        let second = deadline(&clock, 2, 1, 2, 1);
        let third = deadline(&clock, 3, 1, 3, 1);
        let mut agenda = FallibleSortedVecAgenda::new(2);

        agenda.set_failpoint(ReserveStage::SortedEvents);
        assert_eq!(
            agenda.schedule(first.clone()),
            Err(CapacityError::ReservationFailed(
                ReserveStage::SortedEvents
            ))
        );
        assert!(agenda.logical_snapshot().is_empty());

        assert_eq!(agenda.schedule(first.clone()), Ok(()));
        assert_eq!(agenda.schedule(second.clone()), Ok(()));
        let before = agenda.logical_snapshot();
        assert_eq!(
            agenda.schedule(third),
            Err(CapacityError::CapacityExceeded)
        );
        assert_eq!(agenda.logical_snapshot(), before);

        let replacement = deadline(&clock, 4, 1, 1, 2);
        assert_eq!(agenda.schedule(replacement.clone()), Ok(()));
        assert!(agenda.logical_snapshot().contains(&replacement));
        assert!(!agenda.cancel(1, 1, 1));
        assert!(agenda.cancel(1, 1, 2));
        assert!(agenda.logical_snapshot().is_empty());
    }

    #[test]
    fn heap_and_index_reservation_failures_do_not_publish_events() {
        let clock = domain();
        let event = deadline(&clock, 1, 1, 1, 1);

        let mut heap_failure = FallibleBinaryHeapAgenda::new(4, 8, 2);
        heap_failure.set_failpoint(ReserveStage::HeapEntries);
        assert_eq!(
            heap_failure.schedule(event.clone()),
            Err(CapacityError::ReservationFailed(ReserveStage::HeapEntries))
        );
        assert_eq!(heap_failure.pending_len(), 0);
        assert_eq!(heap_failure.heap_len(), 0);

        let mut index_failure = FallibleBinaryHeapAgenda::new(4, 8, 2);
        index_failure.set_failpoint(ReserveStage::ActiveIndex);
        assert_eq!(
            index_failure.schedule(event),
            Err(CapacityError::ReservationFailed(ReserveStage::ActiveIndex))
        );
        assert_eq!(index_failure.pending_len(), 0);
        assert_eq!(index_failure.heap_len(), 0);
        assert!(index_failure.logical_snapshot().is_empty());
    }

    #[test]
    fn heap_compaction_reservation_failure_preserves_active_and_stale_state() {
        let clock = domain();
        let first = deadline(&clock, 1, 1, 1, 1);
        let replacement = deadline(&clock, 2, 1, 1, 2);
        let second = deadline(&clock, 3, 1, 2, 1);
        let mut agenda = FallibleBinaryHeapAgenda::new(4, 4, 1);

        assert_eq!(agenda.schedule(first), Ok(()));
        assert_eq!(agenda.schedule(replacement.clone()), Ok(()));
        assert_eq!(agenda.pending_len(), 1);
        assert_eq!(agenda.heap_len(), 2);
        assert_eq!(agenda.stale_len(), 1);
        let before = agenda.logical_snapshot();

        agenda.set_failpoint(ReserveStage::CompactHeap);
        assert_eq!(
            agenda.schedule(second),
            Err(CapacityError::ReservationFailed(ReserveStage::CompactHeap))
        );
        assert_eq!(agenda.logical_snapshot(), before);
        assert_eq!(agenda.pending_len(), 1);
        assert_eq!(agenda.heap_len(), 2);
        assert_eq!(agenda.stale_len(), 1);
    }

    #[test]
    fn dispatch_and_snapshot_buffer_failures_do_not_consume_events() {
        let clock = domain();
        let event = deadline(&clock, 1, 1, 1, 1);
        let horizon = clock.edge_time_after(10).unwrap();

        let mut sorted = FallibleSortedVecAgenda::new(4);
        assert_eq!(sorted.schedule(event.clone()), Ok(()));
        let mut sorted_output = Vec::new();
        sorted.set_failpoint(ReserveStage::SnapshotBuffer);
        assert_eq!(
            sorted.snapshot_into(&mut sorted_output),
            Err(CapacityError::ReservationFailed(
                ReserveStage::SnapshotBuffer
            ))
        );
        assert!(sorted_output.is_empty());
        assert_eq!(sorted.pending_len(), 1);
        sorted.set_failpoint(ReserveStage::DispatchBuffer);
        assert_eq!(
            sorted.dispatch_through_into(horizon, &mut sorted_output),
            Err(CapacityError::ReservationFailed(
                ReserveStage::DispatchBuffer
            ))
        );
        assert!(sorted_output.is_empty());
        assert_eq!(sorted.pending_len(), 1);

        let mut heap = FallibleBinaryHeapAgenda::new(4, 8, 2);
        assert_eq!(heap.schedule(event), Ok(()));
        let mut heap_output = Vec::new();
        heap.set_failpoint(ReserveStage::SnapshotBuffer);
        assert_eq!(
            heap.snapshot_into(&mut heap_output),
            Err(CapacityError::ReservationFailed(
                ReserveStage::SnapshotBuffer
            ))
        );
        assert!(heap_output.is_empty());
        assert_eq!(heap.pending_len(), 1);
        heap.set_failpoint(ReserveStage::DispatchBuffer);
        assert_eq!(
            heap.dispatch_through_into(horizon, &mut heap_output),
            Err(CapacityError::ReservationFailed(
                ReserveStage::DispatchBuffer
            ))
        );
        assert!(heap_output.is_empty());
        assert_eq!(heap.pending_len(), 1);
    }

    #[test]
    fn heap_compaction_success_removes_stale_entries_before_next_insert() {
        let clock = domain();
        let first = deadline(&clock, 1, 1, 1, 1);
        let replacement = deadline(&clock, 2, 1, 1, 2);
        let second = deadline(&clock, 3, 1, 2, 1);
        let mut agenda = FallibleBinaryHeapAgenda::new(4, 3, 1);

        assert_eq!(agenda.schedule(first), Ok(()));
        assert_eq!(agenda.schedule(replacement.clone()), Ok(()));
        assert_eq!(agenda.stale_len(), 1);
        assert_eq!(agenda.schedule(second), Ok(()));
        assert_eq!(agenda.pending_len(), 2);
        assert_eq!(agenda.heap_len(), 2);
        assert_eq!(agenda.stale_len(), 0);
        assert!(agenda.logical_snapshot().contains(&replacement));
    }

    #[test]
    fn heap_pending_and_physical_capacity_limits_reject_atomically() {
        let clock = domain();
        let first = deadline(&clock, 1, 1, 1, 1);
        let second = deadline(&clock, 2, 1, 2, 1);
        let replacement = deadline(&clock, 3, 1, 1, 2);

        let mut pending_limited = FallibleBinaryHeapAgenda::new(1, 4, 2);
        assert_eq!(pending_limited.schedule(first.clone()), Ok(()));
        let before = pending_limited.logical_snapshot();
        assert_eq!(
            pending_limited.schedule(second.clone()),
            Err(CapacityError::CapacityExceeded)
        );
        assert_eq!(pending_limited.logical_snapshot(), before);

        let mut heap_limited = FallibleBinaryHeapAgenda::new(2, 1, 1);
        assert_eq!(heap_limited.schedule(first), Ok(()));
        assert_eq!(heap_limited.schedule(replacement.clone()), Ok(()));
        assert_eq!(heap_limited.heap_len(), 1);
        assert_eq!(heap_limited.stale_len(), 0);
        let before = heap_limited.logical_snapshot();
        assert_eq!(
            heap_limited.schedule(second),
            Err(CapacityError::CapacityExceeded)
        );
        assert_eq!(heap_limited.logical_snapshot(), before);
        assert_eq!(heap_limited.heap_len(), 1);
    }

    #[test]
    fn heap_exact_generation_cancel_is_allocation_free_and_keeps_stale_bounded() {
        let clock = domain();
        let first = deadline(&clock, 1, 1, 1, 1);
        let replacement = deadline(&clock, 2, 1, 1, 2);
        let mut agenda = FallibleBinaryHeapAgenda::new(2, 3, 1);

        assert_eq!(agenda.schedule(first), Ok(()));
        assert_eq!(agenda.schedule(replacement), Ok(()));
        assert!(!agenda.cancel(1, 1, 1));
        assert!(agenda.cancel(1, 1, 2));
        assert_eq!(agenda.pending_len(), 0);
        assert_eq!(agenda.stale_len(), 2);
        assert_eq!(agenda.heap_len(), 2);
    }
}
