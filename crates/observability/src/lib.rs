//! Bounded, allocation-free diagnostic capture primitives for SUN V2.
//!
//! This crate deliberately does not provide logging, formatting, timestamps,
//! filesystem access, synchronization, panic hooks, or host/UI integration.
//! A machine worker owns a DiagnosticRing and records compact events;
//! the host may copy retained events after a controlled stop boundary.

#![forbid(unsafe_code)]

pub mod logging;

/// Stable high-level category for a selected diagnostic event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum EventKind {
    Checkpoint = 0,
    Fault = 1,
    BusSample = 2,
    BusCommit = 3,
    Wait = 4,
    Interrupt = 5,
    WorkerTransition = 6,
}

/// Broad owner/subsystem associated with an event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Subsystem {
    Machine = 0,
    Chronos = 1,
    Z80 = 2,
    Bus = 3,
    Memory = 4,
    Vdp = 5,
    Psg = 6,
    Host = 7,
}

/// Compact event payload accepted by the RAM-only ring.
///
/// All fields are fixed-size numeric values or enums. The payload deliberately
/// has no String, Vec, arbitrary byte buffer, wall-clock timestamp, or virtual
/// time representation. A future integration may attach a timestamp only
/// after the relevant CHRONOS representation is stable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DiagnosticEventData {
    pub kind: EventKind,
    pub subsystem: Subsystem,
    /// Stable call-site/stage identifier defined by the owning subsystem.
    pub site_id: u16,
    /// Subsystem-defined event or fault code.
    pub code: u16,
    pub pc: Option<u16>,
    pub opcode: Option<u8>,
    pub prefix: Option<u8>,
    pub address: Option<u16>,
    /// Numeric context whose interpretation is defined by (subsystem, code).
    pub detail_a: u64,
    pub detail_b: u64,
}

/// Event stored in the ring, with a monotonically saturating capture sequence.
///
/// The sequence describes diagnostic capture order only. It is not a hardware
/// timestamp and must not be used to infer physical precedence between events.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DiagnosticEvent {
    pub sequence: u64,
    pub data: DiagnosticEventData,
}

/// Fixed-capacity single-writer diagnostic ring.
///
/// The ring owns its storage inline, performs no heap allocation after
/// construction, and requires exclusive mutable access for recording. This
/// makes ownership naturally compatible with a single machine worker and
/// avoids locks in the event-capture path.
///
/// When full, the oldest event is overwritten. overwritten_count saturates
/// rather than wrapping. Capacity zero is rejected at construction.
pub struct DiagnosticRing<const N: usize> {
    events: [Option<DiagnosticEvent>; N],
    write_index: usize,
    len: usize,
    next_sequence: u64,
    overwritten_count: u64,
}

impl<const N: usize> DiagnosticRing<N> {
    /// Construct an empty ring with inline, fixed-capacity storage.
    ///
    /// # Panics
    ///
    /// Panics if N == 0, because a zero-capacity ring cannot retain events.
    #[must_use]
    pub fn new() -> Self {
        assert!(N > 0, "diagnostic ring capacity must be greater than zero");
        Self {
            events: [None; N],
            write_index: 0,
            len: 0,
            next_sequence: 1,
            overwritten_count: 0,
        }
    }

    /// Record one compact event and return its capture sequence.
    ///
    /// This method does not allocate, format text, acquire locks, access the
    /// filesystem, or call external code.
    pub fn record(&mut self, data: DiagnosticEventData) -> u64 {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);

        self.events[self.write_index] = Some(DiagnosticEvent { sequence, data });
        self.write_index = (self.write_index + 1) % N;

        if self.len < N {
            self.len += 1;
        } else {
            self.overwritten_count = self.overwritten_count.saturating_add(1);
        }

        sequence
    }

    /// Copy the newest retained events into caller-owned storage.
    ///
    /// Events are copied in capture-sequence order (oldest to newest). If the
    /// output slice is smaller than the ring contents, only the newest events
    /// that fit are copied. The method does not allocate or mutate the ring.
    /// Returns the number of events copied.
    pub fn copy_recent_into(&self, output: &mut [DiagnosticEvent]) -> usize {
        let count = self.len.min(output.len());
        if count == 0 {
            return 0;
        }

        let oldest_index = if self.len == N { self.write_index } else { 0 };
        let skipped = self.len - count;
        let start_index = (oldest_index + skipped) % N;

        for (offset, destination) in output.iter_mut().take(count).enumerate() {
            let index = (start_index + offset) % N;
            // The ring invariant guarantees every retained slot is populated.
            let event =
                self.events[index].expect("retained diagnostic ring slot must be populated");
            *destination = event;
        }

        count
    }

    /// Number of events currently retained.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the ring currently contains no events.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Compile-time capacity of this ring instance.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Total number of events overwritten since construction, saturating.
    #[must_use]
    pub const fn overwritten_count(&self) -> u64 {
        self.overwritten_count
    }
}

