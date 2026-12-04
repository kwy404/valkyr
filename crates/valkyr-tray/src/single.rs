//! Single instance.
//!
//! The first instance listens on a loopback port and records the port and
//! a random nonce in `instance.json` (created with `create_new`, so two
//! instances cannot both claim it). A second instance sends the nonce and
//! `show`, the first one opens its dashboard, and the second exits. A
//! stale file from a crashed instance is detected because nobody answers
//! on its port.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Held by the primary instance; removes the instance file on drop.
#[derive(Debug)]
pub struct Guard {
    path: PathBuf,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn nonce() -> String {
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).expect("os random source");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn ask_existing(path: &Path) -> bool {
    let Ok(s) = std::fs::read_to_string(path) else {
        return false;
    };
    let Some((port, nonce)) = s.trim().split_once(' ') else {
        return false;
    };
    let Ok(port) = port.parse::<u16>() else {
        return false;
    };
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut c) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else {
        return false;
    };
    let _ = c.set_read_timeout(Some(Duration::from_millis(800)));
    if writeln!(c, "{nonce} show").is_err() {
        return false;
    }
    let mut line = String::new();
    BufReader::new(c).read_line(&mut line).is_ok() && line.trim() == "ok"
}

/// Becomes the primary instance (returns the guard) or hands over to the
/// running one (returns `None`). `on_show` runs on a background thread
/// each time another launch asks to show the dashboard.
pub fn acquire<F: Fn() + Send + 'static>(dir: &Path, on_show: F) -> std::io::Result<Option<Guard>> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join("instance.lock");
    for _ in 0..2 {
        if ask_existing(&path) {
            return Ok(None);
        }
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let secret = nonce();
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                write!(f, "{port} {secret}")?;
                std::thread::spawn(move || {
                    for s in listener.incoming().flatten() {
                        let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                        let mut line = String::new();
                        let mut r = BufReader::new(&s);
                        if r.read_line(&mut line).is_ok() && line.trim() == format!("{secret} show")
                        {
                            let _ = (&s).write_all(b"ok\n");
                            on_show();
                        }
                    }
                });
                return Ok(Some(Guard { path }));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // Someone holds the file but did not answer: stale.
                if !ask_existing(&path) {
                    let _ = std::fs::remove_file(&path);
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other(
        "could not claim the single instance lock",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn second_instance_hands_over_and_stale_lock_is_taken() {
        let dir = std::env::temp_dir().join(format!("valkyr-single-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shown = Arc::new(AtomicUsize::new(0));
        let s2 = shown.clone();
        let first = acquire(&dir, move || {
            s2.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        assert!(first.is_some());
        assert!(acquire(&dir, || {}).unwrap().is_none());
        for _ in 0..50 {
            if shown.load(Ordering::SeqCst) == 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(shown.load(Ordering::SeqCst), 1);
        drop(first);
        std::fs::write(dir.join("instance.lock"), "1 dead").unwrap();
        assert!(acquire(&dir, || {}).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
