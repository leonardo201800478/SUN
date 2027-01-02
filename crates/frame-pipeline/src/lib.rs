//! Universal, system-independent frame transport and buffer recycling.

#![forbid(unsafe_code)]

use std::sync::Mutex;

/// A published frame replaced before consumption, plus whether a wakeup is needed.
#[derive(Debug)]
pub struct PublishOutcome<T> {
    pub replaced: Option<T>,
    pub wake_consumer: bool,
}

/// A completed frame envelope independent of any console or pixel format.
///
/// The system supplies its scanline/payload type. The universal contract owns
/// only frame identity and ordered payload ownership, allowing runtimes to
/// return allocations to their creating assembler without importing another
/// system's runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedFrame<TScanline> {
    frame_index: u64,
    scanlines: Box<[TScanline]>,
}

impl<TScanline> CompletedFrame<TScanline> {
    /// Build a completed frame from ordered scanline payloads.
    pub fn from_scanlines(frame_index: u64, scanlines: Box<[TScanline]>) -> Self {
        Self {
            frame_index,
            scanlines,
        }
    }

    /// Stable system-local frame sequence number.
    pub const fn frame_index(&self) -> u64 {
        self.frame_index
    }

    /// Ordered scanline payloads owned by this completed frame.
    pub fn scanlines(&self) -> &[TScanline] {
        &self.scanlines
    }

    /// Return one scanline payload by display-order index.
    pub fn scanline(&self, index: usize) -> Option<&TScanline> {
        self.scanlines.get(index)
    }

    /// Recover the original scanline allocation for runtime-side recycling.
    pub fn into_scanlines(self) -> Box<[TScanline]> {
        self.scanlines
    }
}

/// Monotonic transport counters.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LatestFrameCounters {
    pub published: u64,
    pub consumed: u64,
    pub coalesced: u64,
}

struct State<T> {
    latest: Option<T>,
    wake_pending: bool,
    counters: LatestFrameCounters,
}

/// Single-element overwrite-latest transport for any system's completed-frame type.
///
/// Frame and wakeup state share one short lock, preventing lost wakeups.
pub struct LatestFrameSlot<T> {
    state: Mutex<State<T>>,
}

impl<T> Default for LatestFrameSlot<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> LatestFrameSlot<T> {
    /// Create an empty slot.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State {
                latest: None,
                wake_pending: false,
                counters: LatestFrameCounters::default(),
            }),
        }
    }

    /// Publish newest frame; return stale ownership to producer for recycling.
    pub fn publish(&self, frame: T) -> PublishOutcome<T> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let replaced = state.latest.replace(frame);
        state.counters.published = state.counters.published.saturating_add(1);
        if replaced.is_some() {
            state.counters.coalesced = state.counters.coalesced.saturating_add(1);
        }
        let wake_consumer = !state.wake_pending;
        state.wake_pending = true;
        PublishOutcome {
            replaced,
            wake_consumer,
        }
    }

    /// Clear wakeup and take latest frame atomically; later publishes request a new wakeup.
    pub fn take_latest(&self) -> Option<T> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        state.wake_pending = false;
        let frame = state.latest.take();
        if frame.is_some() {
            state.counters.consumed = state.counters.consumed.saturating_add(1);
        }
        frame
    }

    /// Return a consistent counter snapshot.
    pub fn counters(&self) -> LatestFrameCounters {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .counters
    }

    /// Check whether a consumer wakeup is outstanding.
    pub fn wakeup_pending(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .wake_pending
    }
}

/// Bounded reusable-buffer pool. Buffer compatibility stays with its system runtime.
pub struct BoundedBufferPool<T> {
    buffers: Mutex<Vec<T>>,
    capacity: usize,
}

impl<T> BoundedBufferPool<T> {
    /// Preallocate storage for at most capacity buffers.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffers: Mutex::new(Vec::with_capacity(capacity)),
            capacity,
        }
    }

    /// Store buffer or return it intact if full.
    pub fn recycle(&self, buffer: T) -> Result<(), T> {
        let mut buffers = self
            .buffers
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if buffers.len() >= self.capacity {
            return Err(buffer);
        }
        buffers.push(buffer);
        Ok(())
    }

    /// Take a reusable buffer.
    pub fn take(&self) -> Option<T> {
        self.buffers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .pop()
    }

    /// Number of pooled buffers.
    pub fn len(&self) -> usize {
        self.buffers
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .len()
    }

    /// Whether the pool is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::{BoundedBufferPool, LatestFrameSlot};
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn completed_frame_preserves_identity_order_and_releases_payload() {
        let frame = super::CompletedFrame::from_scanlines(
            42,
            vec![10_u8, 20_u8, 30_u8].into_boxed_slice(),
        );
        assert_eq!(frame.frame_index(), 42);
        assert_eq!(frame.scanline(1), Some(&20));
        assert_eq!(frame.scanlines(), &[10, 20, 30]);
        assert_eq!(frame.into_scanlines().into_vec(), vec![10, 20, 30]);
    }

    #[test]
    fn newest_frame_overwrites_stale_and_counts_exact_coalescing() {
        let slot = LatestFrameSlot::new();
        let first = slot.publish(1);
        assert!(first.wake_consumer);
        assert_eq!(first.replaced, None);

        let second = slot.publish(2);
        assert!(!second.wake_consumer);
        assert_eq!(second.replaced, Some(1));
        assert_eq!(slot.take_latest(), Some(2));
        assert_eq!(
            slot.counters(),
            super::LatestFrameCounters {
                published: 2,
                consumed: 1,
                coalesced: 1,
            }
        );
    }

    #[test]
    fn publish_after_take_requests_new_wakeup() {
        let slot = LatestFrameSlot::new();
        assert!(slot.publish(1).wake_consumer);
        assert_eq!(slot.take_latest(), Some(1));
        assert!(slot.publish(2).wake_consumer);
    }

    #[test]
    fn concurrent_publication_cannot_leave_frame_without_wakeup() {
        let slot = Arc::new(LatestFrameSlot::new());
        let producer_slot = Arc::clone(&slot);
        let producer = thread::spawn(move || {
            for frame in 0..20_000 {
                let _ = producer_slot.publish(frame);
            }
        });
        producer.join().expect("producer completes");
        assert!(slot.wakeup_pending());
        assert!(slot.take_latest().is_some());
        assert_eq!(slot.counters().published, 20_000);
    }

    #[test]
    fn bounded_pool_reuses_and_returns_overflow() {
        let pool = BoundedBufferPool::with_capacity(1);
        pool.recycle(vec![1_u8, 2]).expect("first buffer fits");
        assert_eq!(pool.take(), Some(vec![1, 2]));
        pool.recycle(vec![3_u8]).expect("buffer fits");
        assert_eq!(pool.recycle(vec![4_u8]), Err(vec![4]));
    }
}
