//! Mutual HMAC handshake and the authenticated channel.
//!
//! ```text
//! client                                   agent
//!   Hello { version, role, cn }  ------->
//!                                <-------  Challenge { version, sn, HMAC(t, "server" | cn | sn) }
//!   checks server proof
//!   Proof { HMAC(t, "client" | sn | cn) } ------->
//!                                          checks client proof
//!                                <-------  Welcome { agent }
//! key = HMAC(t, "session" | cn | sn)
//! frame = HMAC(key, dir | seq | body) | seq | body
//! ```

use crate::frame::{read_frame, write_frame};
use crate::{IpcError, IPC_VERSION};
use hmac::{Hmac, Mac};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::io::{Read, Write};
use std::path::Path;

type HmacSha256 = Hmac<Sha256>;

/// The shared secret between the agent and its local clients.
#[derive(Clone, PartialEq, Eq)]
pub struct Token([u8; 32]);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}

impl Token {
    /// Wraps raw bytes.
    pub fn from_bytes(b: [u8; 32]) -> Token {
        Token(b)
    }

    /// A fresh random token.
    pub fn generate() -> Result<Token, IpcError> {
        let mut b = [0u8; 32];
        getrandom::getrandom(&mut b)
            .map_err(|e| IpcError::Io(std::io::Error::other(e.to_string())))?;
        Ok(Token(b))
    }

    /// Reads a token file (64 hex characters).
    pub fn load(path: &Path) -> Result<Token, IpcError> {
        let s = std::fs::read_to_string(path)?;
        let b = from_hex(s.trim())
            .ok_or_else(|| IpcError::Malformed("token file is not 64 hex characters".into()))?;
        Ok(Token(b))
    }

    /// Writes a token file readable by local accounts only. On Unix the
    /// file mode is 0640 (owner and the `valkyr` group); on Windows the
    /// file inherits the ACL of the agent data directory.
    pub fn store(&self, path: &Path) -> Result<(), IpcError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, hex(&self.0))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o640))?;
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    fn mac(&self, parts: &[&[u8]]) -> [u8; 32] {
        mac_with(&self.0, parts)
    }
}

fn mac_with(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = HmacSha256::new_from_slice(key).expect("hmac accepts any key length");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

fn check_with(key: &[u8], parts: &[&[u8]], tag: &[u8]) -> bool {
    let mut m = HmacSha256::new_from_slice(key).expect("hmac accepts any key length");
    for p in parts {
        m.update(p);
    }
    m.verify_slice(tag).is_ok()
}

/// Lower case hex.
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Parses 64 hex characters.
pub fn from_hex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn nonce() -> Result<[u8; 32], IpcError> {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).map_err(|e| IpcError::Io(std::io::Error::other(e.to_string())))?;
    Ok(b)
}

/// Who is connecting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The companion app.
    Companion,
    /// A game process using `valkyr-client`.
    Game,
}

#[derive(Serialize, Deserialize)]
struct Hello {
    version: u16,
    role: Role,
    nonce: String,
}

#[derive(Serialize, Deserialize)]
struct Challenge {
    version: u16,
    nonce: String,
    proof: String,
}

#[derive(Serialize, Deserialize)]
struct Proof {
    proof: String,
}

#[derive(Serialize, Deserialize)]
struct Welcome {
    agent: String,
}

fn send_json<S: Write, T: Serialize>(s: &mut S, v: &T) -> Result<(), IpcError> {
    let b = serde_json::to_vec(v).map_err(|e| IpcError::Malformed(e.to_string()))?;
    write_frame(s, &b)
}

fn recv_json<S: Read, T: DeserializeOwned>(s: &mut S) -> Result<T, IpcError> {
    let b = read_frame(s)?;
    serde_json::from_slice(&b).map_err(|e| IpcError::Malformed(e.to_string()))
}

fn decode_nonce(s: &str) -> Result<[u8; 32], IpcError> {
    from_hex(s).ok_or(IpcError::Auth("bad nonce"))
}

/// An authenticated, integrity protected connection.
#[derive(Debug)]
pub struct Channel<S> {
    stream: S,
    key: [u8; 32],
    send_seq: u64,
    recv_seq: u64,
    send_dir: u8,
    role: Role,
    peer: String,
}

const DIR_TO_AGENT: u8 = 1;
const DIR_TO_CLIENT: u8 = 2;