impl<const N: usize> Default for DiagnosticRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{DiagnosticEvent, DiagnosticEventData, DiagnosticRing, EventKind, Subsystem};

    fn event(code: u16) -> DiagnosticEventData {
        DiagnosticEventData {
            kind: EventKind::Fault,
            subsystem: Subsystem::Z80,
            site_id: 7,
            code,
            pc: Some(0x1234),
            opcode: Some(0xED),
            prefix: Some(0xDD),
            address: Some(0x4000),
            detail_a: u64::from(code),
            detail_b: 0,
        }
    }

    fn empty_event() -> DiagnosticEvent {
        DiagnosticEvent {
            sequence: 0,
            data: event(0),
        }
    }

    #[test]
    fn empty_ring_reports_zero_events_and_capacity() {
        let ring = DiagnosticRing::<4>::new();
        let mut output = [empty_event(); 4];

        assert!(ring.is_empty());
        assert_eq!(ring.len(), 0);
        assert_eq!(ring.capacity(), 4);
        assert_eq!(ring.overwritten_count(), 0);
        assert_eq!(ring.copy_recent_into(&mut output), 0);
    }

    #[test]
    fn records_events_in_capture_order() {
        let mut ring = DiagnosticRing::<4>::new();
        assert_eq!(ring.record(event(10)), 1);
        assert_eq!(ring.record(event(20)), 2);
        assert_eq!(ring.record(event(30)), 3);

        let mut output = [empty_event(); 4];
        assert_eq!(ring.copy_recent_into(&mut output), 3);
        assert_eq!(
            output[..3]
                .iter()
                .map(|item| item.sequence)
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(
            output[..3]
                .iter()
                .map(|item| item.data.code)
                .collect::<Vec<_>>(),
            vec![10, 20, 30]
        );
    }

    #[test]
    fn overwrites_oldest_and_counts_losses() {
        let mut ring = DiagnosticRing::<3>::new();
        for code in 1..=5 {
            ring.record(event(code));
        }

        let mut output = [empty_event(); 3];
        assert_eq!(ring.copy_recent_into(&mut output), 3);
        assert_eq!(
            output.iter().map(|item| item.sequence).collect::<Vec<_>>(),
            vec![3, 4, 5]
        );
        assert_eq!(
            output.iter().map(|item| item.data.code).collect::<Vec<_>>(),
            vec![3, 4, 5]
        );
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.overwritten_count(), 2);
    }

    #[test]
    fn smaller_output_receives_only_newest_events() {
        let mut ring = DiagnosticRing::<4>::new();
        for code in 1..=4 {
            ring.record(event(code));
        }

        let mut output = [empty_event(); 2];
        assert_eq!(ring.copy_recent_into(&mut output), 2);
        assert_eq!(
            output.iter().map(|item| item.sequence).collect::<Vec<_>>(),
            vec![3, 4]
        );
    }

    #[test]
    fn copying_is_non_destructive() {
        let mut ring = DiagnosticRing::<2>::new();
        ring.record(event(11));
        ring.record(event(22));

        let mut first = [empty_event(); 2];
        let mut second = [empty_event(); 2];
        assert_eq!(ring.copy_recent_into(&mut first), 2);
        assert_eq!(ring.copy_recent_into(&mut second), 2);
        assert_eq!(first, second);
        assert_eq!(ring.len(), 2);
        assert_eq!(ring.overwritten_count(), 0);
    }

    #[test]
    fn wraparound_preserves_chronological_order() {
        let mut ring = DiagnosticRing::<3>::new();
        for code in 1..=8 {
            ring.record(event(code));
        }

        let mut output = [empty_event(); 3];
        assert_eq!(ring.copy_recent_into(&mut output), 3);
        assert_eq!(
            output.iter().map(|item| item.data.code).collect::<Vec<_>>(),
            vec![6, 7, 8]
        );
        assert_eq!(ring.overwritten_count(), 5);
    }

    #[test]
    #[should_panic(expected = "diagnostic ring capacity must be greater than zero")]
    fn rejects_zero_capacity() {
        let _ = DiagnosticRing::<0>::new();
    }
}
