//! Where the service keeps its state between runs.
//!
//! The in memory state is the working set; a [`Storage`] backend loads it on
//! start, saves it every `server.save_interval_secs` and on shutdown, and
//! receives every audit entry as it happens. Backends:
//!
//! * `sqlite` (default): one file, `<state_dir>/valkyr.db`, or an in memory
//!   database without a `state_dir`;
//! * `postgres`: a shared database for production and for several servers
//!   (URL from `VALKYR_DATABASE_URL`);
//! * `files`: the JSON files written by earlier versions.
//!
//! The SQL backends share one schema, created and upgraded by the versioned
//! migrations embedded in the binary ([`MIGRATIONS`]). They run on start and
//! with `valkyr migrate`. Saves only write rows whose content changed.

mod files;
#[cfg(feature = "postgres")]
mod pg;
mod sql;
mod sqlite;

use crate::config::{KeyConfig, ServerConfig, StorageBackend, WebhookConfig};
use crate::moderation::Store;
use crate::types::AuditEntry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use valkyr_core::trust::PlayerTrust;
use valkyr_core::{PlayerId, Verdict};

pub use files::FileStorage;
pub use sql::SqlStorage;

/// A storage failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageError(pub String);

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "storage: {}", self.0)
    }
}

impl std::error::Error for StorageError {}

impl StorageError {
    pub(crate) fn new(context: &str, e: impl fmt::Display) -> StorageError {
        StorageError(format!("{context}: {e}"))
    }
}

/// One embedded schema migration.
#[derive(Clone, Copy, Debug)]
pub struct Migration {
    /// Version, starting at 1, without gaps.
    pub version: u32,
    /// Short name.
    pub name: &'static str,
    /// Portable SQL; `{id_pk}` is replaced by the dialect's auto increment
    /// primary key.
    pub sql: &'static str,
}

/// Every migration, oldest first.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "initial",
    sql: include_str!("migrations/0001_initial.sql"),
}];

/// Latest schema version.
pub fn latest_version() -> u32 {
    MIGRATIONS.last().map_or(0, |m| m.version)
}

/// Account link state: token hashes only, never raw tokens or the salt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkState {
    /// Accounts by salted token hash.
    pub tokens: BTreeMap<String, BTreeSet<u64>>,
    /// `(kind, hash)` pairs by account.
    pub by_account: BTreeMap<u64, BTreeSet<(String, String)>>,
    /// Last time each account presented a token (Unix ms).
    pub last_seen: BTreeMap<u64, u64>,
}

/// Everything that is saved.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Trust records by player.
    pub trust: BTreeMap<PlayerId, PlayerTrust>,
    /// Recent verdicts by player, oldest first.
    pub history: BTreeMap<PlayerId, Vec<Verdict>>,
    /// Bans, appeals, warnings, kicks and waves.
    pub moderation: Store,
    /// Account links, when linking is enabled.
    pub links: Option<LinkState>,
    /// Other state as JSON documents: `population`, `review`, `meta`,
    /// `guard`, `idempotency`.
    pub documents: BTreeMap<String, String>,
}

/// An API key as stored: the SHA-256 of the key, never the key.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRecord {
    /// Key name (actor in the audit log).
    pub name: String,
    /// SHA-256 of the key.
    pub key_sha256: [u8; 32],
    /// Role names.
    pub roles: Vec<String>,
    /// Juror bound to the key.
    pub juror: Option<u64>,
    /// Rate limit override.
    pub rate_per_sec: Option<f64>,
    /// Burst override.
    pub rate_burst: Option<f64>,
    /// `config` for keys mirrored from the configuration file, `db` for
    /// keys managed in the database.
    pub source: String,
}

impl KeyRecord {
    /// Record of a configured key.
    pub fn from_config(k: &KeyConfig) -> KeyRecord {
        use sha2::{Digest, Sha256};
        KeyRecord {
            name: k.name.clone(),
            key_sha256: Sha256::digest(k.key.as_bytes()).into(),
            roles: k
                .all_roles()
                .iter()
                .map(|r| r.as_str().to_string())
                .collect(),
            juror: k.juror,
            rate_per_sec: k.rate_per_sec,
            rate_burst: k.rate_burst,
            source: SOURCE_CONFIG.into(),
        }
    }
}

/// Source tag of rows mirrored from the configuration file.
pub const SOURCE_CONFIG: &str = "config";
/// Source tag of rows managed in the database.
pub const SOURCE_DB: &str = "db";

