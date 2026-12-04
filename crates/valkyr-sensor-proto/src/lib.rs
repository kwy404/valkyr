//! Shared, allocation free building blocks of the valkyr tier 3 sensors.
//!
//! This crate is `no_std` and never allocates, so the exact same code runs
//! inside the Windows KMDF driver, inside the Linux agent that drains the
//! eBPF ring buffer, and in host unit tests. It holds every piece of sensor
//! logic that can be separated from the operating system:
//!
//! * [`access`]: which handle rights are stripped from which requester.
//! * [`image`]: which driver image loads are worth a report.
//! * [`event`]: the fixed size event kept in the kernel ring buffer.
//! * [`ring`]: the bounded, overwrite free event ring used by callbacks.
//! * [`command`]: the control commands the agent sends to the sensor, with
//!   strict length and range validation.
//! * [`batch`]: the signed report batch that leaves the sensor.
//!
//! Nothing here touches memory of another process, reads files or talks to
//! the network. Names seen by the sensor never leave it in clear: they are
//! hashed with a per session salt in [`batch::BatchWriter`] before signing.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "std")]
extern crate std;

pub mod access;
pub mod batch;
pub mod command;
pub mod event;
pub mod image;
pub mod ring;

/// Version of the command and batch formats. Bumped on any layout change.
pub const PROTO_VERSION: u16 = 1;

/// Error returned by every parser in this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtoError {
    /// The buffer is shorter than the fixed header or the declared length.
    Truncated,
    /// The buffer is longer than the declared content.
    TrailingBytes,
    /// Magic or version does not match.
    BadHeader,
    /// A field holds a value outside its allowed range.
    BadField,
    /// The output buffer is too small.
    BufferTooSmall,
    /// The signature does not verify against the pinned key.
    BadSignature,
}

impl core::fmt::Display for ProtoError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let s = match self {
            ProtoError::Truncated => "buffer truncated",
            ProtoError::TrailingBytes => "unexpected trailing bytes",
            ProtoError::BadHeader => "bad magic or version",
            ProtoError::BadField => "field out of range",
            ProtoError::BufferTooSmall => "output buffer too small",
            ProtoError::BadSignature => "signature does not verify",
        };
        f.write_str(s)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ProtoError {}

/// Little cursor over a byte slice used by the parsers. Every read is
/// bounds checked and returns [`ProtoError::Truncated`] instead of
/// panicking.
pub(crate) struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }

    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], ProtoError> {
        let end = self.pos.checked_add(n).ok_or(ProtoError::Truncated)?;
        let s = self.buf.get(self.pos..end).ok_or(ProtoError::Truncated)?;
        self.pos = end;
        Ok(s)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], ProtoError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, ProtoError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, ProtoError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, ProtoError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub(crate) fn finish(self) -> Result<(), ProtoError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(ProtoError::TrailingBytes)
        }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }
}

/// Bounds checked writer into a caller provided buffer.
pub(crate) struct Writer<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Writer<'a> {
    pub(crate) fn new(buf: &'a mut [u8]) -> Self {
        Writer { buf, pos: 0 }
    }

    pub(crate) fn put(&mut self, b: &[u8]) -> Result<(), ProtoError> {
        let end = self
            .pos
            .checked_add(b.len())
            .ok_or(ProtoError::BufferTooSmall)?;
        let dst = self
            .buf
            .get_mut(self.pos..end)
            .ok_or(ProtoError::BufferTooSmall)?;
        dst.copy_from_slice(b);
        self.pos = end;
        Ok(())
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }
}

pub mod linux_wire;
