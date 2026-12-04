//! Length prefixed frames.

use crate::{IpcError, MAX_FRAME};
use std::io::{Read, Write};

/// Writes one frame.
pub fn write_frame<W: Write>(w: &mut W, body: &[u8]) -> Result<(), IpcError> {
    if body.len() > MAX_FRAME {
        return Err(IpcError::Malformed(format!(
            "frame of {} bytes",
            body.len()
        )));
    }
    w.write_all(&(body.len() as u32).to_le_bytes())?;
    w.write_all(body)?;
    w.flush()?;
    Ok(())
}

/// Reads one frame. The length is checked before any allocation.
pub fn read_frame<R: Read>(r: &mut R) -> Result<Vec<u8>, IpcError> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(IpcError::Malformed(format!("frame of {len} bytes")));
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body)?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_limits() {
        let mut buf = Vec::new();
        write_frame(&mut buf, b"hello").unwrap();
        write_frame(&mut buf, b"").unwrap();
        let mut r = &buf[..];
        assert_eq!(read_frame(&mut r).unwrap(), b"hello");
        assert_eq!(read_frame(&mut r).unwrap(), b"");
        assert!(read_frame(&mut r).is_err());
        let big = vec![0u8; MAX_FRAME + 1];
        assert!(write_frame(&mut Vec::new(), &big).is_err());
        let mut evil = &((MAX_FRAME as u32 + 1).to_le_bytes())[..];
        assert!(matches!(read_frame(&mut evil), Err(IpcError::Malformed(_))));
    }
}