/// A storage backend.
pub trait Storage: Send + Sync + fmt::Debug {
    /// Backend name.
    fn backend(&self) -> StorageBackend;

    /// Applies pending migrations; returns the schema version.
    ///
    /// # Errors
    /// Database errors.
    fn migrate(&self) -> Result<u32, StorageError>;

    /// Current schema version (0 for a new database).
    ///
    /// # Errors
    /// Database errors.
    fn schema_version(&self) -> Result<u32, StorageError>;

    /// Loads the saved state (empty when nothing was saved yet).
    ///
    /// # Errors
    /// Database errors or corrupt records.
    fn load(&self) -> Result<Snapshot, StorageError>;

    /// Saves the state. `now_ms` stamps changed rows.
    ///
    /// # Errors
    /// Database errors.
    fn save(&self, s: &Snapshot, now_ms: u64) -> Result<(), StorageError>;

    /// Removes a player's trust record and verdict history (appeal granted).
    ///
    /// # Errors
    /// Database errors.
    fn delete_player(&self, player: PlayerId) -> Result<(), StorageError>;

    /// Appends an audit entry. Backends without an audit table do nothing
    /// (the audit log file is written separately).
    ///
    /// # Errors
    /// Database errors.
    fn append_audit(&self, e: &AuditEntry) -> Result<(), StorageError>;

    /// Up to `limit` audit entries, newest first. `None` when the backend
    /// keeps no audit log.
    ///
    /// # Errors
    /// Database errors.
    fn recent_audit(&self, limit: usize) -> Result<Option<Vec<AuditEntry>>, StorageError>;

    /// Replaces the configuration mirrored keys with `config` and returns
    /// every key to accept: the configured ones plus keys managed in the
    /// database.
    ///
    /// # Errors
    /// Database errors.
    fn sync_keys(&self, config: &[KeyRecord], now_ms: u64) -> Result<Vec<KeyRecord>, StorageError>;

    /// Same as [`Storage::sync_keys`] for webhooks.
    ///
    /// # Errors
    /// Database errors.
    fn sync_webhooks(
        &self,
        config: &[WebhookConfig],
        now_ms: u64,
    ) -> Result<Vec<WebhookConfig>, StorageError>;

    /// Mirrors the effective rule weights and returns them with the weights
    /// managed in the database applied on top.
    ///
    /// # Errors
    /// Database errors.
    fn sync_rules(
        &self,
        config: &BTreeMap<String, f64>,
        now_ms: u64,
    ) -> Result<BTreeMap<String, f64>, StorageError>;
}

/// Opens the configured backend (without migrating).
///
/// # Errors
/// A missing URL for postgres, or a database that cannot be opened.
pub fn open(config: &ServerConfig) -> Result<Arc<dyn Storage>, StorageError> {
    let st = &config.storage;
    match st.backend {
        StorageBackend::Files => Ok(Arc::new(FileStorage::new(config.server.state_dir.clone()))),
        StorageBackend::Sqlite => {
            let path = match st.resolved_url() {
                Some(u) => Some(std::path::PathBuf::from(
                    u.strip_prefix("sqlite://")
                        .or_else(|| u.strip_prefix("sqlite:"))
                        .unwrap_or(&u),
                )),
                None => config
                    .server
                    .state_dir
                    .as_ref()
                    .map(|d| d.join("valkyr.db")),
            };
            Ok(Arc::new(sqlite::open(path.as_deref())?))
        }
        StorageBackend::Postgres => {
            let url = st.resolved_url().ok_or_else(|| {
                StorageError(format!(
                    "the postgres backend needs {} (or storage.url)",
                    crate::config::DATABASE_URL_ENV
                ))
            })?;
            #[cfg(feature = "postgres")]
            {
                Ok(Arc::new(pg::open(&url, st.schema.as_deref())?))
            }
            #[cfg(not(feature = "postgres"))]
            {
                let _ = url;
                Err(StorageError(
                    "this build has no postgres support (cargo feature \"postgres\")".into(),
                ))
            }
        }
    }
}

/// Opens the configured backend and applies pending migrations.
///
/// # Errors
/// See [`open`] and [`Storage::migrate`].
pub fn open_and_migrate(config: &ServerConfig) -> Result<Arc<dyn Storage>, StorageError> {
    let s = open(config)?;
    s.migrate()?;
    Ok(s)
}
