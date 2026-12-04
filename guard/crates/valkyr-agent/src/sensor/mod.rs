//! Tier 3 sensor backends.
//!
//! | Platform | Backend | Sensor |
//! |---|---|---|
//! | Windows | [`windows::WindowsSensor`] | studio signed KMDF driver, started per game, signed batches over IOCTL |
//! | Linux | `linux::EbpfSensor` (feature `ebpf`) | eBPF LSM and tracepoints loaded by the agent |
//! | macOS | [`Unavailable`] | Endpoint Security system extension, see `docs/tier3-macos.md` |
//! | tests, demo | [`sim::SimSensor`] | in process sensor using the real batch format |

use valkyr_sensor_proto::access::MAX_TRUSTED;
use valkyr_sensor_proto::command::Session;
use valkyr_sensor_proto::event::Event;
use valkyr_tiers::SensorAvailability;

pub mod btf;
#[cfg(all(target_os = "linux", feature = "ebpf"))]
pub mod linux;
pub mod sim;
#[cfg(windows)]
pub mod windows;

/// Something a sensor produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// A signed batch; the agent verifies it against the pinned key.
    SignedBatch(Vec<u8>),
    /// An event read by the agent itself from a kernel object only root
    /// can open (Linux eBPF ring buffer). Names are hashed by the agent.
    Local(Event),
}

/// A tier 3 sensor.
pub trait Sensor: Send {
    /// Display name for the dashboard.
    fn name(&self) -> String;
    /// Can it run right now.
    fn availability(&mut self) -> SensorAvailability;
    /// Installs it (only after consent).
    fn install(&mut self) -> Result<(), String>;
    /// Removes it completely.
    fn uninstall(&mut self) -> Result<(), String>;
    /// Starts it and protects `pid`.
    fn arm(
        &mut self,
        pid: u32,
        trusted: [u32; MAX_TRUSTED],
        session: Session,
    ) -> Result<(), String>;
    /// Stops protecting and stops the sensor.
    fn disarm(&mut self) -> Result<(), String>;
    /// Collects pending output.
    fn poll(&mut self) -> Result<Vec<Output>, String>;
}

/// A sensor that cannot run here, with the reason shown to the player.
#[derive(Debug, Clone)]
pub struct Unavailable(pub String);

impl Sensor for Unavailable {
    fn name(&self) -> String {
        "none".into()
    }
    fn availability(&mut self) -> SensorAvailability {
        SensorAvailability::Unsupported(self.0.clone())
    }
    fn install(&mut self) -> Result<(), String> {
        Err(self.0.clone())
    }
    fn uninstall(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn arm(&mut self, _: u32, _: [u32; MAX_TRUSTED], _: Session) -> Result<(), String> {
        Err(self.0.clone())
    }
    fn disarm(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn poll(&mut self) -> Result<Vec<Output>, String> {
        Ok(Vec::new())
    }
}

/// Picks the backend for this platform from the agent configuration.
pub fn for_platform(cfg: &crate::config::AgentConfig) -> (Box<dyn Sensor>, Option<[u8; 32]>) {
    let identity = match cfg.identity() {
        Ok(i) => i,
        Err(e) => return (Box::new(Unavailable(format!("sensor identity: {e}"))), None),
    };
    #[cfg(windows)]
    {
        match (identity, &cfg.sensor_dir) {
            (Some(id), Some(dir)) => {
                let key = id.report_public_key;
                (
                    Box::new(windows::WindowsSensor::new(id, dir.clone())),
                    Some(key),
                )
            }
            _ => (
                Box::new(Unavailable(
                    "no game on this machine ships the kernel sensor".into(),
                )),
                None,
            ),
        }
    }
    #[cfg(all(target_os = "linux", feature = "ebpf"))]
    {
        let _ = identity;
        (Box::new(linux::EbpfSensor::new()), None)
    }
    #[cfg(all(target_os = "linux", not(feature = "ebpf")))]
    {
        let _ = identity;
        (
            Box::new(Unavailable("this build has no eBPF sensor".into())),
            None,
        )
    }
    #[cfg(target_os = "macos")]
    {
        let _ = identity;
        (
            Box::new(Unavailable(
                "the Endpoint Security extension is not approved on this Mac".into(),
            )),
            None,
        )
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = identity;
        (
            Box::new(Unavailable("no kernel sensor for this platform".into())),
            None,
        )
    }
}
