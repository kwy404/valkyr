//! Shared sensor state.
//!
//! Two pieces with different owners:
//!
//! * [`SHARED`] is touched by the kernel callbacks (any thread) and by the
//!   I/O control path. It is guarded by a spin lock and every critical
//!   section only copies a few words or one event: no call out, no
//!   allocation, no signing while the lock is held.
//! * [`QUEUE`] belongs to the I/O control path alone. The device queue is
//!   sequential, so at most one request runs at a time and this state needs
//!   no lock. Signing happens here, at `PASSIVE_LEVEL`.

use crate::identity;
use core::cell::UnsafeCell;
use ed25519_dalek::SigningKey;
use valkyr_sensor_proto::access::Armed;
use valkyr_sensor_proto::batch::{BatchWriter, MAX_BATCH_LEN, MAX_RECORDS};
use valkyr_sensor_proto::event::{Event, EventKind};
use valkyr_sensor_proto::ring::Ring;
use wdk_sys::ntddk::{KeAcquireSpinLockRaiseToDpc, KeQueryInterruptTimePrecise, KeReleaseSpinLock};
use wdk_sys::KSPIN_LOCK;

/// Events kept between two drains. 256 * 96 bytes of non paged data.
pub const RING_CAPACITY: usize = 256;

/// State shared between callbacks and the I/O path.
pub struct Inner {
    /// The game being protected, `None` while disarmed.
    pub armed: Option<Armed>,
    /// Events waiting for the agent.
    pub ring: Ring<RING_CAPACITY>,
    /// Events dropped since load (ring full).
    pub dropped_total: u32,
}

/// Spin lock protected [`Inner`].
pub struct Shared {
    lock: UnsafeCell<KSPIN_LOCK>,
    inner: UnsafeCell<Inner>,
}

// SAFETY: every access to `inner` goes through `with`, which holds the spin
// lock for the duration of the closure.
unsafe impl Sync for Shared {}

/// The shared state.
pub static SHARED: Shared = Shared {
    // A zeroed KSPIN_LOCK is an initialized, released spin lock
    // (KeInitializeSpinLock only stores zero).
    lock: UnsafeCell::new(0),
    inner: UnsafeCell::new(Inner {
        armed: None,
        ring: Ring::new(),
        dropped_total: 0,
    }),
};

impl Shared {
    /// Runs `f` with the lock held.
    ///
    /// IRQL: callers at `<= DISPATCH_LEVEL`; `f` runs at `DISPATCH_LEVEL`,
    /// so it must not touch pageable memory, wait or call out.
    pub fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        // SAFETY: the lock is a valid KSPIN_LOCK in non paged memory; the
        // exclusive reference to `inner` exists only while it is held.
        unsafe {
            let old = KeAcquireSpinLockRaiseToDpc(self.lock.get());
            let r = f(&mut *self.inner.get());
            KeReleaseSpinLock(self.lock.get(), old);
            r
        }
    }

    /// Copies the armed state (cheap, used by every callback).
    pub fn armed(&self) -> Option<Armed> {
        self.with(|s| s.armed)
    }

    /// Queues an event, counting it as dropped when the ring is full.
    pub fn push(&self, e: Event) {
        self.with(|s| {
            if !s.ring.push(e) {
                s.dropped_total = s.dropped_total.saturating_add(1);
            }
        });
    }
}

/// Monotonic sensor clock in 100 ns units.
///
/// IRQL: `<= HIGH_LEVEL`.
pub fn now() -> u64 {
    let mut qpc = 0u64;
    // SAFETY: the out pointer is a valid local.
    unsafe { KeQueryInterruptTimePrecise(&mut qpc) }
}

/// Builds an event stamped with the current time.
pub fn event(kind: EventKind, target_pid: u32, actor_pid: u32) -> Event {
    Event::new(kind, now(), target_pid, actor_pid)
}

/// State owned by the sequential I/O queue.
pub struct QueueState {
    /// Batch writer of the current session.
    pub writer: Option<BatchWriter>,
    /// Events drained from the ring for the batch being written.
    pub scratch: [Event; MAX_RECORDS],
    /// Output staging buffer.
    pub out: [u8; MAX_BATCH_LEN],
}

/// Wrapper that lets the queue state live in a static.
pub struct QueueCell(UnsafeCell<QueueState>);

// SAFETY: only the sequential I/O queue touches the cell (see `queue`).
unsafe impl Sync for QueueCell {}

/// The queue state.
pub static QUEUE: QueueCell = QueueCell(UnsafeCell::new(QueueState {
    writer: None,
    scratch: [Event::new(EventKind::Armed, 0, 0, 0); MAX_RECORDS],
    out: [0; MAX_BATCH_LEN],
}));

/// Access to the queue state.
///
/// # Safety
///
/// Only call from the I/O control callback of the sequential queue (or
/// from unload, after the queue stopped), never from a kernel callback.
pub unsafe fn queue() -> &'static mut QueueState {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { &mut *QUEUE.0.get() }
}

struct KeyCell(UnsafeCell<Option<SigningKey>>);
// SAFETY: written once in DriverEntry before any reader exists, then only
// read.
unsafe impl Sync for KeyCell {}
static KEY: KeyCell = KeyCell(UnsafeCell::new(None));

/// Derives the report signing key. Called once from `DriverEntry`.
///
/// IRQL: `PASSIVE_LEVEL`.
pub fn init_signing_key() {
    // SAFETY: DriverEntry runs before the device and callbacks exist, so
    // there is no concurrent reader.
    unsafe { *KEY.0.get() = Some(SigningKey::from_bytes(&identity::REPORT_SEED)) };
}

/// The report signing key.
pub fn signing_key() -> Option<&'static SigningKey> {
    // SAFETY: written once before readers exist (see init_signing_key).
    unsafe { (*KEY.0.get()).as_ref() }
}
