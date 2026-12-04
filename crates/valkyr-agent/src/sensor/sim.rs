//! In process sensor for tests and the dashboard demo. It produces real,
//! signed batches with the public development key, so the agent's
//! verification path is exercised exactly as with the driver.

use super::{Output, Sensor};
use ed25519_dalek::SigningKey;
use std::sync::{Arc, Mutex};
use valkyr_sensor_proto::access::MAX_TRUSTED;
use valkyr_sensor_proto::batch::{BatchWriter, MAX_BATCH_LEN};
use valkyr_sensor_proto::command::Session;
use valkyr_sensor_proto::event::{Event, EventKind};
use valkyr_sensor_proto::ring::Ring;
use valkyr_tiers::SensorAvailability;

/// Shared handle to inject events from a test.
pub type Injector = Arc<Mutex<Ring<256>>>;

/// Simulated sensor.
pub struct SimSensor {
    key: SigningKey,
    installed: bool,
    writer: Option<BatchWriter>,
    ring: Injector,
    pid: u32,
}

impl SimSensor {
    /// A sensor signing with `seed`.
    pub fn new(seed: [u8; 32], installed: bool) -> (SimSensor, Injector) {
        let ring: Injector = Arc::new(Mutex::new(Ring::new()));
        (
            SimSensor {
                key: SigningKey::from_bytes(&seed),
                installed,
                writer: None,
                ring: ring.clone(),
                pid: 0,
            },
            ring,
        )
    }
}

impl Sensor for SimSensor {
    fn name(&self) -> String {
        "Simulated sensor (development key)".into()
    }
    fn availability(&mut self) -> SensorAvailability {
        if self.installed {
            SensorAvailability::Available
        } else {
            SensorAvailability::NotInstalled
        }
    }
    fn install(&mut self) -> Result<(), String> {
        self.installed = true;
        Ok(())
    }
    fn uninstall(&mut self) -> Result<(), String> {
        self.installed = false;
        self.writer = None;
        Ok(())
    }
    fn arm(&mut self, pid: u32, _: [u32; MAX_TRUSTED], session: Session) -> Result<(), String> {
        if !self.installed {
            return Err("not installed".into());
        }
        self.writer = Some(BatchWriter::new(session));
        self.pid = pid;
        self.ring
            .lock()
            .map_err(|_| "poisoned")?
            .push(Event::new(EventKind::Armed, 0, pid, 0));
        Ok(())
    }
    fn disarm(&mut self) -> Result<(), String> {
        self.writer = None;
        self.ring.lock().map_err(|_| "poisoned")?.clear();
        Ok(())
    }
    fn poll(&mut self) -> Result<Vec<Output>, String> {
        let Some(w) = self.writer.as_mut() else {
            return Ok(Vec::new());
        };
        let mut ring = self.ring.lock().map_err(|_| "poisoned")?;
        let mut out = Vec::new();
        loop {
            let mut buf = vec![0u8; MAX_BATCH_LEN];
            let dropped = ring.take_dropped();
            let n = w
                .write(&self.key, dropped, || ring.pop(), &mut buf)
                .map_err(|e| e.to_string())?;
            buf.truncate(n);
            out.push(Output::SignedBatch(buf));
            if ring.is_empty() {
                break;
            }
        }
        Ok(out)
    }
}
