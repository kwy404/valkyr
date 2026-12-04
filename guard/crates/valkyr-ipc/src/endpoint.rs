//! Where the agent listens and where the token lives.

use crate::auth::{Channel, Role, Token};
use crate::IpcError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Agent endpoint description, written by the agent to `endpoint.json` in
/// its data directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "transport", rename_all = "snake_case")]
pub enum Endpoint {
    /// Unix domain socket path.
    Unix {
        /// Socket path.
        path: PathBuf,
    },
    /// Loopback TCP port (Windows).
    Loopback {
        /// Port on 127.0.0.1.
        port: u16,
    },
}

/// Default agent data directory for the platform: `%ProgramData%\Valkyr`
/// on Windows, `/var/run/valkyr` on Linux and macOS. `VALKYR_AGENT_DIR`
/// overrides it (development and tests).
pub fn default_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VALKYR_AGENT_DIR") {
        return PathBuf::from(d);
    }
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("Valkyr")
    } else {
        PathBuf::from("/var/run/valkyr")
    }
}

/// Token file inside a data directory.
pub fn token_path(dir: &Path) -> PathBuf {
    dir.join("ipc.token")
}

/// Endpoint file inside a data directory.
pub fn endpoint_path(dir: &Path) -> PathBuf {
    dir.join("endpoint.json")
}

/// A boxed duplex stream, so callers do not care about the transport.
pub trait Duplex: std::io::Read + std::io::Write + Send {}
impl<T: std::io::Read + std::io::Write + Send> Duplex for T {}

impl Endpoint {
    /// Reads the endpoint file.
    pub fn load(dir: &Path) -> Result<Endpoint, IpcError> {
        let s = std::fs::read_to_string(endpoint_path(dir))?;
        serde_json::from_str(&s).map_err(|e| IpcError::Malformed(e.to_string()))
    }

    /// Writes the endpoint file.
    pub fn store(&self, dir: &Path) -> Result<(), IpcError> {
        std::fs::create_dir_all(dir)?;
        let s =
            serde_json::to_string_pretty(self).map_err(|e| IpcError::Malformed(e.to_string()))?;
        std::fs::write(endpoint_path(dir), s)?;
        Ok(())
    }

    /// Opens the transport.
    pub fn open(&self, timeout: Duration) -> Result<Box<dyn Duplex>, IpcError> {
        match self {
            Endpoint::Loopback { port } => {
                let addr = std::net::SocketAddr::from(([127, 0, 0, 1], *port));
                let s = std::net::TcpStream::connect_timeout(&addr, timeout)?;
                s.set_read_timeout(Some(timeout))?;
                s.set_write_timeout(Some(timeout))?;
                s.set_nodelay(true)?;
                Ok(Box::new(s))
            }
            #[cfg(unix)]
            Endpoint::Unix { path } => {
                let s = std::os::unix::net::UnixStream::connect(path)?;
                s.set_read_timeout(Some(timeout))?;
                s.set_write_timeout(Some(timeout))?;
                Ok(Box::new(s))
            }
            #[cfg(not(unix))]
            Endpoint::Unix { .. } => Err(IpcError::Io(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "unix sockets are not used on this platform",
            ))),
        }
    }
}

/// Connects and authenticates using the files in `dir`.
pub fn connect(
    dir: &Path,
    role: Role,
    timeout: Duration,
) -> Result<Channel<Box<dyn Duplex>>, IpcError> {
    let token = Token::load(&token_path(dir))?;
    let ep = Endpoint::load(dir)?;
    Channel::connect(ep.open(timeout)?, &token, role)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_file_roundtrip() {
        let dir = std::env::temp_dir().join(format!("valkyr-ep-test-{}", std::process::id()));
        let ep = Endpoint::Loopback { port: 4242 };
        ep.store(&dir).unwrap();
        assert_eq!(Endpoint::load(&dir).unwrap(), ep);
        let j = std::fs::read_to_string(endpoint_path(&dir)).unwrap();
        assert!(j.contains("\"transport\": \"loopback\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
