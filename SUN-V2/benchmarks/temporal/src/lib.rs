//! Disposable, testable candidates for temporal agenda benchmarking.
//!
//! Same-time events are emitted as a bucket. Canonical identity ordering inside
//! a bucket is for reproducible observation only; it is not physical precedence.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::mem::size_of;

use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime, RationalInstant};

type EventKey = (u32, u64);
type OrderKey = (u128, u32, u64, u64, u64);

const DIGEST_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const DIGEST_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deadline {
    pub at: u128,
    pub owner: u32,
    pub id: u64,
    pub generation: u64,
    pub payload: u64,
}

impl Deadline {
    fn event_key(&self) -> EventKey {
        (self.owner, self.id)
    }

    fn order_key(&self) -> OrderKey {
        (self.at, self.owner, self.id, self.generation, self.payload)
    }
}

impl Ord for Deadline {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order_key().cmp(&other.order_key())
    }
}

impl PartialOrd for Deadline {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DispatchBatch {
    pub at: u128,
    pub events: Vec<Deadline>,
}

/// Groups equal-time events so downstream arbitration can observe simultaneity.
/// Sorting by stable identity is only a canonical representation of the bucket.
pub fn group_by_time(mut events: Vec<Deadline>) -> Vec<DispatchBatch> {
    events.sort();
    let mut batches: Vec<DispatchBatch> = Vec::new();

    for event in events {
        if let Some(last) = batches.last_mut()
            && last.at == event.at
        {
            last.events.push(event);
            continue;
        }
        batches.push(DispatchBatch {
            at: event.at,
            events: vec![event],
        });
    }

    batches
}

pub trait Agenda: Default {
    fn schedule(&mut self, event: Deadline) -> bool;
    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool;
    fn dispatch_through(&mut self, horizon: u128) -> Vec<Deadline>;
    fn snapshot(&self) -> Vec<Deadline>;
    fn pending_len(&self) -> usize;
    fn stale_len(&self) -> usize;
    fn storage_estimate_bytes(&self) -> usize;
}

#[derive(Default)]
pub struct SortedVecAgenda {
    events: Vec<Deadline>,
}

impl Agenda for SortedVecAgenda {
    fn schedule(&mut self, event: Deadline) -> bool {
        let key = event.event_key();
        if let Some(index) = self
            .events
            .iter()
            .position(|current| current.event_key() == key)
        {
            if self.events[index].generation >= event.generation {
                return false;
            }
            self.events.remove(index);
        }

        let index = self
            .events
            .binary_search(&event)
            .unwrap_or_else(|index| index);
        self.events.insert(index, event);
        true
    }

    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool {
        let key = (owner, id);
        let Some(index) = self
            .events
            .iter()
            .position(|event| event.event_key() == key && event.generation == generation)
        else {
            return false;
        };
        self.events.remove(index);
        true
    }

    fn dispatch_through(&mut self, horizon: u128) -> Vec<Deadline> {
        let due_count = self.events.partition_point(|event| event.at <= horizon);
        self.events.drain(..due_count).collect()
    }

    fn snapshot(&self) -> Vec<Deadline> {
        self.events.clone()
    }

    fn pending_len(&self) -> usize {
        self.events.len()
    }

    fn stale_len(&self) -> usize {
        0
    }

