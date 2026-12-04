//! Control commands from the agent to the sensor, and the device I/O
//! control codes that carry them.
//!
//! Every buffer coming from user mode is parsed by [`Command::parse`]
//! before the driver acts on it. The parser checks the magic, version and
//! the exact length for the opcode, and rejects values that make no sense
//! (pid 0, the System process, an all zero nonce, the game listed as its
//! own trusted opener). The driver copies the input out of the system
//! buffer first (`METHOD_BUFFERED`), so the bytes cannot change while they
//! are parsed.

use crate::access::{Armed, MAX_TRUSTED, SYSTEM_PID};
use crate::{ProtoError, Reader, Writer, PROTO_VERSION};

/// Magic at the start of every command.
pub const COMMAND_MAGIC: [u8; 4] = *b"VKSC";
/// Header: magic, version, opcode.
pub const COMMAND_HEADER_LEN: usize = 8;
/// Body length of [`Command::Arm`].
pub const ARM_BODY_LEN: usize = 4 + 4 * MAX_TRUSTED + 16 + 32;
/// Largest valid command; the driver rejects bigger input buffers early.
pub const MAX_COMMAND_LEN: usize = COMMAND_HEADER_LEN + ARM_BODY_LEN;

/// Builds a Windows `CTL_CODE`.
pub const fn ctl_code(device: u32, function: u32, method: u32, access: u32) -> u32 {
    (device << 16) | (access << 14) | (function << 2) | method
}

const FILE_DEVICE_UNKNOWN: u32 = 0x22;
const METHOD_BUFFERED: u32 = 0;
const FILE_READ_DATA: u32 = 1;
const FILE_WRITE_DATA: u32 = 2;

/// Sends a [`Command`]. Requires write access to the device.
pub const IOCTL_COMMAND: u32 =
    ctl_code(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, FILE_WRITE_DATA);
/// Drains one signed batch. Requires read access.
pub const IOCTL_READ_BATCH: u32 =
    ctl_code(FILE_DEVICE_UNKNOWN, 0x801, METHOD_BUFFERED, FILE_READ_DATA);
/// Returns a [`Status`]. Requires read access.
pub const IOCTL_STATUS: u32 = ctl_code(FILE_DEVICE_UNKNOWN, 0x802, METHOD_BUFFERED, FILE_READ_DATA);

/// Per session parameters chosen by the agent when it arms the sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    /// Echoed in every batch header so batches from an older session (or
    /// replayed ones) are rejected.
    pub nonce: [u8; 16],
    /// Salt for the name hashes. Fresh per session so hashes cannot be
    /// correlated across sessions.
    pub salt: [u8; 32],
}

/// A validated command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Start protecting `armed.protected_pid`.
    Arm {
        /// Game and trusted openers.
        armed: Armed,
        /// Session parameters.
        session: Session,
    },
    /// Stop protecting; drop queued events.
    Disarm,
}

const OP_ARM: u16 = 1;
const OP_DISARM: u16 = 2;

impl Command {
    /// Parses and validates a command buffer.
    pub fn parse(buf: &[u8]) -> Result<Command, ProtoError> {
        if buf.len() > MAX_COMMAND_LEN {
            return Err(ProtoError::TrailingBytes);
        }
        let mut r = Reader::new(buf);
        if r.array::<4>()? != COMMAND_MAGIC || r.u16()? != PROTO_VERSION {
            return Err(ProtoError::BadHeader);
        }
        let cmd = match r.u16()? {
            OP_ARM => {
                let pid = r.u32()?;
                let mut trusted = [0u32; MAX_TRUSTED];
                for t in trusted.iter_mut() {
                    *t = r.u32()?;
                }
                let nonce = r.array::<16>()?;
                let salt = r.array::<32>()?;
                if pid == 0 || pid == SYSTEM_PID || trusted.contains(&pid) || nonce == [0; 16] {
                    return Err(ProtoError::BadField);
                }
                Command::Arm {
                    armed: Armed {
                        protected_pid: pid,
                        trusted,
                    },
                    session: Session { nonce, salt },
                }
            }
            OP_DISARM => Command::Disarm,
            _ => return Err(ProtoError::BadField),
        };
        r.finish()?;
        Ok(cmd)
    }

    /// Encodes the command into `out`; returns the number of bytes.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ProtoError> {
        let mut w = Writer::new(out);
        w.put(&COMMAND_MAGIC)?;
        w.put(&PROTO_VERSION.to_le_bytes())?;
        match self {
            Command::Arm { armed, session } => {
                w.put(&OP_ARM.to_le_bytes())?;
                w.put(&armed.protected_pid.to_le_bytes())?;
                for t in armed.trusted {
                    w.put(&t.to_le_bytes())?;
                }
                w.put(&session.nonce)?;
                w.put(&session.salt)?;
            }
            Command::Disarm => w.put(&OP_DISARM.to_le_bytes())?,
        }
        Ok(w.pos())
    }
}