impl<S: Read + Write> Channel<S> {
    /// Client side handshake.
    pub fn connect(mut stream: S, token: &Token, role: Role) -> Result<Channel<S>, IpcError> {
        let cn = nonce()?;
        send_json(
            &mut stream,
            &Hello {
                version: IPC_VERSION,
                role,
                nonce: hex(&cn),
            },
        )?;
        let ch: Challenge = recv_json(&mut stream)?;
        if ch.version != IPC_VERSION {
            return Err(IpcError::Version(ch.version));
        }
        let sn = decode_nonce(&ch.nonce)?;
        let proof = from_hex(&ch.proof).ok_or(IpcError::Auth("bad server proof"))?;
        if !check_with(&token.0, &[b"valkyr-ipc-server", &cn, &sn], &proof) {
            return Err(IpcError::Auth(
                "the agent could not prove it knows the token",
            ));
        }
        let mine = token.mac(&[b"valkyr-ipc-client", &sn, &cn]);
        send_json(&mut stream, &Proof { proof: hex(&mine) })?;
        let w: Welcome = recv_json(&mut stream)?;
        let key = token.mac(&[b"valkyr-ipc-session", &cn, &sn]);
        Ok(Channel {
            stream,
            key,
            send_seq: 0,
            recv_seq: 0,
            send_dir: DIR_TO_AGENT,
            role,
            peer: w.agent,
        })
    }

    /// Agent side handshake. `agent` is the name and version sent back.
    pub fn accept(mut stream: S, token: &Token, agent: &str) -> Result<Channel<S>, IpcError> {
        let hello: Hello = recv_json(&mut stream)?;
        if hello.version != IPC_VERSION {
            return Err(IpcError::Version(hello.version));
        }
        let cn = decode_nonce(&hello.nonce)?;
        let sn = nonce()?;
        let proof = token.mac(&[b"valkyr-ipc-server", &cn, &sn]);
        send_json(
            &mut stream,
            &Challenge {
                version: IPC_VERSION,
                nonce: hex(&sn),
                proof: hex(&proof),
            },
        )?;
        let p: Proof = recv_json(&mut stream)?;
        let theirs = from_hex(&p.proof).ok_or(IpcError::Auth("bad client proof"))?;
        if !check_with(&token.0, &[b"valkyr-ipc-client", &sn, &cn], &theirs) {
            return Err(IpcError::Auth(
                "the client could not prove it knows the token",
            ));
        }
        send_json(
            &mut stream,
            &Welcome {
                agent: agent.into(),
            },
        )?;
        let key = token.mac(&[b"valkyr-ipc-session", &cn, &sn]);
        Ok(Channel {
            stream,
            key,
            send_seq: 0,
            recv_seq: 0,
            send_dir: DIR_TO_CLIENT,
            role: hello.role,
            peer: String::new(),
        })
    }

    /// Role announced by the client.
    pub fn role(&self) -> Role {
        self.role
    }

    /// Agent name and version (client side only).
    pub fn peer(&self) -> &str {
        &self.peer
    }

    /// Sends one message.
    pub fn send<T: Serialize>(&mut self, v: &T) -> Result<(), IpcError> {
        let body = serde_json::to_vec(v).map_err(|e| IpcError::Malformed(e.to_string()))?;
        self.send_seq += 1;
        let seq = self.send_seq.to_le_bytes();
        let tag = mac_with(&self.key, &[&[self.send_dir], &seq, &body]);
        let mut frame = Vec::with_capacity(40 + body.len());
        frame.extend_from_slice(&tag);
        frame.extend_from_slice(&seq);
        frame.extend_from_slice(&body);
        write_frame(&mut self.stream, &frame)
    }

    /// Receives one message. Any MAC or sequence error is fatal for the
    /// connection.
    pub fn recv<T: DeserializeOwned>(&mut self) -> Result<T, IpcError> {
        let frame = read_frame(&mut self.stream)?;
        if frame.len() < 40 {
            return Err(IpcError::Auth("short frame"));
        }
        let (tag, rest) = frame.split_at(32);
        let (seq, body) = rest.split_at(8);
        let dir = if self.send_dir == DIR_TO_AGENT {
            DIR_TO_CLIENT
        } else {
            DIR_TO_AGENT
        };
        if !check_with(&self.key, &[&[dir], seq, body], tag) {
            return Err(IpcError::Auth("frame MAC"));
        }
        let seq = u64::from_le_bytes(seq.try_into().expect("8 bytes"));
        if seq != self.recv_seq + 1 {
            return Err(IpcError::Auth("frame sequence"));
        }
        self.recv_seq = seq;
        serde_json::from_slice(body).map_err(|e| IpcError::Malformed(e.to_string()))
    }

