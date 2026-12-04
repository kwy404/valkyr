//! Local authenticated IPC for valkyr.
//!
//! The agent (a system service) serves one local endpoint. The companion
//! app and games connect to it. Every connection is authenticated in both
//! directions with HMAC-SHA256 over fresh nonces and a 32 byte token that
//! the agent writes to a file only local accounts can read, so:
//!
//! * a process that cannot read the token cannot talk to the agent;
//! * a process squatting the endpoint before the agent starts cannot
//!   impersonate it, because it cannot produce the server proof;
//! * every frame after the handshake carries a sequence number and a MAC
//!   under a per connection key, so frames cannot be replayed, reordered
//!   or injected.
//!
//! Transport: a Unix domain socket on Linux and macOS (mode 0660 in a root
//! owned directory) and a loopback TCP socket on Windows, whose port is
//! published next to the token. The handshake makes the transport choice
//! a detail: authenticity never depends on who can reach the socket.
//!
//! Frames are a 4 byte little endian length (at most [`MAX_FRAME`]) and a
//! JSON body. See [`proto`] for the messages.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod auth;
pub mod endpoint;
pub mod frame;
pub mod proto;

pub use auth::{Channel, Token};
pub use endpoint::Endpoint;
pub use proto::{Request, Response};

/// Largest frame body in bytes.
pub const MAX_FRAME: usize = 256 * 1024;

/// IPC protocol version.
pub const IPC_VERSION: u16 = 1;

/// IPC error.
#[derive(Debug)]
pub enum IpcError {
    /// Socket error.
    Io(std::io::Error),
    /// Frame larger than [`MAX_FRAME`] or not valid JSON for the message.
    Malformed(String),
    /// The peer failed authentication or a frame MAC did not verify.
    Auth(&'static str),
    /// The peer speaks another protocol version.
    Version(u16),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::Io(e) => write!(f, "ipc io: {e}"),
            IpcError::Malformed(m) => write!(f, "ipc malformed frame: {m}"),
            IpcError::Auth(m) => write!(f, "ipc authentication failed: {m}"),
            IpcError::Version(v) => write!(f, "ipc version {v} not supported"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<std::io::Error> for IpcError {
    fn from(e: std::io::Error) -> Self {
        IpcError::Io(e)
    }
}
