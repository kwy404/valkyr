//! Verification of sensor output against the pinned key.

use crate::sensor::Output;
use ed25519_dalek::VerifyingKey;
use valkyr_sensor_proto::batch::{self, Record};
use valkyr_sensor_proto::command::Session;
use valkyr_tiers::KernelSummary;

/// Verifies batches for one armed session and keeps the counters.
#[derive(Debug, Clone)]
pub struct BatchVerifier {
    pinned: Option<VerifyingKey>,
    session: Session,
    /// Counters of everything verified so far.
    pub summary: KernelSummary,
    /// Batches that failed verification (bad signature, wrong session,
    /// replayed sequence). Any failure marks the sensor unavailable.
    pub failures: u32,
    /// Most recent records, kept locally for the dashboard (never sent).
    pub recent: Vec<Record>,
}

/// Records kept for the dashboard.
pub const RECENT: usize = 50;

impl BatchVerifier {
    /// A verifier for `session`. Without a pinned key every signed batch
    /// is rejected (fail closed).
    pub fn new(pinned: Option<[u8; 32]>, session: Session) -> Self {
        BatchVerifier {
            pinned: pinned.and_then(|k| VerifyingKey::from_bytes(&k).ok()),
            session,
            summary: KernelSummary::default(),
            failures: 0,
            recent: Vec::new(),
        }
    }

    fn keep(&mut self, r: Record) {
        self.summary.absorb(&r);
        if self.recent.len() == RECENT {
            self.recent.remove(0);
        }
        self.recent.push(r);
    }

    /// Absorbs one sensor output.
    pub fn absorb(&mut self, out: &Output) -> Result<(), String> {
        match out {
            Output::Local(e) => {
                let r = Record::from_event(e, &self.session.salt);
                self.keep(r);
                Ok(())
            }
            Output::SignedBatch(b) => {
                let Some(pk) = self.pinned else {
                    self.failures += 1;
                    return Err("no pinned sensor key".into());
                };
                let v = match batch::verify(b, &pk, &self.session.nonce) {
                    Ok(v) => v,
                    Err(e) => {
                        self.failures += 1;
                        return Err(format!("sensor batch rejected: {e}"));
                    }
                };
                if !self.summary.absorb_header(&v.header) {
                    self.failures += 1;
                    return Err("sensor batch replayed or out of order".into());
                }
                for r in v.records() {
                    self.keep(r);
                }
                Ok(())
            }
        }
    }

    /// `true` while every batch verified.
    pub fn healthy(&self) -> bool {
        self.failures == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensor::sim::SimSensor;
    use crate::sensor::Sensor;
    use valkyr_driver_identity::{dev_seed, public_key_of};
    use valkyr_sensor_proto::event::{Event, EventKind};

    fn session() -> Session {
        Session {
            nonce: [5; 16],
            salt: [6; 32],
        }
    }

    #[test]
    fn sim_batches_verify_with_dev_key() {
        let (mut s, inj) = SimSensor::new(dev_seed(), true);
        s.arm(10, [0; 8], session()).unwrap();
        inj.lock()
            .unwrap()
            .push(Event::new(EventKind::HandleStripped, 1, 10, 99));
        let mut v = BatchVerifier::new(Some(public_key_of(&dev_seed())), session());
        for o in s.poll().unwrap() {
            v.absorb(&o).unwrap();
        }
        assert!(v.healthy());
        assert_eq!(v.summary.handles_stripped, 1);
        assert_eq!(v.recent.len(), 2);
    }

    #[test]
    fn wrong_key_replay_and_missing_key_fail_closed() {
        let (mut s, _) = SimSensor::new([1; 32], true);
        s.arm(10, [0; 8], session()).unwrap();
        let outs = s.poll().unwrap();
        let mut v = BatchVerifier::new(Some(public_key_of(&dev_seed())), session());
        assert!(v.absorb(&outs[0]).is_err());
        assert!(!v.healthy());
        let mut ok = BatchVerifier::new(Some(public_key_of(&[1; 32])), session());
        ok.absorb(&outs[0]).unwrap();
        assert!(ok.absorb(&outs[0]).is_err(), "replay");
        let mut none = BatchVerifier::new(None, session());
        assert!(none.absorb(&outs[0]).is_err());
    }

    #[test]
    fn local_events_are_hashed_and_counted() {
        let mut v = BatchVerifier::new(None, session());
        let e = Event::new(EventKind::PtraceAttach, 1, 10, 11).with_name_bytes(b"gdb");
        let mut e = e;
        e.detail = 1;
        v.absorb(&Output::Local(e)).unwrap();
        assert_eq!(v.summary.access_blocked, 1);
        assert_ne!(v.recent[0].name_hash, [0; 32]);
    }
}
