//! Bounded event ring for sensor callbacks.
//!
//! The driver allocates one [`Ring`] in non paged pool at `DriverEntry` and
//! guards it with a spin lock, so callbacks running at up to
//! `DISPATCH_LEVEL` only copy one [`Event`] and never allocate. When the
//! ring is full the newest event is dropped and counted: older evidence is
//! never overwritten, and the drop count is reported in the next signed
//! batch so a flood is itself visible.

use crate::event::Event;

/// Fixed capacity first in first out event ring.
#[derive(Debug, Clone)]
pub struct Ring<const N: usize> {
    slots: [Option<Event>; N],
    head: usize,
    len: usize,
    dropped: u32,
}

impl<const N: usize> Default for Ring<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Ring<N> {
    /// An empty ring.
    pub const fn new() -> Self {
        Ring {
            slots: [None; N],
            head: 0,
            len: 0,
            dropped: 0,
        }
    }

    /// Number of queued events.
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` when nothing is queued.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Events dropped since the last [`Ring::take_dropped`].
    pub fn dropped(&self) -> u32 {
        self.dropped
    }

    /// Queues an event. Returns `false` (and counts a drop) when full.
    pub fn push(&mut self, e: Event) -> bool {
        if N == 0 || self.len == N {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        let idx = (self.head + self.len) % N;
        self.slots[idx] = Some(e);
        self.len += 1;
        true
    }

    /// Removes the oldest event.
    pub fn pop(&mut self) -> Option<Event> {
        if self.len == 0 {
            return None;
        }
        let e = self.slots[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        e
    }

    /// Returns and resets the drop counter.
    pub fn take_dropped(&mut self) -> u32 {
        core::mem::take(&mut self.dropped)
    }

    /// Drops every queued event (used on disarm).
    pub fn clear(&mut self) {
        while self.pop().is_some() {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventKind;

    fn ev(t: u64) -> Event {
        Event::new(EventKind::HandleStripped, t, 1, 2)
    }

    #[test]
    fn fifo_and_wraparound() {
        let mut r: Ring<3> = Ring::new();
        for round in 0..5u64 {
            assert!(r.push(ev(round * 10)));
            assert!(r.push(ev(round * 10 + 1)));
            assert_eq!(r.pop().unwrap().time, round * 10);
            assert_eq!(r.pop().unwrap().time, round * 10 + 1);
            assert!(r.is_empty());
        }
    }

    #[test]
    fn full_ring_drops_newest_and_counts() {
        let mut r: Ring<2> = Ring::new();
        assert!(r.push(ev(1)));
        assert!(r.push(ev(2)));
        assert!(!r.push(ev(3)));
        assert!(!r.push(ev(4)));
        assert_eq!(r.dropped(), 2);
        assert_eq!(r.pop().unwrap().time, 1);
        assert_eq!(r.take_dropped(), 2);
        assert_eq!(r.dropped(), 0);
        r.clear();
        assert!(r.is_empty());
        let mut z: Ring<0> = Ring::new();
        assert!(!z.push(ev(1)));
        assert!(z.pop().is_none());
    }
}