    /// Sends a request and waits for the answer.
    pub fn call<Q: Serialize, A: DeserializeOwned>(&mut self, q: &Q) -> Result<A, IpcError> {
        self.send(q)?;
        self.recv()
    }

    /// The underlying stream (for timeouts).
    pub fn stream(&self) -> &S {
        &self.stream
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    fn pair(
        agent_token: Token,
        client_token: Token,
    ) -> (
        Result<Channel<TcpStream>, IpcError>,
        Result<Channel<TcpStream>, IpcError>,
    ) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let t = thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            Channel::accept(s, &agent_token, "valkyr-agent test")
        });
        let c = Channel::connect(
            TcpStream::connect(addr).unwrap(),
            &client_token,
            Role::Companion,
        );
        (t.join().unwrap(), c)
    }

    #[test]
    fn handshake_and_messages() {
        let tok = Token::from_bytes([3; 32]);
        let (a, c) = pair(tok.clone(), tok);
        let (mut a, mut c) = (a.unwrap(), c.unwrap());
        assert_eq!(c.peer(), "valkyr-agent test");
        assert_eq!(a.role(), Role::Companion);
        c.send(&vec![1, 2, 3]).unwrap();
        assert_eq!(a.recv::<Vec<u8>>().unwrap(), vec![1, 2, 3]);
        a.send(&"ok").unwrap();
        assert_eq!(c.recv::<String>().unwrap(), "ok");
    }

    #[test]
    fn wrong_token_fails_both_ways() {
        let (a, c) = pair(Token::from_bytes([1; 32]), Token::from_bytes([2; 32]));
        assert!(matches!(c, Err(IpcError::Auth(_))));
        assert!(a.is_err());
    }

    #[test]
    fn token_file_roundtrip() {
        let dir = std::env::temp_dir().join(format!("valkyr-ipc-test-{}", std::process::id()));
        let p = dir.join("token");
        let t = Token::generate().unwrap();
        t.store(&p).unwrap();
        assert_eq!(Token::load(&p).unwrap(), t);
        std::fs::write(&p, "nope").unwrap();
        assert!(Token::load(&p).is_err());
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(format!("{t:?}"), "Token(..)");
    }

    /// A stream that records writes and replays scripted reads.
    struct Script {
        input: std::io::Cursor<Vec<u8>>,
        output: Vec<u8>,
    }
    impl Read for Script {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(b)
        }
    }
    impl Write for Script {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.output.write(b)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn tampered_replayed_and_reflected_frames_are_rejected() {
        let key = [9u8; 32];
        let mk = |dir: u8, seq: u64, body: &[u8]| {
            let s = seq.to_le_bytes();
            let mut f = mac_with(&key, &[&[dir], &s, body]).to_vec();
            f.extend_from_slice(&s);
            f.extend_from_slice(body);
            let mut out = Vec::new();
            write_frame(&mut out, &f).unwrap();
            out
        };
        let chan = |input: Vec<u8>| Channel {
            stream: Script {
                input: std::io::Cursor::new(input),
                output: Vec::new(),
            },
            key,
            send_seq: 0,
            recv_seq: 0,
            send_dir: DIR_TO_AGENT,
            role: Role::Companion,
            peer: String::new(),
        };
        let good = mk(DIR_TO_CLIENT, 1, b"1");
        assert_eq!(chan(good.clone()).recv::<u8>().unwrap(), 1);
        let mut replay = good.clone();
        replay.extend_from_slice(&good);
        let mut c = chan(replay);
        c.recv::<u8>().unwrap();
        assert!(matches!(
            c.recv::<u8>(),
            Err(IpcError::Auth("frame sequence"))
        ));
        assert!(
            chan(mk(DIR_TO_AGENT, 1, b"1")).recv::<u8>().is_err(),
            "own frame reflected back"
        );
        let mut bad = good;
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(chan(bad).recv::<u8>().is_err());
    }

    #[test]
    fn hex_helpers() {
        assert_eq!(from_hex(&hex(&[7; 32])), Some([7; 32]));
        assert_eq!(from_hex("zz"), None);
    }
}
