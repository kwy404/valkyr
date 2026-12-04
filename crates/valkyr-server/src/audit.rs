//! Append only audit log: a JSON lines file on disk plus an in memory tail.
//!
//! The file is only ever opened in append mode. Entries record who (the key
//! name, never the key) did what to whom: appeals, jury administration,
//! votes, enforcement decisions and service start and stop.

use crate::types::AuditEntry;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The audit log.
#[derive(Debug)]
pub struct AuditLog {
    file: Option<Mutex<File>>,
    tail: Mutex<VecDeque<AuditEntry>>,
    cap: usize,
    sink: Option<Arc<dyn crate::storage::Storage>>,
}

impl AuditLog {
    /// Memory only log.
    pub fn memory(cap: usize) -> AuditLog {
        AuditLog {
            file: None,
            tail: Mutex::new(VecDeque::new()),
            cap: cap.max(1),
            sink: None,
        }
    }

    /// Log backed by a JSON lines file. The last `cap` existing entries are
    /// loaded into the tail.
    ///
    /// # Errors
    /// When the file or its directory cannot be created or opened.
    pub fn open(path: &Path, cap: usize) -> std::io::Result<AuditLog> {
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir)?;
            }
        }
        let mut tail = VecDeque::new();
        if let Ok(f) = File::open(path) {
            for line in BufReader::new(f).lines().map_while(Result::ok) {
                if let Ok(e) = serde_json::from_str::<AuditEntry>(&line) {
                    tail.push_back(e);
                    if tail.len() > cap.max(1) {
                        tail.pop_front();
                    }
                }
            }
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(AuditLog {
            file: Some(Mutex::new(file)),
            tail: Mutex::new(tail),
            cap: cap.max(1),
            sink: None,
        })
    }

    /// Also writes every entry to a storage backend (the audit table).
    pub fn set_sink(&mut self, sink: Arc<dyn crate::storage::Storage>) {
        self.sink = Some(sink);
    }

    /// Replaces the in memory tail (oldest first), for example with the
    /// newest entries of the audit table.
    pub fn replace_tail(&self, entries: Vec<AuditEntry>) {
        let mut t = self.tail.lock().unwrap_or_else(|p| p.into_inner());
        t.clear();
        let skip = entries.len().saturating_sub(self.cap);
        t.extend(entries.into_iter().skip(skip));
    }

    /// Appends an entry.
    pub fn record(&self, at_ms: u64, actor: &str, action: &str, target: &str, detail: &str) {
        let e = AuditEntry {
            at_ms,
            actor: actor.into(),
            action: action.into(),
            target: target.into(),
            detail: detail.into(),
        };
        if let Some(s) = &self.sink {
            if let Err(err) = s.append_audit(&e) {
                eprintln!("valkyr: audit log write failed: {err}");
            }
        }
        if let Some(f) = &self.file {
            let mut line = serde_json::to_string(&e).unwrap_or_default();
            line.push('\n');
            let mut f = f.lock().unwrap_or_else(|p| p.into_inner());
            if let Err(err) = f.write_all(line.as_bytes()) {
                eprintln!("valkyr: audit log write failed: {err}");
            }
        }
        let mut t = self.tail.lock().unwrap_or_else(|p| p.into_inner());
        t.push_back(e);
        while t.len() > self.cap {
            t.pop_front();
        }
    }

    /// Up to `limit` entries, newest first.
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        let t = self.tail.lock().unwrap_or_else(|p| p.into_inner());
        t.iter().rev().take(limit).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_and_reloads() {
        let dir = std::env::temp_dir().join(format!(
            "valkyr-audit-{}",
            crate::hex::random_hex(6).unwrap()
        ));
        let path = dir.join("a.jsonl");
        {
            let log = AuditLog::open(&path, 2).unwrap();
            log.record(1, "ops", "player.clear", "player:1", "");
            log.record(2, "ops", "player.clear", "player:2", "");
            log.record(3, "ops", "player.clear", "player:3", "x");
            let r = log.recent(10);
            assert_eq!(r.len(), 2);
            assert_eq!(r[0].at_ms, 3);
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 3);
        let log = AuditLog::open(&path, 5).unwrap();
        assert_eq!(log.recent(10).len(), 3);
        log.record(4, "sys", "start", "", "");
        assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 4);
        let _ = std::fs::remove_dir_all(dir);
    }
}