    fn storage_estimate_bytes(&self) -> usize {
        self.events.capacity() * size_of::<Deadline>()
    }
}

#[derive(Default)]
pub struct BinaryHeapAgenda {
    heap: BinaryHeap<Reverse<Deadline>>,
    active: HashMap<EventKey, Deadline>,
}

impl Agenda for BinaryHeapAgenda {
    fn schedule(&mut self, event: Deadline) -> bool {
        let key = event.event_key();
        if self
            .active
            .get(&key)
            .is_some_and(|current| current.generation >= event.generation)
        {
            return false;
        }
        self.active.insert(key, event.clone());
        self.heap.push(Reverse(event));
        true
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

    fn dispatch_through(&mut self, horizon: u128) -> Vec<Deadline> {
        let mut due = Vec::new();
        while self
            .heap
            .peek()
            .is_some_and(|Reverse(event)| event.at <= horizon)
        {
            let Reverse(event) = self.heap.pop().expect("peeked heap entry must exist");
            if self.active.get(&event.event_key()) == Some(&event) {
                self.active.remove(&event.event_key());
                due.push(event);
            }
        }
        due
    }

    fn snapshot(&self) -> Vec<Deadline> {
        let mut events: Vec<_> = self.active.values().cloned().collect();
        events.sort();
        events
    }

    fn pending_len(&self) -> usize {
        self.active.len()
    }

    fn stale_len(&self) -> usize {
        self.heap.len().saturating_sub(self.active.len())
    }

    fn storage_estimate_bytes(&self) -> usize {
        self.heap.capacity() * size_of::<Reverse<Deadline>>()
            + self.active.capacity() * size_of::<(EventKey, Deadline)>()
    }
}

#[derive(Default)]
pub struct BTreeAgenda {
    events: BTreeMap<OrderKey, Deadline>,
    index: HashMap<EventKey, OrderKey>,
}

impl Agenda for BTreeAgenda {
    fn schedule(&mut self, event: Deadline) -> bool {
        let key = event.event_key();
        if let Some(old_order) = self.index.get(&key).copied() {
            if old_order.3 >= event.generation {
                return false;
            }
            self.events.remove(&old_order);
        }

        let order = event.order_key();
        self.events.insert(order, event);
        self.index.insert(key, order);
        true
    }

    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool {
        let key = (owner, id);
        let Some(order) = self.index.get(&key).copied() else {
            return false;
        };
        if order.3 != generation {
            return false;
        }
        self.index.remove(&key);
        self.events.remove(&order);
        true
    }

    fn dispatch_through(&mut self, horizon: u128) -> Vec<Deadline> {
        let mut due = Vec::new();
        while self
            .events
            .first_key_value()
            .is_some_and(|(order, _)| order.0 <= horizon)
        {
            let (_, event) = self
                .events
                .pop_first()
                .expect("first tree entry must exist");
            self.index.remove(&event.event_key());
            due.push(event);
        }
        due
    }

    fn snapshot(&self) -> Vec<Deadline> {
        self.events.values().cloned().collect()
    }

    fn pending_len(&self) -> usize {
        self.events.len()
    }

    fn stale_len(&self) -> usize {
        0
    }

    fn storage_estimate_bytes(&self) -> usize {
        self.events.len() * (size_of::<OrderKey>() + size_of::<Deadline>() + 32)
            + self.index.capacity() * size_of::<(EventKey, OrderKey)>()
    }
}

#[derive(Clone, Debug)]
pub enum Operation {
    Schedule(Deadline),
    Cancel {
        owner: u32,
        id: u64,
        generation: u64,
    },
    Dispatch(u128),
    Snapshot,
}

#[derive(Clone, Debug)]
pub struct Workload {
    pub name: &'static str,
    pub operations: Vec<Operation>,
}

#[derive(Clone, Copy, Debug)]
pub struct WorkloadResult {
    pub digest: u64,
    pub peak_pending: usize,
    pub peak_stale: usize,
    pub peak_storage_estimate_bytes: usize,
    pub final_pending: usize,
    pub final_stale: usize,
}

pub fn run_workload<A: Agenda>(workload: &Workload) -> WorkloadResult {
    let mut agenda = A::default();
    let mut digest = DIGEST_OFFSET;
    let mut peak_pending = 0;
    let mut peak_stale = 0;
    let mut peak_storage_estimate_bytes = 0;

    for operation in &workload.operations {
        match operation {
            Operation::Schedule(event) => {
                digest = mix(digest, if agenda.schedule(event.clone()) { 1 } else { 0 });
            }
            Operation::Cancel {
                owner,
                id,
                generation,
            } => {
                digest = mix(
                    digest,
                    if agenda.cancel(*owner, *id, *generation) {
                        1
                    } else {
                        0
                    },
                );
            }
            Operation::Dispatch(horizon) => {
                let batches = group_by_time(agenda.dispatch_through(*horizon));
                digest = mix(digest, batches.len() as u64);
                for batch in batches {
                    digest = mix_u128(digest, batch.at);
                    digest = mix(digest, batch.events.len() as u64);
                    for event in batch.events {
                        digest = mix_deadline(digest, &event);
                    }
                }
            }
            Operation::Snapshot => {
                let snapshot = agenda.snapshot();
                digest = mix(digest, snapshot.len() as u64);
                for event in snapshot {
                    digest = mix_deadline(digest, &event);
                }
            }
        }

        peak_pending = peak_pending.max(agenda.pending_len());
        peak_stale = peak_stale.max(agenda.stale_len());
        peak_storage_estimate_bytes =
            peak_storage_estimate_bytes.max(agenda.storage_estimate_bytes());
    }

    let final_pending = agenda.pending_len();
    let final_stale = agenda.stale_len();
    for event in agenda.snapshot() {
        digest = mix_deadline(digest, &event);
    }

    WorkloadResult {
        digest,
        peak_pending,
        peak_stale,
        peak_storage_estimate_bytes,
        final_pending,
        final_stale,
    }
}

fn mix(state: u64, value: u64) -> u64 {
    (state ^ value).wrapping_mul(DIGEST_PRIME)
}

fn mix_u128(mut state: u64, value: u128) -> u64 {
    for byte in value.to_le_bytes() {
        state = mix(state, u64::from(byte));
    }
    state
}

fn mix_deadline(mut state: u64, event: &Deadline) -> u64 {
    state = mix_u128(state, event.at);
    state = mix(state, u64::from(event.owner));
    state = mix(state, event.id);
    state = mix(state, event.generation);
    mix(state, event.payload)
}

#[derive(Clone, Copy)]
enum Density {
    Sparse,
    Dense,
    Burst,
    Replacement,
    Snapshot,
    NearLimit,
}

struct XorShift64(u64);

impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }
}