/// Reply of [`IOCTL_STATUS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// [`PROTO_VERSION`] of the sensor.
    pub version: u16,
    /// A game is protected right now.
    pub armed: bool,
    /// The protected game, 0 when disarmed.
    pub protected_pid: u32,
    /// Events waiting to be drained.
    pub pending: u32,
    /// Events dropped because the ring was full, since load.
    pub dropped_total: u32,
    /// Public key the sensor signs batches with (compiled in per studio).
    pub public_key: [u8; 32],
}

/// Encoded length of [`Status`].
pub const STATUS_LEN: usize = 2 + 1 + 4 + 4 + 4 + 32;

impl Status {
    /// Encodes into `out`.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ProtoError> {
        let mut w = Writer::new(out);
        w.put(&self.version.to_le_bytes())?;
        w.put(&[u8::from(self.armed)])?;
        w.put(&self.protected_pid.to_le_bytes())?;
        w.put(&self.pending.to_le_bytes())?;
        w.put(&self.dropped_total.to_le_bytes())?;
        w.put(&self.public_key)?;
        Ok(w.pos())
    }

    /// Parses a status reply.
    pub fn parse(buf: &[u8]) -> Result<Status, ProtoError> {
        let mut r = Reader::new(buf);
        let s = Status {
            version: r.u16()?,
            armed: match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err(ProtoError::BadField),
            },
            protected_pid: r.u32()?,
            pending: r.u32()?,
            dropped_total: r.u32()?,
            public_key: r.array()?,
        };
        r.finish()?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm() -> Command {
        let mut trusted = [0; MAX_TRUSTED];
        trusted[0] = 77;
        Command::Arm {
            armed: Armed {
                protected_pid: 1234,
                trusted,
            },
            session: Session {
                nonce: [7; 16],
                salt: [9; 32],
            },
        }
    }

    #[test]
    fn ioctl_codes_match_ctl_code() {
        assert_eq!(IOCTL_COMMAND, 0x0022_A000);
        assert_eq!(IOCTL_READ_BATCH, 0x0022_6004);
        assert_eq!(IOCTL_STATUS, 0x0022_6008);
    }

    #[test]
    fn roundtrip() {
        let mut buf = [0u8; MAX_COMMAND_LEN];
        for c in [arm(), Command::Disarm] {
            let n = c.encode(&mut buf).unwrap();
            assert_eq!(Command::parse(&buf[..n]).unwrap(), c);
        }
        assert_eq!(arm().encode(&mut buf).unwrap(), MAX_COMMAND_LEN);
    }

    #[test]
    fn every_truncation_is_rejected() {
        let mut buf = [0u8; MAX_COMMAND_LEN];
        let n = arm().encode(&mut buf).unwrap();
        for cut in 0..n {
            assert!(Command::parse(&buf[..cut]).is_err(), "cut {cut}");
        }
    }

    #[test]
    fn trailing_and_oversized_rejected() {
        let mut buf = [0u8; MAX_COMMAND_LEN + 8];
        let n = Command::Disarm.encode(&mut buf).unwrap();
        assert_eq!(
            Command::parse(&buf[..n + 1]),
            Err(ProtoError::TrailingBytes)
        );
        assert_eq!(Command::parse(&buf), Err(ProtoError::TrailingBytes));
    }

    #[test]
    fn bad_fields_rejected() {
        let mut buf = [0u8; MAX_COMMAND_LEN];
        let cases = [
            (0u32, [7u8; 16], 0u32),
            (SYSTEM_PID, [7; 16], 0),
            (1234, [0; 16], 0),
            (1234, [7; 16], 1234),
        ];
        for (pid, nonce, trusted0) in cases {
            let mut trusted = [0; MAX_TRUSTED];
            trusted[0] = trusted0;
            let c = Command::Arm {
                armed: Armed {
                    protected_pid: pid,
                    trusted,
                },
                session: Session {
                    nonce,
                    salt: [1; 32],
                },
            };
            let n = c.encode(&mut buf).unwrap();
            assert_eq!(Command::parse(&buf[..n]), Err(ProtoError::BadField));
        }
        let n = Command::Disarm.encode(&mut buf).unwrap();
        buf[6] = 99;
        assert_eq!(Command::parse(&buf[..n]), Err(ProtoError::BadField));
        buf[0] = b'X';
        assert_eq!(Command::parse(&buf[..n]), Err(ProtoError::BadHeader));
    }

    #[test]
    fn status_roundtrip() {
        let s = Status {
            version: PROTO_VERSION,
            armed: true,
            protected_pid: 5,
            pending: 3,
            dropped_total: 1,
            public_key: [4; 32],
        };
        let mut buf = [0u8; STATUS_LEN];
        assert_eq!(s.encode(&mut buf).unwrap(), STATUS_LEN);
        assert_eq!(Status::parse(&buf).unwrap(), s);
        buf[2] = 2;
        assert!(Status::parse(&buf).is_err());
        assert_eq!(s.encode(&mut [0u8; 10]), Err(ProtoError::BufferTooSmall));
    }
}
