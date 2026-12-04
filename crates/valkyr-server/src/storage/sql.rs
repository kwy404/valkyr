//! The schema and queries shared by the SQLite and PostgreSQL backends.
//!
//! Statements use `?` placeholders; the PostgreSQL connection rewrites them
//! to `$1, $2, ...`. Player and record ids are stored as BIGINT (the bits
//! of the u64), records as JSON text.

use super::{KeyRecord, LinkState, Snapshot, Storage, StorageError, MIGRATIONS, SOURCE_CONFIG};
use crate::config::{StorageBackend, WebhookConfig};
use crate::moderation::{Store, HISTORY_CAP};
use crate::types::AuditEntry;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, MutexGuard};

/// A parameter or column value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Val {
    /// BIGINT.
    Int(Option<i64>),
    /// DOUBLE PRECISION.
    Real(Option<f64>),
    /// TEXT.
    Text(Option<String>),
}

impl Val {
    fn int(&self) -> Option<i64> {
        match self {
            Val::Int(v) => *v,
            Val::Real(v) => v.map(|x| x as i64),
            Val::Text(_) => None,
        }
    }

    fn real(&self) -> Option<f64> {
        match self {
            Val::Real(v) => *v,
            Val::Int(v) => v.map(|x| x as f64),
            Val::Text(_) => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Val::Text(v) => v.as_deref(),
            _ => None,
        }
    }
}

fn int(v: u64) -> Val {
    Val::Int(Some(v as i64))
}

fn opt_int(v: Option<u64>) -> Val {
    Val::Int(v.map(|x| x as i64))
}

fn text(s: impl Into<String>) -> Val {
    Val::Text(Some(s.into()))
}

/// SQL dialect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialect {
    Sqlite,
    Postgres,
}

/// A database connection.
pub(crate) trait Conn: Send {
    /// Dialect of the connection.
    fn dialect(&self) -> Dialect;
    /// Runs statements without parameters or results.
    fn batch(&mut self, sql: &str) -> Result<(), StorageError>;
    /// Runs one statement; returns the affected rows.
    fn exec(&mut self, sql: &str, params: &[Val]) -> Result<u64, StorageError>;
    /// Runs one query.
    fn query(&mut self, sql: &str, params: &[Val]) -> Result<Vec<Vec<Val>>, StorageError>;
}

/// A [`Storage`] on a SQL database.
pub struct SqlStorage {
    backend: StorageBackend,
    conn: Mutex<Box<dyn Conn>>,
    /// Fingerprints of the rows as last loaded or saved, by row key.
    saved: Mutex<HashMap<String, u64>>,
}

impl fmt::Debug for SqlStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqlStorage")
            .field("backend", &self.backend)
            .finish_non_exhaustive()
    }
}

fn fp(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn enc<T: Serialize>(v: &T) -> Result<String, StorageError> {
    serde_json::to_string(v).map_err(|e| StorageError::new("encode", e))
}

fn dec<T: DeserializeOwned>(what: &str, s: Option<&str>) -> Result<T, StorageError> {
    serde_json::from_str(s.unwrap_or("null")).map_err(|e| StorageError::new(what, e))
}

/// Serialized name of a unit enum (`"temporary"`).
fn tag<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|x| x.as_str().map(String::from))
        .unwrap_or_default()
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ModerationMeta {
    next_wave_ms: Option<u64>,
    next_ban: u64,
    next_appeal: u64,
    next_warning: u64,
    next_kick: u64,
    next_wave: u64,
}