fn make_workload(
    name: &'static str,
    count: u64,
    density: Density,
    cancel_every: u64,
    replace_every: u64,
    dispatch_every: u64,
    snapshot_every: u64,
) -> Workload {
    let mut rng = XorShift64(0x9e37_79b9_7f4a_7c15 ^ count);
    let mut operations = Vec::with_capacity((count as usize) * 5 + 2);

    for index in 0..count {
        let owner = (index % 4) as u32;
        let id = index;
        let random = rng.next();
        let at = match density {
            Density::Sparse => u128::from(index * 100 + random % 50),
            Density::Dense => u128::from(random % 64),
            Density::Burst => 17,
            Density::Replacement => u128::from(random % 256),
            Density::Snapshot => u128::from(index * 3 + random % 3),
            Density::NearLimit => u128::MAX - u128::from(random % 10_000),
        };
        let first = Deadline {
            at,
            owner,
            id,
            generation: 1,
            payload: rng.next(),
        };
        operations.push(Operation::Schedule(first));

        if cancel_every > 0 && index % cancel_every == 0 {
            operations.push(Operation::Cancel {
                owner,
                id,
                generation: 1,
            });
        }

        if replace_every > 0 && index % replace_every == 0 {
            let delta = u128::from(rng.next() % 31 + 1);
            let replacement_at = if at > u128::MAX - delta {
                at - delta
            } else {
                at + delta
            };
            operations.push(Operation::Schedule(Deadline {
                at: replacement_at,
                owner,
                id,
                generation: 2,
                payload: rng.next(),
            }));
        }

        if dispatch_every > 0 && index % dispatch_every == 0 {
            let horizon = match density {
                Density::Sparse => u128::from(index * 50),
                Density::Dense => u128::from(index * 64 / count),
                Density::Burst => 0,
                Density::Replacement => u128::from(index * 256 / count),
                Density::Snapshot => u128::from(index * 3),
                Density::NearLimit => u128::MAX - u128::from(count.saturating_sub(index) * 8),
            };
            operations.push(Operation::Dispatch(horizon));
        }

        if snapshot_every > 0 && index % snapshot_every == 0 {
            operations.push(Operation::Snapshot);
        }
    }

    operations.push(Operation::Dispatch(u128::MAX));
    operations.push(Operation::Snapshot);
    Workload { name, operations }
}

pub fn standard_workloads() -> Vec<Workload> {
    vec![
        make_workload("sparse", 1_024, Density::Sparse, 13, 17, 64, 257),
        make_workload("dense_ties", 1_024, Density::Dense, 7, 11, 128, 31),
        make_workload("simultaneous_burst", 1_024, Density::Burst, 0, 0, 0, 0),
        make_workload(
            "replacement_heavy",
            1_024,
            Density::Replacement,
            0,
            1,
            32,
            128,
        ),
        make_workload("snapshot_heavy", 512, Density::Snapshot, 19, 23, 16, 4),
        make_workload("near_u128_limit", 512, Density::NearLimit, 17, 31, 8, 128),
    ]
}


