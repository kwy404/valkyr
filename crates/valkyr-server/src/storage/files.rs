//! The JSON files of earlier versions in `state_dir` (no `state_dir`: no
//! persistence). Keys, webhooks and rule weights come from the
//! configuration only; the audit log is the JSON lines file.

use super::{KeyRecord, LinkState, Snapshot, Storage, StorageError};
use crate::config::{StorageBackend, WebhookConfig};
use crate::moderation::Store;
use crate::types::AuditEntry;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use valkyr_core::trust::PlayerTrust;
use valkyr_core::{PlayerId, Verdict};

/// File backend.
#[derive(Debug)]
pub struct FileStorage {
    dir: Option<PathBuf>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct LedgerFile {
    players: BTreeMap<PlayerId, PlayerTrust>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct LinksFile {
    tokens: BTreeMap<String, BTreeSet<u64>>,
    by_account: BTreeMap<u64, BTreeSet<(String, String)>>,
    last_seen: BTreeMap<u64, u64>,
}

/// Documents stored as `<name>.json`.
const DOCUMENTS: &[&str] = &["population", "review", "meta", "guard", "idempotency"];

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), StorageError> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| StorageError::new(&format!("cannot write {}", path.display()), e))
}

impl FileStorage {
    /// Files in `dir`; nothing is kept without one.
    pub fn new(dir: Option<PathBuf>) -> FileStorage {
        FileStorage { dir }
    }

    fn read(dir: &Path, name: &str) -> Result<Option<String>, StorageError> {
        let p = dir.join(name);
        match std::fs::read_to_string(&p) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(StorageError::new(
                &format!("cannot read {}", p.display()),
                e,
            )),
        }
    }
}

fn parse<T: for<'de> Deserialize<'de>>(name: &str, s: &str) -> Result<T, StorageError> {
    serde_json::from_str(s).map_err(|e| StorageError::new(&format!("corrupt {name}"), e))
}

fn enc<T: Serialize>(v: &T) -> Result<Vec<u8>, StorageError> {
    serde_json::to_vec(v).map_err(|e| StorageError::new("encode", e))
}

impl Storage for FileStorage {
    fn backend(&self) -> StorageBackend {
        StorageBackend::Files
    }

    fn migrate(&self) -> Result<u32, StorageError> {
        if let Some(d) = &self.dir {
            std::fs::create_dir_all(d).map_err(|e| {
                StorageError::new(&format!("cannot create state_dir {}", d.display()), e)
            })?;
        }
        Ok(0)
    }

    fn schema_version(&self) -> Result<u32, StorageError> {
        Ok(0)
    }

    fn load(&self) -> Result<Snapshot, StorageError> {
        let mut s = Snapshot::default();
        let Some(dir) = &self.dir else {
            return Ok(s);
        };
        if let Some(t) = Self::read(dir, "ledger.json")? {
            s.trust = parse::<LedgerFile>("ledger.json", &t)?.players;
        }
        if let Some(t) = Self::read(dir, "history.json")? {
            s.history = parse::<BTreeMap<PlayerId, Vec<Verdict>>>("history.json", &t)?;
        }
        if let Some(t) = Self::read(dir, "moderation.json")? {
            s.moderation = parse::<Store>("moderation.json", &t)?;
        }
        if let Some(t) = Self::read(dir, "links.json")? {
            let f: LinksFile = parse("links.json", &t)?;
            s.links = Some(LinkState {
                tokens: f.tokens,
                by_account: f.by_account,
                last_seen: f.last_seen,
            });
        }
        for name in DOCUMENTS {
            if let Some(t) = Self::read(dir, &format!("{name}.json"))? {
                s.documents.insert((*name).to_string(), t);
            }
        }
        Ok(s)
    }

    fn save(&self, s: &Snapshot, _now_ms: u64) -> Result<(), StorageError> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        self.migrate()?;
        let mut files: Vec<(String, Vec<u8>)> = vec![
            (
                "ledger.json".into(),
                enc(&LedgerFile {
                    players: s.trust.clone(),
                })?,
            ),
            ("history.json".into(), enc(&s.history)?),
            ("moderation.json".into(), enc(&s.moderation)?),
        ];
        if let Some(l) = &s.links {
            files.push((
                "links.json".into(),
                enc(&LinksFile {
                    tokens: l.tokens.clone(),
                    by_account: l.by_account.clone(),
                    last_seen: l.last_seen.clone(),
                })?,
            ));
        }
        for (name, body) in &s.documents {
            if DOCUMENTS.contains(&name.as_str()) {
                files.push((format!("{name}.json"), body.clone().into_bytes()));
            }
        }
        for (name, data) in files {
            write_atomic(&dir.join(name), &data)?;
        }
        Ok(())
    }

    fn delete_player(&self, _player: PlayerId) -> Result<(), StorageError> {
        // The next save rewrites the whole ledger.
        Ok(())
    }

    fn append_audit(&self, _e: &AuditEntry) -> Result<(), StorageError> {
        Ok(())
    }

    fn recent_audit(&self, _limit: usize) -> Result<Option<Vec<AuditEntry>>, StorageError> {
        Ok(None)
    }

    fn sync_keys(
        &self,
        config: &[KeyRecord],
        _now_ms: u64,
    ) -> Result<Vec<KeyRecord>, StorageError> {
        Ok(config.to_vec())
    }

    fn sync_webhooks(
        &self,
        config: &[WebhookConfig],
        _now_ms: u64,
    ) -> Result<Vec<WebhookConfig>, StorageError> {
        Ok(config.to_vec())
    }

    fn sync_rules(
        &self,
        config: &BTreeMap<String, f64>,
        _now_ms: u64,
    ) -> Result<BTreeMap<String, f64>, StorageError> {
        Ok(config.clone())
    }
}