/// Statements writing one row.
type Stmts = Vec<(&'static str, Vec<Val>)>;

/// Rows of one save, keyed like `saved`.
struct Plan {
    rows: Vec<(String, u64, Stmts)>,
    present: HashSet<String>,
}

impl Plan {
    fn new() -> Plan {
        Plan {
            rows: Vec::new(),
            present: HashSet::new(),
        }
    }

    fn row(&mut self, key: String, body: &str, stmts: Stmts) {
        self.present.insert(key.clone());
        self.rows.push((key, fp(body), stmts));
    }
}

const UPSERT_TRUST: &str = "INSERT INTO trust (player, record, updated_ms) VALUES (?, ?, ?) \
     ON CONFLICT (player) DO UPDATE SET record = excluded.record, updated_ms = excluded.updated_ms";
const UPSERT_BAN: &str =
    "INSERT INTO bans (id, player, kind, scope, status, created_ms, expires_ms, record) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (id) DO UPDATE SET player = excluded.player, \
     kind = excluded.kind, scope = excluded.scope, status = excluded.status, \
     created_ms = excluded.created_ms, expires_ms = excluded.expires_ms, record = excluded.record";
const UPSERT_APPEAL: &str = "INSERT INTO appeals (id, ban_id, player, status, filed_ms, record) \
     VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT (id) DO UPDATE SET status = excluded.status, \
     record = excluded.record";
const UPSERT_WARNING: &str =
    "INSERT INTO warnings (id, player, at_ms, record) VALUES (?, ?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET record = excluded.record";
const UPSERT_KICK: &str = "INSERT INTO kicks (id, player, at_ms, record) VALUES (?, ?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET record = excluded.record";
const UPSERT_WAVE: &str = "INSERT INTO waves (id, executed_ms, record) VALUES (?, ?, ?) \
     ON CONFLICT (id) DO UPDATE SET record = excluded.record";
const UPSERT_DOC: &str = "INSERT INTO documents (name, body, updated_ms) VALUES (?, ?, ?) \
     ON CONFLICT (name) DO UPDATE SET body = excluded.body, updated_ms = excluded.updated_ms";
const UPSERT_SEEN: &str = "INSERT INTO account_seen (account, last_seen_ms) VALUES (?, ?) \
     ON CONFLICT (account) DO UPDATE SET last_seen_ms = excluded.last_seen_ms";
const INSERT_LINK: &str = "INSERT INTO account_links (token_hash, account, kind) VALUES (?, ?, ?) \
     ON CONFLICT (token_hash, account, kind) DO NOTHING";

impl SqlStorage {
    pub(crate) fn new(backend: StorageBackend, conn: Box<dyn Conn>) -> SqlStorage {
        SqlStorage {
            backend,
            conn: Mutex::new(conn),
            saved: Mutex::new(HashMap::new()),
        }
    }

    fn conn(&self) -> MutexGuard<'_, Box<dyn Conn>> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Runs `f` in a transaction.
    fn tx<T>(
        &self,
        f: impl FnOnce(&mut dyn Conn) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        let mut c = self.conn();
        c.batch("BEGIN")?;
        match f(c.as_mut()) {
            Ok(v) => {
                c.batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = c.batch("ROLLBACK");
                Err(e)
            }
        }
    }

    fn version_of(c: &mut dyn Conn) -> Result<u32, StorageError> {
        let exists_sql = match c.dialect() {
            Dialect::Sqlite => {
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'"
            }
            Dialect::Postgres => {
                "SELECT count(*) FROM information_schema.tables \
                 WHERE table_name = 'schema_migrations' AND table_schema = current_schema()"
            }
        };
        let n = c.query(exists_sql, &[])?;
        if n.first().and_then(|r| r[0].int()).unwrap_or(0) == 0 {
            return Ok(0);
        }
        let v = c.query("SELECT max(version) FROM schema_migrations", &[])?;
        Ok(v.first().and_then(|r| r[0].int()).unwrap_or(0) as u32)
    }

    fn load_records<T: DeserializeOwned + Serialize>(
        c: &mut dyn Conn,
        sql: &str,
        prefix: &str,
        id: impl Fn(&T) -> u64,
        saved: &mut HashMap<String, u64>,
    ) -> Result<Vec<T>, StorageError> {
        let mut out = Vec::new();
        for r in c.query(sql, &[])? {
            let v: T = dec(prefix, r[0].text())?;
            saved.insert(format!("{prefix}/{}", id(&v)), fp(&enc(&v)?));
            out.push(v);
        }
        Ok(out)
    }
}

impl Storage for SqlStorage {
    fn backend(&self) -> StorageBackend {
        self.backend
    }

    fn migrate(&self) -> Result<u32, StorageError> {
        let now = crate::now_ms();
        self.tx(|c| {
            if c.dialect() == Dialect::Postgres {
                // Servers starting together migrate one at a time.
                c.batch("SELECT pg_advisory_xact_lock(7420001)")?;
            }
            c.batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (\
                 version BIGINT PRIMARY KEY, name TEXT NOT NULL, applied_ms BIGINT NOT NULL)",
            )?;
            let current = Self::version_of(c)?;
            let latest = super::latest_version();
            if current > latest {
                return Err(StorageError(format!(
                    "database schema version {current} is newer than this binary ({latest}); upgrade valkyr"
                )));
            }
            let id_pk = match c.dialect() {
                Dialect::Sqlite => "INTEGER PRIMARY KEY AUTOINCREMENT",
                Dialect::Postgres => "BIGSERIAL PRIMARY KEY",
            };
            for m in MIGRATIONS.iter().filter(|m| m.version > current) {
                c.batch(&m.sql.replace("{id_pk}", id_pk))
                    .map_err(|e| StorageError(format!("migration {} ({}): {}", m.version, m.name, e.0)))?;
                c.exec(
                    "INSERT INTO schema_migrations (version, name, applied_ms) VALUES (?, ?, ?)",
                    &[int(u64::from(m.version)), text(m.name), int(now)],
                )?;
            }
            Ok(latest)
        })
    }

    fn schema_version(&self) -> Result<u32, StorageError> {
        Self::version_of(self.conn().as_mut())
    }

    fn load(&self) -> Result<Snapshot, StorageError> {
        let mut saved = HashMap::new();
        let mut c = self.conn();
        let c = c.as_mut();
        let mut s = Snapshot::default();
        for r in c.query("SELECT player, record FROM trust", &[])? {
            let p = r[0].int().unwrap_or(0) as u64;
            let t: valkyr_core::trust::PlayerTrust = dec("trust", r[1].text())?;
            saved.insert(format!("t/{p}"), fp(&enc(&t)?));
            s.trust.insert(p, t);
        }
        for r in c.query(
            "SELECT player, verdict FROM trust_history ORDER BY player, seq",
            &[],
        )? {
            let p = r[0].int().unwrap_or(0) as u64;
            s.history
                .entry(p)
                .or_default()
                .push(dec("trust_history", r[1].text())?);
        }
        for (p, h) in &s.history {
            saved.insert(format!("h/{p}"), fp(&enc(h)?));
        }
        let mut m = Store::default();
        for b in Self::load_records(
            c,
            "SELECT record FROM bans ORDER BY id",
            "b",
            |b: &crate::types::Ban| b.id,
            &mut saved,
        )? {
            m.bans.insert(b.id, b);
        }
        for a in Self::load_records(
            c,
            "SELECT record FROM appeals ORDER BY id",
            "a",
            |a: &crate::types::Appeal| a.id,
            &mut saved,
        )? {
            m.appeals.insert(a.id, a);
        }
        let recent = |table: &str| {
            format!("SELECT record FROM (SELECT id, record FROM {table} ORDER BY id DESC LIMIT {HISTORY_CAP}) r ORDER BY id")
        };
        m.warnings = Self::load_records(
            c,
            &recent("warnings"),
            "w",
            |w: &crate::types::Warning| w.id,
            &mut saved,
        )?
        .into();
        m.kicks = Self::load_records(
            c,
            &recent("kicks"),
            "k",
            |k: &crate::types::Kick| k.id,
            &mut saved,
        )?
        .into();
        m.waves = Self::load_records(
            c,
            &recent("waves"),
            "v",
            |w: &crate::types::Wave| w.id,
            &mut saved,
        )?
        .into();
        for r in c.query("SELECT name, body FROM documents", &[])? {
            let name = r[0].text().unwrap_or_default().to_string();
            let body = r[1].text().unwrap_or_default().to_string();
            saved.insert(format!("d/{name}"), fp(&body));
            s.documents.insert(name, body);
        }
        if let Some(meta) = s.documents.remove("moderation") {
            saved.insert("d/moderation".into(), fp(&meta));
            let mm: ModerationMeta = dec("moderation", Some(&meta))?;
            m.next_wave_ms = mm.next_wave_ms;
            m.next_ban = mm.next_ban;
            m.next_appeal = mm.next_appeal;
            m.next_warning = mm.next_warning;
            m.next_kick = mm.next_kick;
            m.next_wave = mm.next_wave;
        }
        // Ids stay unique even if the counters were saved before the rows.
        let after = |max: Option<u64>, c: u64| c.max(max.map_or(1, |x| x + 1));
        m.next_ban = after(m.bans.keys().next_back().copied(), m.next_ban);
        m.next_appeal = after(m.appeals.keys().next_back().copied(), m.next_appeal);
        m.next_warning = after(m.warnings.back().map(|w| w.id), m.next_warning);
        m.next_kick = after(m.kicks.back().map(|k| k.id), m.next_kick);
        m.next_wave = after(m.waves.back().map(|w| w.id), m.next_wave);
        s.moderation = m;
        let mut links = LinkState::default();
        for r in c.query("SELECT token_hash, account, kind FROM account_links", &[])? {
            let hash = r[0].text().unwrap_or_default().to_string();
            let acct = r[1].int().unwrap_or(0) as u64;
            let kind = r[2].text().unwrap_or_default().to_string();
            saved.insert(format!("l/{hash}/{acct}/{kind}"), 0);
            links.tokens.entry(hash.clone()).or_default().insert(acct);
            links
                .by_account
                .entry(acct)
                .or_default()
                .insert((kind, hash));
        }
        for r in c.query("SELECT account, last_seen_ms FROM account_seen", &[])? {
            let acct = r[0].int().unwrap_or(0) as u64;
            let at = r[1].int().unwrap_or(0) as u64;
            saved.insert(format!("s/{acct}"), fp(&at.to_string()));
            links.last_seen.insert(acct, at);
        }
        s.links = Some(links);
        *self.saved.lock().unwrap_or_else(|p| p.into_inner()) = saved;
        Ok(s)
    }

    fn save(&self, s: &Snapshot, now_ms: u64) -> Result<(), StorageError> {
        let now = int(now_ms);
        let mut plan = Plan::new();
        for (p, t) in &s.trust {
            let body = enc(t)?;
            plan.row(
                format!("t/{p}"),
                &body,
                vec![(UPSERT_TRUST, vec![int(*p), text(body.clone()), now.clone()])],
            );
        }
        for (p, h) in &s.history {
            let body = enc(h)?;
            let mut stmts = vec![("DELETE FROM trust_history WHERE player = ?", vec![int(*p)])];
            for (i, v) in h.iter().enumerate() {
                stmts.push((
                    "INSERT INTO trust_history (player, seq, at_ms, action, probability, verdict) \
                     VALUES (?, ?, ?, ?, ?, ?)",
                    vec![
                        int(*p),
                        int(i as u64),
                        int(v.server_time_ms),
                        text(tag(&v.action)),
                        Val::Real(Some(v.probability)),
                        text(enc(v)?),
                    ],
                ));
            }
            plan.row(format!("h/{p}"), &body, stmts);
        }
        let m = &s.moderation;
        for b in m.bans.values() {
            let body = enc(b)?;
            plan.row(
                format!("b/{}", b.id),
                &body,
                vec![(
                    UPSERT_BAN,
                    vec![
                        int(b.id),
                        int(b.player),
                        text(tag(&b.kind)),
                        text(b.scope.clone()),
                        text(tag(&b.status)),
                        int(b.created_ms),
                        opt_int(b.expires_ms),
                        text(body.clone()),
                    ],
                )],
            );
        }
        for a in m.appeals.values() {
            let body = enc(a)?;
            plan.row(
                format!("a/{}", a.id),
                &body,
                vec![(
                    UPSERT_APPEAL,
                    vec![
                        int(a.id),
                        int(a.ban_id),
                        int(a.player),
                        text(tag(&a.status)),
                        int(a.filed_ms),
                        text(body.clone()),
                    ],
                )],
            );
        }
        for w in &m.warnings {
            let body = enc(w)?;
            let row = vec![int(w.id), int(w.player), int(w.at_ms), text(body.clone())];
            plan.row(format!("w/{}", w.id), &body, vec![(UPSERT_WARNING, row)]);
        }
        for k in &m.kicks {
            let body = enc(k)?;
            let row = vec![int(k.id), int(k.player), int(k.at_ms), text(body.clone())];
            plan.row(format!("k/{}", k.id), &body, vec![(UPSERT_KICK, row)]);
        }
        for w in &m.waves {
            let body = enc(w)?;
            let row = vec![int(w.id), int(w.executed_ms), text(body.clone())];
            plan.row(format!("v/{}", w.id), &body, vec![(UPSERT_WAVE, row)]);
        }
        let meta = enc(&ModerationMeta {
            next_wave_ms: m.next_wave_ms,
            next_ban: m.next_ban,
            next_appeal: m.next_appeal,
            next_warning: m.next_warning,
            next_kick: m.next_kick,
            next_wave: m.next_wave,
        })?;
        let mut docs: Vec<(&str, &str)> = s
            .documents
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        docs.push(("moderation", &meta));
        for (name, body) in docs {
            plan.row(
                format!("d/{name}"),
                body,
                vec![(UPSERT_DOC, vec![text(name), text(body), now.clone()])],
            );
        }
        if let Some(l) = &s.links {
            for (acct, pairs) in &l.by_account {
                for (kind, hash) in pairs {
                    plan.row(
                        format!("l/{hash}/{acct}/{kind}"),
                        "",
                        vec![(
                            INSERT_LINK,
                            vec![text(hash.clone()), int(*acct), text(kind.clone())],
                        )],
                    );
                }
            }
            for (acct, at) in &l.last_seen {
                plan.row(
                    format!("s/{acct}"),
                    &at.to_string(),
                    vec![(UPSERT_SEEN, vec![int(*acct), int(*at)])],
                );
            }
        }
        // Rows this server loaded or saved before that are gone now: players
        // cleared, links pruned. Rows of other servers are never touched.
        let saved_now = self.saved.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let mut deletes: Vec<(&'static str, Vec<Val>, String)> = Vec::new();
        for key in saved_now.keys().filter(|k| !plan.present.contains(*k)) {
            let parts: Vec<&str> = key.splitn(4, '/').collect();
            let id = || parts.get(1).and_then(|x| x.parse::<u64>().ok());
            match parts[0] {
                "t" => {
                    if let Some(p) = id() {
                        deletes.push((
                            "DELETE FROM trust WHERE player = ?",
                            vec![int(p)],
                            key.clone(),
                        ));
                    }
                }
                "h" => {
                    if let Some(p) = id() {
                        deletes.push((
                            "DELETE FROM trust_history WHERE player = ?",
                            vec![int(p)],
                            key.clone(),
                        ));
                    }
                }
                "s" if s.links.is_some() => {
                    if let Some(p) = id() {
                        deletes.push((
                            "DELETE FROM account_seen WHERE account = ?",
                            vec![int(p)],
                            key.clone(),
                        ));
                    }
                }
                "l" if s.links.is_some() && parts.len() == 4 => {
                    if let Ok(acct) = parts[2].parse::<u64>() {
                        deletes.push((
                            "DELETE FROM account_links WHERE token_hash = ? AND account = ? AND kind = ?",
                            vec![text(parts[1]), int(acct), text(parts[3])],
                            key.clone(),
                        ));
                    }
                }
                _ => {}
            }
        }
        let changed: Vec<&(String, u64, Stmts)> = plan
            .rows
            .iter()
            .filter(|(k, f, _)| saved_now.get(k) != Some(f))
            .collect();
        if changed.is_empty() && deletes.is_empty() {
            return Ok(());
        }
        self.tx(|c| {
            for (_, _, stmts) in &changed {
                for (sql, params) in stmts {
                    c.exec(sql, params)?;
                }
            }
            for (sql, params, _) in &deletes {
                c.exec(sql, params)?;
            }
            Ok(())
        })?;
        let mut saved = self.saved.lock().unwrap_or_else(|p| p.into_inner());
        for (k, f, _) in changed {
            saved.insert(k.clone(), *f);
        }
        for (_, _, k) in deletes {
            saved.remove(&k);
        }
        Ok(())
    }

    fn delete_player(&self, player: u64) -> Result<(), StorageError> {
        self.tx(|c| {
            c.exec("DELETE FROM trust WHERE player = ?", &[int(player)])?;
            c.exec("DELETE FROM trust_history WHERE player = ?", &[int(player)])?;
            Ok(())
        })?;
        let mut saved = self.saved.lock().unwrap_or_else(|p| p.into_inner());
        saved.remove(&format!("t/{player}"));
        saved.remove(&format!("h/{player}"));
        Ok(())
    }

    fn append_audit(&self, e: &AuditEntry) -> Result<(), StorageError> {
        self.conn().exec(
            "INSERT INTO audit_log (at_ms, actor, action, target, detail) VALUES (?, ?, ?, ?, ?)",
            &[
                int(e.at_ms),
                text(e.actor.clone()),
                text(e.action.clone()),
                text(e.target.clone()),
                text(e.detail.clone()),
            ],
        )?;
        Ok(())
    }

    fn recent_audit(&self, limit: usize) -> Result<Option<Vec<AuditEntry>>, StorageError> {
        let rows = self.conn().query(
            "SELECT at_ms, actor, action, target, detail FROM audit_log ORDER BY id DESC LIMIT ?",
            &[int(limit as u64)],
        )?;
        Ok(Some(
            rows.into_iter()
                .map(|r| AuditEntry {
                    at_ms: r[0].int().unwrap_or(0) as u64,
                    actor: r[1].text().unwrap_or_default().into(),
                    action: r[2].text().unwrap_or_default().into(),
                    target: r[3].text().unwrap_or_default().into(),
                    detail: r[4].text().unwrap_or_default().into(),
                })
                .collect(),
        ))
    }

    fn sync_keys(&self, config: &[KeyRecord], now_ms: u64) -> Result<Vec<KeyRecord>, StorageError> {
        self.tx(|c| {
            c.exec("DELETE FROM api_keys WHERE source = ?", &[text(SOURCE_CONFIG)])?;
            for k in config {
                let hash = crate::hex::encode(&k.key_sha256);
                c.exec(
                    "DELETE FROM api_keys WHERE key_sha256 = ? OR name = ?",
                    &[text(hash.clone()), text(k.name.clone())],
                )?;
                c.exec(
                    "INSERT INTO api_keys (name, key_sha256, roles, juror, rate_per_sec, rate_burst, source, updated_ms) \
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                    &[
                        text(k.name.clone()),
                        text(hash),
                        text(k.roles.join(",")),
                        opt_int(k.juror),
                        Val::Real(k.rate_per_sec),
                        Val::Real(k.rate_burst),
                        text(SOURCE_CONFIG),
                        int(now_ms),
                    ],
                )?;
            }
            let rows = c.query(
                "SELECT name, key_sha256, roles, juror, rate_per_sec, rate_burst, source FROM api_keys ORDER BY name",
                &[],
            )?;
            let mut out = Vec::new();
            for r in rows {
                let Some(raw) = crate::hex::decode(r[1].text().unwrap_or_default()) else {
                    continue;
                };
                let Ok(key_sha256) = <[u8; 32]>::try_from(raw) else {
                    continue;
                };
                out.push(KeyRecord {
                    name: r[0].text().unwrap_or_default().into(),
                    key_sha256,
                    roles: r[2]
                        .text()
                        .unwrap_or_default()
                        .split(',')
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(String::from)
                        .collect(),
                    juror: r[3].int().map(|x| x as u64),
                    rate_per_sec: r[4].real(),
                    rate_burst: r[5].real(),
                    source: r[6].text().unwrap_or_default().into(),
                });
            }
            Ok(out)
        })
    }

    fn sync_webhooks(
        &self,
        config: &[WebhookConfig],
        now_ms: u64,
    ) -> Result<Vec<WebhookConfig>, StorageError> {
        self.tx(|c| {
            c.exec("DELETE FROM webhooks WHERE source = ?", &[text(SOURCE_CONFIG)])?;
            for w in config {
                let name = w.name.clone().unwrap_or_else(|| w.url.clone());
                c.exec("DELETE FROM webhooks WHERE name = ?", &[text(name.clone())])?;
                c.exec(
                    "INSERT INTO webhooks (name, url, record, source, updated_ms) VALUES (?, ?, ?, ?, ?)",
                    &[text(name), text(w.url.clone()), text(enc(w)?), text(SOURCE_CONFIG), int(now_ms)],
                )?;
            }
            let mut out = Vec::new();
            for r in c.query("SELECT record FROM webhooks ORDER BY name", &[])? {
                out.push(dec("webhooks", r[0].text())?);
            }
            Ok(out)
        })
    }

    fn sync_rules(
        &self,
        config: &BTreeMap<String, f64>,
        now_ms: u64,
    ) -> Result<BTreeMap<String, f64>, StorageError> {
        self.tx(|c| {
            c.exec("DELETE FROM rules WHERE source = ?", &[text(SOURCE_CONFIG)])?;
            for (rule, llr) in config {
                // Weights managed in the database win over the file.
                c.exec(
                    "INSERT INTO rules (rule, llr, source, updated_ms) VALUES (?, ?, ?, ?) \
                     ON CONFLICT (rule) DO NOTHING",
                    &[
                        text(rule.clone()),
                        Val::Real(Some(*llr)),
                        text(SOURCE_CONFIG),
                        int(now_ms),
                    ],
                )?;
            }
            let mut out = BTreeMap::new();
            for r in c.query("SELECT rule, llr FROM rules", &[])? {
                if let (Some(rule), Some(llr)) = (r[0].text(), r[1].real()) {
                    out.insert(rule.to_string(), llr);
                }
            }
            Ok(out)
        })
    }
}