type RationalOrderKey = (RationalInstant, u32, u64, u64, u64);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RationalDeadline {
    pub at: RationalInstant,
    pub owner: u32,
    pub id: u64,
    pub generation: u64,
    pub payload: u64,
}

impl RationalDeadline {
    fn event_key(&self) -> EventKey {
        (self.owner, self.id)
    }

    fn order_key(&self) -> RationalOrderKey {
        (self.at, self.owner, self.id, self.generation, self.payload)
    }
}

impl Ord for RationalDeadline {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order_key().cmp(&other.order_key())
    }
}

impl PartialOrd for RationalDeadline {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RationalDispatchBatch {
    pub at: RationalInstant,
    pub events: Vec<RationalDeadline>,
}

/// Groups deadlines at exactly equal rational instants. Identity ordering is
/// canonical output only; it does not assign physical precedence.
pub fn group_by_rational_time(
    mut events: Vec<RationalDeadline>,
) -> Vec<RationalDispatchBatch> {
    events.sort();
    let mut batches: Vec<RationalDispatchBatch> = Vec::new();

    for event in events {
        if let Some(last) = batches.last_mut()
            && last.at == event.at
        {
            last.events.push(event);
            continue;
        }
        batches.push(RationalDispatchBatch {
            at: event.at,
            events: vec![event],
        });
    }

    batches
}

pub trait RationalAgenda: Default {
    fn schedule(&mut self, event: RationalDeadline) -> bool;
    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool;
    fn dispatch_through(&mut self, horizon: RationalInstant) -> Vec<RationalDeadline>;
    fn snapshot(&self) -> Vec<RationalDeadline>;
    fn pending_len(&self) -> usize;
    fn stale_len(&self) -> usize;
    fn storage_estimate_bytes(&self) -> usize;
}

#[derive(Default)]
pub struct SortedVecRationalAgenda {
    events: Vec<RationalDeadline>,
}

impl RationalAgenda for SortedVecRationalAgenda {
    fn schedule(&mut self, event: RationalDeadline) -> bool {
        let key = event.event_key();
        if let Some(index) = self
            .events
            .iter()
            .position(|current| current.event_key() == key)
        {
            if self.events[index].generation >= event.generation {
                return false;
            }
            self.events.remove(index);
        }

        let index = self
            .events
            .binary_search(&event)
            .unwrap_or_else(|index| index);
        self.events.insert(index, event);
        true
    }

    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool {
        let key = (owner, id);
        let Some(index) = self
            .events
            .iter()
            .position(|event| event.event_key() == key && event.generation == generation)
        else {
            return false;
        };
        self.events.remove(index);
        true
    }

    fn dispatch_through(&mut self, horizon: RationalInstant) -> Vec<RationalDeadline> {
        let due_count = self.events.partition_point(|event| event.at <= horizon);
        self.events.drain(..due_count).collect()
    }

    fn snapshot(&self) -> Vec<RationalDeadline> {
        self.events.clone()
    }

    fn pending_len(&self) -> usize {
        self.events.len()
    }

    fn stale_len(&self) -> usize {
        0
    }

    fn storage_estimate_bytes(&self) -> usize {
        self.events.capacity() * size_of::<RationalDeadline>()
    }
}

#[derive(Default)]
pub struct BinaryHeapRationalAgenda {
    heap: BinaryHeap<Reverse<RationalDeadline>>,
    active: HashMap<EventKey, RationalDeadline>,
}

impl RationalAgenda for BinaryHeapRationalAgenda {
    fn schedule(&mut self, event: RationalDeadline) -> bool {
        let key = event.event_key();
        if self
            .active
            .get(&key)
            .is_some_and(|current| current.generation >= event.generation)
        {
            return false;
        }
        self.active.insert(key, event.clone());
        self.heap.push(Reverse(event));
        true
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

    fn dispatch_through(&mut self, horizon: RationalInstant) -> Vec<RationalDeadline> {
        let mut due = Vec::new();
        while self
            .heap
            .peek()
            .is_some_and(|Reverse(event)| event.at <= horizon)
        {
            let Reverse(event) = self.heap.pop().expect("peeked heap entry must exist");
            if self.active.get(&event.event_key()) == Some(&event) {
                self.active.remove(&event.event_key());
                due.push(event);
            }
        }
        due
    }

    fn snapshot(&self) -> Vec<RationalDeadline> {
        let mut events: Vec<_> = self.active.values().cloned().collect();
        events.sort();
        events
    }

    fn pending_len(&self) -> usize {
        self.active.len()
    }

    fn stale_len(&self) -> usize {
        self.heap.len().saturating_sub(self.active.len())
    }

    fn storage_estimate_bytes(&self) -> usize {
        self.heap.capacity() * size_of::<Reverse<RationalDeadline>>()
            + self.active.capacity() * size_of::<(EventKey, RationalDeadline)>()
    }
}

#[derive(Default)]
pub struct BTreeRationalAgenda {
    events: BTreeMap<RationalOrderKey, RationalDeadline>,
    index: HashMap<EventKey, RationalOrderKey>,
}

impl RationalAgenda for BTreeRationalAgenda {
    fn schedule(&mut self, event: RationalDeadline) -> bool {
        let key = event.event_key();
        if let Some(old_order) = self.index.get(&key).copied() {
            if old_order.3 >= event.generation {
                return false;
            }
            self.events.remove(&old_order);
        }

        let order = event.order_key();
        self.events.insert(order, event);
        self.index.insert(key, order);
        true
    }

    fn cancel(&mut self, owner: u32, id: u64, generation: u64) -> bool {
        let key = (owner, id);
        let Some(order) = self.index.get(&key).copied() else {
            return false;
        };
        if order.3 != generation {
            return false;
        }
        self.index.remove(&key);
        self.events.remove(&order);
        true
    }

    fn dispatch_through(&mut self, horizon: RationalInstant) -> Vec<RationalDeadline> {
        let mut due = Vec::new();
        while self
            .events
            .first_key_value()
            .is_some_and(|(order, _)| order.0 <= horizon)
        {
            let (_, event) = self
                .events
                .pop_first()
                .expect("first tree entry must exist");
            self.index.remove(&event.event_key());
            due.push(event);
        }
        due
    }

    fn snapshot(&self) -> Vec<RationalDeadline> {
        self.events.values().cloned().collect()
    }

    fn pending_len(&self) -> usize {
        self.events.len()
    }

    fn stale_len(&self) -> usize {
        0
    }

    fn storage_estimate_bytes(&self) -> usize {
        self.events.len()
            * (size_of::<RationalOrderKey>() + size_of::<RationalDeadline>() + 32)
            + self.index.capacity() * size_of::<(EventKey, RationalOrderKey)>()
    }
}

#[derive(Clone, Debug)]
pub enum RationalOperation {
    Schedule(RationalDeadline),
    Cancel {
        owner: u32,
        id: u64,
        generation: u64,
    },
    Dispatch(RationalInstant),
    Snapshot,
}

#[derive(Clone, Debug)]
pub struct RationalWorkload {
    pub name: &'static str,
    pub operations: Vec<RationalOperation>,
}

pub fn run_rational_workload<A: RationalAgenda>(workload: &RationalWorkload) -> WorkloadResult {
    let mut agenda = A::default();
    let mut digest = DIGEST_OFFSET;
    let mut peak_pending = 0;
    let mut peak_stale = 0;
    let mut peak_storage_estimate_bytes = 0;

    for operation in &workload.operations {
        match operation {
            RationalOperation::Schedule(event) => {
                digest = mix(digest, if agenda.schedule(event.clone()) { 1 } else { 0 });
            }
            RationalOperation::Cancel {
                owner,
                id,
                generation,
            } => {
                digest = mix(
                    digest,
                    if agenda.cancel(*owner, *id, *generation) {
                        1
                    } else {
                        0
                    },
                );
            }
            RationalOperation::Dispatch(horizon) => {
                let batches = group_by_rational_time(agenda.dispatch_through(*horizon));
                digest = mix(digest, batches.len() as u64);
                for batch in batches {
                    digest = mix_rational(digest, batch.at);
                    digest = mix(digest, batch.events.len() as u64);
                    for event in batch.events {
                        digest = mix_rational_deadline(digest, &event);
                    }
                }
            }
            RationalOperation::Snapshot => {
                let snapshot = agenda.snapshot();
                digest = mix(digest, snapshot.len() as u64);
                for event in snapshot {
                    digest = mix_rational_deadline(digest, &event);
                }
            }
        }

        peak_pending = peak_pending.max(agenda.pending_len());
        peak_stale = peak_stale.max(agenda.stale_len());
        peak_storage_estimate_bytes =
            peak_storage_estimate_bytes.max(agenda.storage_estimate_bytes());
    }

    let final_pending = agenda.pending_len();
    let final_stale = agenda.stale_len();
    for event in agenda.snapshot() {
        digest = mix_rational_deadline(digest, &event);
    }

    WorkloadResult {
        digest,
        peak_pending,
        peak_stale,
        peak_storage_estimate_bytes,
        final_pending,
        final_stale,
    }
}

fn mix_rational(mut state: u64, at: RationalInstant) -> u64 {
    state = mix_u128(state, at.whole_ticks().ticks());
    state = mix(state, at.fractional_numerator());
    mix(state, at.fractional_denominator())
}

fn mix_rational_deadline(mut state: u64, event: &RationalDeadline) -> u64 {
    state = mix_rational(state, event.at);
    state = mix(state, u64::from(event.owner));
    state = mix(state, event.id);
    state = mix(state, event.generation);
    mix(state, event.payload)
}

fn rational_edge(domain: &ClockDomain, index: u128) -> RationalInstant {
    // Workload indices are one-based: with non-zero phase, edge zero may
    // denote an edge before the current coordinate rather than a future edge.
    domain
        .edge_time_after(index.max(1))
        .expect("bounded rational workload edge must be representable")
}

#[derive(Clone, Copy)]
struct WorkloadCadence {
    cancel_every: u64,
    replace_every: u64,
    dispatch_every: u64,
    snapshot_every: u64,
}

#[derive(Clone, Copy)]
struct RationalClock {
    ratio: ClockRatio,
    phase: u128,
}

fn make_rational_workload(
    name: &'static str,
    count: u64,
    density: Density,
    cadence: WorkloadCadence,
    clock: RationalClock,
) -> RationalWorkload {
    let WorkloadCadence {
        cancel_every,
        replace_every,
        dispatch_every,
        snapshot_every,
    } = cadence;
    let RationalClock { ratio, phase } = clock;
    let start = if matches!(density, Density::NearLimit) {
        u128::MAX - 40_000
    } else {
        0
    };
    let domain = ClockDomain::with_phase(ratio, MachineTime::from_ticks(start), phase)
        .expect("candidate phase must be legal");
    let mut rng = XorShift64(0x517c_c1b7_2722_0a95 ^ count);
    let mut operations = Vec::with_capacity((count as usize) * 5 + 2);
    let mut max_index = 0_u128;

    for index in 0..count {
        let owner = (index % 4) as u32;
        let id = index;
        let random = rng.next();
        let edge_index = match density {
            Density::Sparse => u128::from(index) * 100 + u128::from(random % 50),
            Density::Dense => u128::from(random % 64),
            Density::Burst => 17,
            Density::Replacement => u128::from(random % 256),
            Density::Snapshot => u128::from(index) * 3 + u128::from(random % 3),
            Density::NearLimit => 30_000 - u128::from(random % 10_000),
        };
        max_index = max_index.max(edge_index);
        let first = RationalDeadline {
            at: rational_edge(&domain, edge_index),
            owner,
            id,
            generation: 1,
            payload: rng.next(),
        };
        operations.push(RationalOperation::Schedule(first));

        if cancel_every > 0 && index % cancel_every == 0 {
            operations.push(RationalOperation::Cancel {
                owner,
                id,
                generation: 1,
            });
        }

        if replace_every > 0 && index % replace_every == 0 {
            let delta = u128::from(rng.next() % 31 + 1);
            let replacement_index = edge_index + delta;
            max_index = max_index.max(replacement_index);
            operations.push(RationalOperation::Schedule(RationalDeadline {
                at: rational_edge(&domain, replacement_index),
                owner,
                id,
                generation: 2,
                payload: rng.next(),
            }));
        }

        if dispatch_every > 0 && index % dispatch_every == 0 {
            let horizon_index = match density {
                Density::Sparse => u128::from(index) * 50,
                Density::Dense => u128::from(index) * 64 / u128::from(count),
                Density::Burst => 0,
                Density::Replacement => u128::from(index) * 256 / u128::from(count),
                Density::Snapshot => u128::from(index) * 3,
                Density::NearLimit => 25_000 + u128::from(index) * 8 / u128::from(count),
            };
            max_index = max_index.max(horizon_index);
            operations.push(RationalOperation::Dispatch(rational_edge(
                &domain,
                horizon_index,
            )));
        }

        if snapshot_every > 0 && index % snapshot_every == 0 {
            operations.push(RationalOperation::Snapshot);
        }
    }

    operations.push(RationalOperation::Dispatch(rational_edge(&domain, max_index + 1)));
    operations.push(RationalOperation::Snapshot);
    RationalWorkload { name, operations }
}

pub fn standard_rational_workloads(
    ratio: ClockRatio,
    phase: u128,
) -> Vec<RationalWorkload> {
    let clock = RationalClock { ratio, phase };
    vec![
        make_rational_workload(
            "rational_sparse",
            1_024,
            Density::Sparse,
            WorkloadCadence {
                cancel_every: 13,
                replace_every: 17,
                dispatch_every: 64,
                snapshot_every: 257,
            },
            clock,
        ),
        make_rational_workload(
            "rational_dense_ties",
            1_024,
            Density::Dense,
            WorkloadCadence {
                cancel_every: 7,
                replace_every: 11,
                dispatch_every: 128,
                snapshot_every: 31,
            },
            clock,
        ),
        make_rational_workload(
            "rational_simultaneous_burst",
            1_024,
            Density::Burst,
            WorkloadCadence {
                cancel_every: 0,
                replace_every: 0,
                dispatch_every: 0,
                snapshot_every: 0,
            },
            clock,
        ),
        make_rational_workload(
            "rational_replacement_heavy",
            1_024,
            Density::Replacement,
            WorkloadCadence {
                cancel_every: 0,
                replace_every: 1,
                dispatch_every: 32,
                snapshot_every: 128,
            },
            clock,
        ),
        make_rational_workload(
            "rational_snapshot_heavy",
            512,
            Density::Snapshot,
            WorkloadCadence {
                cancel_every: 19,
                replace_every: 23,
                dispatch_every: 16,
                snapshot_every: 4,
            },
            clock,
        ),
        make_rational_workload(
            "rational_near_u128_limit",
            512,
            Density::NearLimit,
            WorkloadCadence {
                cancel_every: 17,
                replace_every: 31,
                dispatch_every: 8,
                snapshot_every: 128,
            },
            clock,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_agendas_produce_identical_dispatch_and_snapshot_traces() {
        for workload in standard_workloads() {
            let sorted = run_workload::<SortedVecAgenda>(&workload);
            let heap = run_workload::<BinaryHeapAgenda>(&workload);
            let tree = run_workload::<BTreeAgenda>(&workload);

            assert_eq!(
                sorted.digest, heap.digest,
                "heap diverged: {}",
                workload.name
            );
            assert_eq!(
                sorted.digest, tree.digest,
                "tree diverged: {}",
                workload.name
            );
            assert_eq!(
                sorted.peak_pending, heap.peak_pending,
                "heap pending: {}",
                workload.name
            );
            assert_eq!(
                sorted.peak_pending, tree.peak_pending,
                "tree pending: {}",
                workload.name
            );
            assert_eq!(
                sorted.final_pending, 0,
                "sorted final pending: {}",
                workload.name
            );
            assert_eq!(
                heap.final_pending, 0,
                "heap final pending: {}",
                workload.name
            );
            assert_eq!(
                tree.final_pending, 0,
                "tree final pending: {}",
                workload.name
            );
        }
    }

    #[test]
    fn simultaneous_deadlines_are_grouped_without_insertion_order_semantics() {
        let mut agenda = SortedVecAgenda::default();
        for id in [30, 10, 20] {
            assert!(agenda.schedule(Deadline {
                at: 7,
                owner: 1,
                id,
                generation: 1,
                payload: id,
            }));
        }

        let batches = group_by_time(agenda.dispatch_through(7));
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].at, 7);
        assert_eq!(
            batches[0]
                .events
                .iter()
                .map(|event| event.id)
                .collect::<Vec<_>>(),
            vec![10, 20, 30]
        );
    }

    #[test]
    fn generation_replacement_and_exact_cancel_are_consistent() {
        fn check<A: Agenda + Default>() {
            let mut agenda = A::default();
            assert!(agenda.schedule(Deadline {
                at: 10,
                owner: 2,
                id: 9,
                generation: 1,
                payload: 1,
            }));
            assert!(!agenda.schedule(Deadline {
                at: 11,
                owner: 2,
                id: 9,
                generation: 1,
                payload: 2,
            }));
            assert!(agenda.schedule(Deadline {
                at: 12,
                owner: 2,
                id: 9,
                generation: 2,
                payload: 3,
            }));
            assert!(!agenda.cancel(2, 9, 1));
            assert!(agenda.cancel(2, 9, 2));
            assert_eq!(agenda.pending_len(), 0);
        }

        check::<SortedVecAgenda>();
        check::<BinaryHeapAgenda>();
        check::<BTreeAgenda>();
    }

    #[test]
    fn all_rational_agendas_produce_identical_traces_for_fractional_profiles() {
        let scenarios = [
            (ClockRatio::new(3, 2).unwrap(), 1),
            (
                ClockRatio::new(10_640_684, 3_546_893).unwrap(),
                3_546_892,
            ),
        ];

        for (ratio, phase) in scenarios {
            for workload in standard_rational_workloads(ratio, phase) {
                let sorted = run_rational_workload::<SortedVecRationalAgenda>(&workload);
                let heap = run_rational_workload::<BinaryHeapRationalAgenda>(&workload);
                let tree = run_rational_workload::<BTreeRationalAgenda>(&workload);

                assert_eq!(
                    sorted.digest, heap.digest,
                    "rational heap diverged: {}",
                    workload.name
                );
                assert_eq!(
                    sorted.digest, tree.digest,
                    "rational tree diverged: {}",
                    workload.name
                );
                assert_eq!(sorted.final_pending, 0, "sorted pending: {}", workload.name);
                assert_eq!(heap.final_pending, 0, "heap pending: {}", workload.name);
                assert_eq!(tree.final_pending, 0, "tree pending: {}", workload.name);
                assert_eq!(sorted.final_stale, 0, "sorted stale: {}", workload.name);
                assert_eq!(heap.final_stale, 0, "heap stale: {}", workload.name);
                assert_eq!(tree.final_stale, 0, "tree stale: {}", workload.name);
            }
        }
    }

    #[test]
    fn rational_simultaneous_events_group_exactly_without_collapsing_fractional_edges() {
        let domain = ClockDomain::with_phase(
            ClockRatio::new(3, 2).unwrap(),
            MachineTime::ZERO,
            1,
        )
        .unwrap();
        let first = domain.edge_time_after(1).unwrap();
        let second = domain.edge_time_after(2).unwrap();
        assert_ne!(first, second);

        let mut agenda = SortedVecRationalAgenda::default();
        for id in [30, 10, 20] {
            assert!(agenda.schedule(RationalDeadline {
                at: first,
                owner: 1,
                id,
                generation: 1,
                payload: id,
            }));
        }
        assert!(agenda.schedule(RationalDeadline {
            at: second,
            owner: 1,
            id: 40,
            generation: 1,
            payload: 40,
        }));

        let batches = group_by_rational_time(agenda.dispatch_through(first));
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].at, first);
        assert_eq!(
            batches[0]
                .events
                .iter()
                .map(|event| event.id)
                .collect::<Vec<_>>(),
            vec![10, 20, 30]
        );
        assert_eq!(agenda.pending_len(), 1);
        assert_eq!(agenda.snapshot()[0].at, second);
    }

    #[test]
    fn rational_generation_replacement_and_exact_cancel_are_consistent() {
        let domain = ClockDomain::new(ClockRatio::new(3, 2).unwrap(), MachineTime::ZERO);
        let first = domain.edge_time_after(1).unwrap();
        let second = domain.edge_time_after(2).unwrap();

        fn check<A: RationalAgenda + Default>(first: RationalInstant, second: RationalInstant) {
            let mut agenda = A::default();
            assert!(agenda.schedule(RationalDeadline {
                at: first,
                owner: 2,
                id: 9,
                generation: 1,
                payload: 1,
            }));
            assert!(!agenda.schedule(RationalDeadline {
                at: second,
                owner: 2,
                id: 9,
                generation: 1,
                payload: 2,
            }));
            assert!(agenda.schedule(RationalDeadline {
                at: second,
                owner: 2,
                id: 9,
                generation: 2,
                payload: 3,
            }));
            assert!(!agenda.cancel(2, 9, 1));
            assert!(agenda.cancel(2, 9, 2));
            assert_eq!(agenda.pending_len(), 0);
        }

        check::<SortedVecRationalAgenda>(first, second);
        check::<BinaryHeapRationalAgenda>(first, second);
        check::<BTreeRationalAgenda>(first, second);
    }
}
