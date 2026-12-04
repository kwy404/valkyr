//! TOML configuration of the service.
//!
//! Every section is optional except `[[keys]]` (a server without keys can
//! only answer `/v1/health`, `/metrics` and `/review`). See
//! `docs/config.example.toml` or run `valkyr init` for a commented example.

use crate::auth::Role;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};
use valkyr_client::{Hex32, VerifierConfig};
use valkyr_core::review::ReviewConfig;
use valkyr_core::Action;

/// Full service configuration.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    /// Listener, limits, persistence.
    #[serde(default)]
    pub server: ServerSection,
    /// API keys.
    #[serde(default)]
    pub keys: Vec<KeyConfig>,
    /// Webhook receivers.
    #[serde(default)]
    pub webhooks: Vec<WebhookConfig>,
    /// Detection engine configuration (same fields as
    /// [`valkyr_core::Config`]; missing fields take their defaults).
    #[serde(default)]
    pub engine: valkyr_core::Config,
    /// Review jury settings.
    #[serde(default)]
    pub review: ReviewSection,
    /// Client heartbeat verification policy.
    #[serde(default)]
    pub client: ClientSection,
    /// Bans, ban waves and appeals.
    #[serde(default)]
    pub bans: BansSection,
    /// Account and device linking for ban evasion (opt in).
    #[serde(default)]
    pub links: LinksSection,
    /// Signed client tier signals from valkyr-guard agents.
    #[serde(default)]
    pub guard: GuardSection,
    /// Server-Sent Events stream for dashboards.
    #[serde(default)]
    pub stream: StreamSection,
    /// `[storage]`.
    #[serde(default)]
    pub storage: StorageSection,
}

/// `[server]` section.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerSection {
    /// Listen address.
    pub bind: String,
    /// HTTP worker threads.
    pub workers: usize,
    /// Largest accepted request body in bytes.
    pub max_body_bytes: usize,
    /// Largest number of events in one telemetry batch.
    pub max_events_per_batch: usize,
    /// Largest number of live matches.
    pub max_matches: usize,
    /// Matches without traffic for this long are dropped (trust stays).
    pub match_idle_secs: u64,
    /// Largest number of live client sessions.
    pub max_sessions: usize,
    /// Sessions without a heartbeat for this long are dropped.
    pub session_idle_secs: u64,
    /// Verdicts kept per player.
    pub verdict_history: usize,
    /// Entries kept in the enforcement action queue.
    pub action_queue: usize,
    /// Lowest action that is put on the polling queue.
    pub min_poll_action: Action,
    /// The same action for the same player is queued again only after
    /// this many milliseconds (a stronger action is queued at once).
    pub action_cooldown_ms: u64,
    /// Directory for the trust ledger, population baselines and review
    /// board. No persistence when unset.
    pub state_dir: Option<PathBuf>,
    /// Seconds between periodic state saves.
    pub save_interval_secs: u64,
    /// Append only audit log (JSON lines). Defaults to
    /// `<state_dir>/audit.jsonl` when `state_dir` is set.
    pub audit_log: Option<PathBuf>,
    /// Audit entries kept in memory for `/v1/audit`.
    pub audit_tail: usize,
    /// When set, `/metrics` requires `Authorization: Bearer <token>`.
    pub metrics_token: Option<String>,
    /// Requests per second each API key may make on average (token
    /// bucket refill rate). 0 disables rate limiting.
    pub rate_per_sec: f64,
    /// Token bucket size: the burst a key may send at once.
    pub rate_burst: f64,
    /// How long a response is kept for replay under its `Idempotency-Key`.
    pub idempotency_ttl_secs: u64,
    /// Idempotency entries kept at most (oldest are dropped first).
    pub idempotency_max: usize,
}

impl Default for ServerSection {
    fn default() -> Self {
        ServerSection {
            bind: "127.0.0.1:7420".into(),
            workers: 4,
            max_body_bytes: 4 * 1024 * 1024,
            max_events_per_batch: 5000,
            max_matches: 1000,
            match_idle_secs: 3600,
            max_sessions: 10_000,
            session_idle_secs: 600,
            verdict_history: 100,
            action_queue: 10_000,
            min_poll_action: Action::Kick,
            action_cooldown_ms: 60_000,
            state_dir: None,
            save_interval_secs: 60,
            audit_log: None,
            audit_tail: 1000,
            metrics_token: None,
            rate_per_sec: 1000.0,
            rate_burst: 2000.0,
            idempotency_ttl_secs: 86_400,
            idempotency_max: 100_000,
        }
    }
}

/// One `[[keys]]` entry.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyConfig {
    /// Name shown in the audit log (never the key itself).
    pub name: String,
    /// The secret bearer key. At least 16 characters.
    pub key: String,
    /// Single role (shorthand for `roles = [role]`).
    #[serde(default)]
    pub role: Option<Role>,
    /// Roles granted to the key.
    #[serde(default)]
    pub roles: Vec<Role>,
    /// Juror id bound to a `review` key. A bound key can only act as that
    /// juror.
    #[serde(default)]
    pub juror: Option<u64>,
    /// Rate limit of this key (overrides `server.rate_per_sec`).
    #[serde(default)]
    pub rate_per_sec: Option<f64>,
    /// Burst of this key (overrides `server.rate_burst`).
    #[serde(default)]
    pub rate_burst: Option<f64>,
}

impl KeyConfig {
    /// `role` and `roles` merged.
    pub fn all_roles(&self) -> Vec<Role> {
        let mut r = self.roles.clone();
        if let Some(x) = self.role {
            if !r.contains(&x) {
                r.push(x);
            }
        }
        r
    }
}

/// Body format of a webhook.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebhookFormat {
    /// The valkyr envelope `{"id","type","created_ms","data"}`.
    #[default]
    Json,
    /// A chat friendly `{"content","embeds"}` body accepted by Discord
    /// compatible webhooks (deliver through an HTTPS relay).
    Discord,
}

/// One `[[webhooks]]` entry.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebhookConfig {
    /// Name used in logs and metrics.
    #[serde(default)]
    pub name: Option<String>,
    /// Receiver URL. Only `http://` is delivered natively; put an HTTPS
    /// relay or reverse proxy in front of `https://` receivers.
    pub url: String,
    /// Shared secret for the `Valkyr-Signature` header.
    pub secret: String,
    /// Event types: `verdict`, `action`, `review.closed`.
    #[serde(default = "default_events")]
    pub events: Vec<String>,
    /// Lowest action that triggers `verdict` and `action` events.
    #[serde(default = "default_min_action")]
    pub min_action: Action,
    /// Body format.
    #[serde(default)]
    pub format: WebhookFormat,
    /// Delivery attempts before giving up.
    #[serde(default = "default_attempts")]
    pub max_attempts: u32,
    /// First retry delay; doubles after each failure.
    #[serde(default = "default_retry_base")]
    pub retry_base_ms: u64,
    /// Connect, write and read timeout per attempt.
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
}

fn default_events() -> Vec<String> {
    crate::webhook::EVENT_TYPES
        .iter()
        .map(|s| s.to_string())
        .collect()
}
fn default_min_action() -> Action {
    Action::Review
}
fn default_attempts() -> u32 {
    6
}
fn default_retry_base() -> u64 {
    1000
}
fn default_timeout() -> u64 {
    5000
}

/// `[review]` section, mapped to [`ReviewConfig`].
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReviewSection {
    /// Target jury size.
    pub jurors_per_case: usize,
    /// Votes needed before a case can close.
    pub min_votes: usize,
    /// Share of decisive weight needed for a verdict.
    pub supermajority: f64,
    /// Accuracy floor once past the grace period.
    pub min_juror_accuracy: f64,
    /// Reviewed cases before the accuracy floor applies.
    pub accuracy_grace: u32,
    /// Open unvoted cases a juror can hold.
    pub max_open_cases_per_juror: usize,
    /// Seed of the deterministic jury draw.
    pub seed: u64,
    /// Shared cases before a juror pair appears in the collusion report.
    pub collusion_min_shared: u32,
}

impl Default for ReviewSection {
    fn default() -> Self {
        let d = ReviewConfig::default();
        ReviewSection {
            jurors_per_case: d.jurors_per_case,
            min_votes: d.min_votes,
            supermajority: d.supermajority,
            min_juror_accuracy: d.min_juror_accuracy,
            accuracy_grace: d.accuracy_grace,
            max_open_cases_per_juror: d.max_open_cases_per_juror,
            seed: 0x7a1c_e5ee_d000_0001,
            collusion_min_shared: 3,
        }
    }
}

impl ReviewSection {
    /// The board configuration.
    pub fn board_config(&self) -> ReviewConfig {
        ReviewConfig {
            jurors_per_case: self.jurors_per_case,
            min_votes: self.min_votes,
            supermajority: self.supermajority,
            min_juror_accuracy: self.min_juror_accuracy,
            accuracy_grace: self.accuracy_grace,
            max_open_cases_per_juror: self.max_open_cases_per_juror,
        }
    }
}

/// `[client]` section, mapped to [`VerifierConfig`].
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClientSection {
    /// Allowed build hashes (hex). Empty accepts any build.
    pub allowed_builds: Vec<Hex32>,
    /// Expected manifest root (hex).
    pub expected_manifest_root: Option<Hex32>,
    /// Maximum time between two heartbeats.
    pub max_gap_ms: u64,
    /// Required key rotation period in heartbeats (0: none).
    pub rotate_after: u64,
    /// Allowed wall against monotonic clock drift between heartbeats.
    pub clock_tolerance_ms: u64,
    /// Server time span before the clock speed ratio is judged.
    pub speed_window_ms: u64,
    /// Allowed speed ratio deviation, parts per million.
    pub speed_tolerance_ppm: u64,
    /// Outstanding nonces per session.
    pub max_outstanding_nonces: usize,
    /// Maximum nonce age.
    pub nonce_ttl_ms: u64,
}

impl Default for ClientSection {
    fn default() -> Self {
        let d = VerifierConfig::default();
        ClientSection {
            allowed_builds: d.allowed_builds,
            expected_manifest_root: d.expected_manifest_root,
            max_gap_ms: d.max_gap_ms,
            rotate_after: d.rotate_after,
            clock_tolerance_ms: d.clock_tolerance_ms,
            speed_window_ms: d.speed_window_ms,
            speed_tolerance_ppm: d.speed_tolerance_ppm,
            max_outstanding_nonces: d.max_outstanding_nonces,
            nonce_ttl_ms: d.nonce_ttl_ms,
        }
    }
}

impl ClientSection {
    /// The verifier configuration.
    pub fn verifier_config(&self) -> VerifierConfig {
        VerifierConfig {
            allowed_builds: self.allowed_builds.clone(),
            expected_manifest_root: self.expected_manifest_root,
            max_gap_ms: self.max_gap_ms,
            rotate_after: self.rotate_after,
            clock_tolerance_ms: self.clock_tolerance_ms,
            speed_window_ms: self.speed_window_ms,
            speed_tolerance_ppm: self.speed_tolerance_ppm,
            max_outstanding_nonces: self.max_outstanding_nonces,
            nonce_ttl_ms: self.nonce_ttl_ms,
        }
    }
}

/// Strongest ban the trust policy may create on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoBan {
    /// Policy decisions never create bans (they still reach webhooks and
    /// the action queue).
    Off,
    /// At most a shadow ban (matchmaking with other suspects).
    Shadow,
    /// At most a temporary ban (the default).
    #[default]
    Temporary,
    /// Permanent bans allowed without a human. Not recommended.
    Permanent,
}

/// How queued bans are released.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveMode {
    /// No waves: every ban takes effect at once.
    #[default]
    Off,
    /// Queued bans take effect together every `wave_interval_secs` plus a
    /// random jitter of up to `wave_jitter_secs`.
    Interval,
    /// Each queued ban takes effect `wave_delay_secs` (plus jitter) after
    /// it was created.
    Delay,
}

/// `[bans]` section.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BansSection {
    /// Strongest ban the trust policy may create automatically. A policy
    /// `ban` decision is downgraded to this level.
    pub auto: AutoBan,
    /// Also shadow ban players the policy puts in the shadow queue.
    pub auto_shadow: bool,
    /// Scope of automatic bans.
    pub auto_scope: String,
    /// Length of automatic temporary bans. 0 uses the engine policy's
    /// `restrict_minutes`.
    pub auto_duration_secs: u64,
    /// Ban wave mode. Automatic bans always go through the wave when it
    /// is on; manual bans only with `"wave": true`.
    pub wave_mode: WaveMode,
    /// Interval mode: time between waves.
    pub wave_interval_secs: u64,
    /// Random extra delay added to each wave or delayed ban.
    pub wave_jitter_secs: u64,
    /// Delay mode: time between a ban being queued and taking effect.
    pub wave_delay_secs: u64,
    /// Open a review jury case for every appeal (needs jurors).
    pub appeal_jury: bool,
    /// Longest accepted appeal statement in characters.
    pub max_statement_chars: usize,
}

impl Default for BansSection {
    fn default() -> Self {
        BansSection {
            auto: AutoBan::Temporary,
            auto_shadow: false,
            auto_scope: "global".into(),
            auto_duration_secs: 0,
            wave_mode: WaveMode::Off,
            wave_interval_secs: 6 * 3600,
            wave_jitter_secs: 3600,
            wave_delay_secs: 24 * 3600,
            appeal_jury: false,
            max_statement_chars: 4000,
        }
    }
}

/// `[links]` section: account and device linking for ban evasion.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LinksSection {
    /// Opt in. Off by default; nothing is stored while off.
    pub enabled: bool,
    /// Secret salt (64 hex characters) mixed into every stored hash. Keep
    /// it private and never reuse it across deployments.
    pub salt: Option<Hex32>,
    /// Accounts not seen for this many days are forgotten.
    pub retention_days: u64,
    /// Identifier kinds the game may submit (empty accepts any kind).
    pub kinds: Vec<String>,
    /// Record an `account.ban_evasion` hint in the trust ledger when a
    /// player linked to a banned account asks for its standing.
    pub evasion_flag: bool,
}

impl Default for LinksSection {
    fn default() -> Self {
        LinksSection {
            enabled: false,
            salt: None,
            retention_days: 180,
            kinds: Vec::new(),
            evasion_flag: true,
        }
    }
}

/// One pinned valkyr-guard signing key.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardKey {
    /// Key id sent in every envelope (`key_id`).
    pub id: String,
    /// Ed25519 public key, 64 hex characters.
    pub public_key: Hex32,
}

/// `[guard]` section: signed tier signals from valkyr-guard agents.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GuardSection {
    /// Accept `POST /v1/guard/signals`.
    pub enabled: bool,
    /// Pinned signing keys.
    pub keys: Vec<GuardKey>,
    /// Envelopes whose `sent_ms` is further than this from the server
    /// clock are rejected.
    pub max_skew_secs: u64,
    /// Signal types that may lead to enforcement on their own. Every other
    /// signal is a hint: a verdict made of client evidence only is capped
    /// at `review`.
    pub strong: Vec<String>,
    /// Severity (0..1) per signal type, overriding the defaults.
    pub weights: std::collections::BTreeMap<String, f64>,
    /// Signals accepted in one envelope.
    pub max_signals: usize,
}

impl Default for GuardSection {
    fn default() -> Self {
        GuardSection {
            enabled: false,
            keys: Vec::new(),
            max_skew_secs: 300,
            strong: Vec::new(),
            weights: std::collections::BTreeMap::new(),
            max_signals: 64,
        }
    }
}

/// `[stream]` section: `GET /v1/stream` (Server-Sent Events).
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StreamSection {
    /// Concurrent streams (one thread each).
    pub max_clients: usize,
    /// Events buffered per stream; a slow client loses the oldest
    /// overflow and gets a `stream.dropped` event.
    pub buffer: usize,
    /// Seconds between keepalive comments.
    pub heartbeat_secs: u64,
}

impl Default for StreamSection {
    fn default() -> Self {
        StreamSection {
            max_clients: 16,
            buffer: 256,
            heartbeat_secs: 15,
        }
    }
}

/// Storage backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackend {
    /// One SQLite file in `state_dir` (in memory without a `state_dir`).
    #[default]
    Sqlite,
    /// A PostgreSQL database, for production and for several servers.
    Postgres,
    /// JSON files in `state_dir`, as written by earlier versions.
    Files,
}

impl StorageBackend {
    /// Name as written in the configuration.
    pub fn as_str(self) -> &'static str {
        match self {
            StorageBackend::Sqlite => "sqlite",
            StorageBackend::Postgres => "postgres",
            StorageBackend::Files => "files",
        }
    }
}

/// Environment variable holding the database URL.
pub const DATABASE_URL_ENV: &str = "VALKYR_DATABASE_URL";

/// `[storage]` section.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageSection {
    /// sqlite (default), postgres or files.
    pub backend: StorageBackend,
    /// Database URL. `VALKYR_DATABASE_URL` takes precedence when it names
    /// the same kind of database; keep passwords in the environment.
    /// sqlite: a path or `sqlite://path` (default `<state_dir>/valkyr.db`);
    /// postgres: `postgres://user:password@host:5432/db`.
    pub url: Option<String>,
    /// PostgreSQL schema to use (created when missing). Default: the
    /// connection's search path, normally `public`.
    pub schema: Option<String>,
}

impl StorageSection {
    /// The URL to use: the environment variable when it matches the
    /// backend, else `url`.
    pub fn resolved_url(&self) -> Option<String> {
        let env = std::env::var(DATABASE_URL_ENV)
            .ok()
            .filter(|u| !u.trim().is_empty() && self.url_matches(u));
        env.or_else(|| self.url.clone())
    }

    fn url_matches(&self, u: &str) -> bool {
        let pg = u.starts_with("postgres://") || u.starts_with("postgresql://");
        match self.backend {
            StorageBackend::Postgres => pg,
            StorageBackend::Sqlite => !pg,
            StorageBackend::Files => false,
        }
    }
}

/// Invalid configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid configuration: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

impl ServerConfig {
    /// Parses and validates a TOML document.
    ///
    /// # Errors
    /// Syntax errors, unknown fields and failed validation.
    pub fn from_toml(s: &str) -> Result<ServerConfig, ConfigError> {
        let c: ServerConfig = toml::from_str(s).map_err(|e| ConfigError(e.to_string()))?;
        c.validate()?;
        Ok(c)
    }

    /// Reads, parses and validates a TOML file.
    ///
    /// # Errors
    /// I/O errors and everything [`ServerConfig::from_toml`] rejects.
    pub fn load(path: &Path) -> Result<ServerConfig, ConfigError> {
        let s = std::fs::read_to_string(path)
            .map_err(|e| ConfigError(format!("cannot read {}: {e}", path.display())))?;
        Self::from_toml(&s)
    }

    /// Audit log path after applying the `state_dir` default.
    pub fn audit_path(&self) -> Option<PathBuf> {
        self.server.audit_log.clone().or_else(|| {
            self.server
                .state_dir
                .as_ref()
                .map(|d| d.join("audit.jsonl"))
        })
    }

    /// Checks limits, keys and webhooks.
    ///
    /// # Errors
    /// The first problem found.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let s = &self.server;
        let err = |m: String| Err(ConfigError(m));
        if !(1..=64).contains(&s.workers) {
            return err("server.workers must be between 1 and 64".into());
        }
        if s.max_body_bytes < 1024 {
            return err("server.max_body_bytes must be at least 1024".into());
        }
        if s.max_events_per_batch == 0 || s.max_matches == 0 || s.max_sessions == 0 {
            return err("server limits must be positive".into());
        }
        if s.verdict_history == 0 || s.action_queue == 0 {
            return err("server.verdict_history and server.action_queue must be positive".into());
        }
        if s.save_interval_secs == 0 {
            return err("server.save_interval_secs must be positive".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for k in &self.keys {
            if k.name.trim().is_empty() {
                return err("every key needs a name".into());
            }
            if k.key.len() < 16 {
                return err(format!("key '{}' is shorter than 16 characters", k.name));
            }
            if k.key.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return err(format!("key '{}' contains whitespace", k.name));
            }
            if !seen.insert(k.key.as_str()) {
                return err(format!("key '{}' is declared twice", k.name));
            }
            if k.all_roles().is_empty() {
                return err(format!("key '{}' has no role", k.name));
            }
            if k.key.starts_with("REPLACE") {
                return err(format!(
                    "key '{}' still holds the placeholder value; run `valkyr init`",
                    k.name
                ));
            }
        }
        for (i, w) in self.webhooks.iter().enumerate() {
            let name = w.name.clone().unwrap_or_else(|| format!("#{i}"));
            if w.url.starts_with("https://") {
                return err(format!(
                    "webhook {name}: https URLs are not delivered natively; point it at a \
                     local HTTPS relay or reverse proxy on an http:// address"
                ));
            }
            if let Err(e) = crate::http_client::parse_http_url(&w.url) {
                return err(format!("webhook {name}: {e}"));
            }
            if w.secret.len() < 16 {
                return err(format!(
                    "webhook {name}: secret is shorter than 16 characters"
                ));
            }
            if w.events.is_empty() {
                return err(format!("webhook {name}: events is empty"));
            }
            for e in &w.events {
                if !crate::webhook::EVENT_TYPES.contains(&e.as_str()) {
                    return err(format!("webhook {name}: unknown event type '{e}'"));
                }
            }
            if w.max_attempts == 0 || w.max_attempts > 20 {
                return err(format!("webhook {name}: max_attempts must be 1..=20"));
            }
            if w.timeout_ms == 0 {
                return err(format!("webhook {name}: timeout_ms must be positive"));
            }
        }
        if let Some(t) = &s.metrics_token {
            if t.len() < 16 {
                return err("server.metrics_token is shorter than 16 characters".into());
            }
        }
        let rate_ok = |r: f64| r.is_finite() && r >= 0.0;
        if !rate_ok(s.rate_per_sec) || !rate_ok(s.rate_burst) {
            return err("server.rate_per_sec and server.rate_burst must be >= 0".into());
        }
        for k in &self.keys {
            if !k.rate_per_sec.map_or(true, rate_ok) || !k.rate_burst.map_or(true, rate_ok) {
                return err(format!("key '{}': rate limits must be >= 0", k.name));
            }
        }
        if s.idempotency_max == 0 {
            return err("server.idempotency_max must be positive".into());
        }
        let b = &self.bans;
        if !crate::moderation::valid_scope(&b.auto_scope) {
            return err(format!(
                "bans.auto_scope '{}' is not global, game:<id>, server:<id> or league:<id>",
                b.auto_scope
            ));
        }
        if b.wave_mode == WaveMode::Interval && b.wave_interval_secs == 0 {
            return err("bans.wave_interval_secs must be positive".into());
        }
        if b.max_statement_chars == 0 {
            return err("bans.max_statement_chars must be positive".into());
        }
        if self.links.enabled && self.links.salt.is_none() {
            return err(
                "links.enabled needs links.salt (64 random hex characters, keep it secret)".into(),
            );
        }
        if self.links.retention_days == 0 {
            return err("links.retention_days must be positive".into());
        }
        let g = &self.guard;
        if g.enabled && g.keys.is_empty() {
            return err("guard.enabled needs at least one [[guard.keys]] entry".into());
        }
        for k in &g.keys {
            if k.id.trim().is_empty() {
                return err("every guard key needs an id".into());
            }
            if ed25519_dalek::VerifyingKey::from_bytes(&k.public_key.0).is_err() {
                return err(format!("guard key '{}' is not a valid Ed25519 key", k.id));
            }
        }
        for t in g.strong.iter().chain(g.weights.keys()) {
            if crate::guard::signal_type(t).is_none() {
                return err(format!("guard: unknown signal type '{t}'"));
            }
        }
        if g.weights.values().any(|w| !(0.0..=1.0).contains(w)) {
            return err("guard.weights must be between 0 and 1".into());
        }
        if g.max_signals == 0 {
            return err("guard.max_signals must be positive".into());
        }
        let st = &self.stream;
        if st.max_clients > 1024 || st.buffer == 0 || st.heartbeat_secs == 0 {
            return err(
                "stream.max_clients must be at most 1024, buffer and heartbeat_secs positive"
                    .into(),
            );
        }
        if let Some(s) = &self.storage.schema {
            let ok = !s.is_empty()
                && s.len() <= 63
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                && !s.as_bytes()[0].is_ascii_digit();
            if !ok {
                return err("storage.schema must be 1 to 63 of a-z, 0-9 and _".into());
            }
        }
        if self.storage.backend == StorageBackend::Files && self.storage.url.is_some() {
            return err("storage.url is not used by the files backend".into());
        }
        Ok(())
    }
}

/// Keys and secret placed into a generated configuration.
#[derive(Clone, Debug)]
pub struct ExampleKeys {
    /// Key with the `ingest` role.
    pub ingest: String,
    /// Key with the `read` role.
    pub read: String,
    /// Key with the `review` role (juror 1).
    pub review: String,
    /// Key with the `moderator` role.
    pub moderator: String,
    /// Key with the `admin` role.
    pub admin: String,
    /// Webhook secret.
    pub webhook_secret: String,
}

impl ExampleKeys {
    /// Fresh random keys from the operating system generator.
    ///
    /// # Errors
    /// When the random generator is unavailable.
    pub fn random() -> Result<ExampleKeys, getrandom::Error> {
        let k = || crate::hex::random_hex(24).map(|h| format!("vk_{h}"));
        Ok(ExampleKeys {
            ingest: k()?,
            read: k()?,
            review: k()?,
            moderator: k()?,
            admin: k()?,
            webhook_secret: crate::hex::random_hex(32)?,
        })
    }

    /// Placeholders used by `docs/config.example.toml`.
    pub fn placeholders() -> ExampleKeys {
        ExampleKeys {
            ingest: "REPLACE_WITH_A_RANDOM_INGEST_KEY".into(),
            read: "REPLACE_WITH_A_RANDOM_READ_KEY".into(),
            review: "REPLACE_WITH_A_RANDOM_REVIEW_KEY".into(),
            moderator: "REPLACE_WITH_A_RANDOM_MODERATOR_KEY".into(),
            admin: "REPLACE_WITH_A_RANDOM_ADMIN_KEY".into(),
            webhook_secret: "REPLACE_WITH_A_RANDOM_WEBHOOK_SECRET".into(),
        }
    }
}

/// The commented example configuration written by `valkyr init`.
pub fn example_config(k: &ExampleKeys) -> String {
    EXAMPLE_TEMPLATE
        .replace("@INGEST@", &k.ingest)
        .replace("@READ@", &k.read)
        .replace("@REVIEW@", &k.review)
        .replace("@MODERATOR@", &k.moderator)
        .replace("@ADMIN@", &k.admin)
        .replace("@WEBHOOK_SECRET@", &k.webhook_secret)
}

const EXAMPLE_TEMPLATE: &str = r#"# valkyr-server configuration.
#
# Values below are the defaults, except the keys, state_dir and the engine
# policy comments. Keep this file private: it holds the API keys. Regenerate keys with `valkyr init --force`.

[server]
# Address to listen on. Keep it on localhost or a private network and put a
# TLS reverse proxy in front of it for anything that crosses the internet.
bind = "127.0.0.1:7420"
# HTTP worker threads.
workers = 4
# Largest request body in bytes, and largest telemetry batch.
max_body_bytes = 4194304
max_events_per_batch = 5000
# Live matches, and how long an idle match is kept (trust always persists).
max_matches = 1000
match_idle_secs = 3600
# Live client heartbeat sessions, and how long an idle session is kept.
max_sessions = 10000
session_idle_secs = 600
# Verdicts kept per player for GET /v1/players/{player}/verdicts.
verdict_history = 100
# Enforcement queue for game servers that poll GET /v1/actions.
action_queue = 10000
min_poll_action = "kick"
# The same action for the same player is queued again only after this long.
action_cooldown_ms = 60000
# Where the trust ledger, population baselines and review board are saved
# (periodically and on shutdown) by the sqlite and files storage backends.
# Without it the sqlite backend keeps everything in memory.
state_dir = "valkyr-state"
save_interval_secs = 60
# Append only audit log (JSON lines). Defaults to <state_dir>/audit.jsonl.
# audit_log = "valkyr-state/audit.jsonl"
audit_tail = 1000
# Uncomment to require `Authorization: Bearer <token>` on /metrics.
# metrics_token = "a-long-random-token"
# Rate limit per API key (token bucket): average requests per second and
# burst. Over the limit the server answers 429 with Retry-After. 0 disables.
# A key may override both with rate_per_sec and rate_burst.
rate_per_sec = 1000.0
rate_burst = 2000.0
# POST requests with an Idempotency-Key header are answered once and the
# stored response is replayed for this long.
idempotency_ttl_secs = 86400
idempotency_max = 100000

# API keys. Roles: ingest (telemetry, sessions, action polling, guard signals,
# player standing), read (trust, verdicts, evidence, live stream), review
# (jury: list cases, read evidence, vote), moderator (bans, warnings, kicks,
# appeals, account links), admin (everything, including ban waves, jurors and
# closing cases).
[[keys]]
name = "game-server"
key = "@INGEST@"
roles = ["ingest"]

[[keys]]
name = "dashboard"
key = "@READ@"
roles = ["read"]

[[keys]]
name = "juror-1"
key = "@REVIEW@"
roles = ["review"]
# A bound juror key can only vote as this juror id.
juror = 1

[[keys]]
name = "moderation"
key = "@MODERATOR@"
roles = ["moderator", "read"]

[[keys]]
name = "operator"
key = "@ADMIN@"
roles = ["admin"]

# Webhooks. Every request is signed:
#   Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
# Only http:// URLs are delivered natively. For https receivers (for example a
# chat webhook) run a small local relay or reverse proxy and point url at it.
# Uncomment to enable:
# [[webhooks]]
# name = "moderation"
# url = "http://127.0.0.1:9000/valkyr"
# secret = "@WEBHOOK_SECRET@"
# Event types: verdict, action, review.closed, kick, warning, ban.created,
# ban.activated, ban.updated, ban.revoked, ban.expired, wave.executed,
# appeal.filed, appeal.decided, guard.signal. Default: all of them.
# events = ["verdict", "action", "review.closed", "ban.created", "ban.activated"]
# min_action = "review"
# format = "json"        # or "discord"
# max_attempts = 6
# retry_base_ms = 1000   # 1 s, 2 s, 4 s, ...
# timeout_ms = 5000

# Detection engine. Any field of valkyr_core::Config can be set here; missing
# fields keep their defaults. Permanent bans stay off unless you set ban.
[engine]
flag_cooldown_ms = 2000

[engine.trust.policy]
log = 0.1
review = 0.6
shadow_queue = 0.85
kick = 0.97
restrict = 0.995
restrict_minutes = 1440
# ban = 0.999
min_rules_for_enforcement = 2

# Community review jury.
[review]
jurors_per_case = 7
min_votes = 5
supermajority = 0.7
min_juror_accuracy = 0.55
accuracy_grace = 10
max_open_cases_per_juror = 3
collusion_min_shared = 3

# Client heartbeat verification (valkyr-client sessions).
[client]
# Hex SHA-256 of the game builds you ship. Empty accepts any build (development).
allowed_builds = []
max_gap_ms = 30000
rotate_after = 0
clock_tolerance_ms = 2000
speed_window_ms = 30000
speed_tolerance_ppm = 100000
max_outstanding_nonces = 4
nonce_ttl_ms = 60000

# Bans. Automatic decisions of the trust policy create at most a temporary
# ban unless you raise `auto`; permanent bans should come from a moderator.
[bans]
auto = "temporary"         # off, shadow, temporary or permanent
auto_shadow = false        # also shadow ban players put in the shadow queue
auto_scope = "global"      # global, game:<id>, server:<id> or league:<id>
auto_duration_secs = 0     # 0 uses engine.trust.policy.restrict_minutes
# Ban waves hide when a detection fired: queued bans take effect together.
wave_mode = "off"          # off, interval or delay
wave_interval_secs = 21600 # interval mode: every 6 hours
wave_jitter_secs = 3600    # both modes: plus up to 1 hour of random delay
wave_delay_secs = 86400    # delay mode: one day after the ban was queued
# Open a review jury case for every appeal.
appeal_jury = false
max_statement_chars = 4000

# Account and device linking for ban evasion. Off by default. Only salted
# hashes of identifiers the game already tokenized are stored, and accounts
# not seen for retention_days are forgotten.
[links]
enabled = false
# salt = "64 random hex characters, keep them secret"
retention_days = 180
kinds = []                 # for example ["device", "payment"]; empty accepts any
evasion_flag = true

# Signed tier signals from valkyr-guard agents (POST /v1/guard/signals).
# Signals are hints: a verdict made of client evidence only stays at review,
# unless the signal type is listed in strong.
[guard]
enabled = false
max_skew_secs = 300
strong = []
max_signals = 64
# [guard.weights]
# injected_code = 0.6
# [[guard.keys]]
# id = "studio-2026"
# public_key = "64 hex characters of the Ed25519 public key"

# Live push for dashboards: GET /v1/stream (Server-Sent Events).
[stream]
max_clients = 16
buffer = 256
heartbeat_secs = 15

# Where state lives: bans, appeals, trust and verdict history, the audit
# log, API keys, webhooks, rule weights and linked accounts.
#   sqlite   one file, <state_dir>/valkyr.db (zero config)
#   postgres a shared database for production and networks of servers;
#            the URL comes from VALKYR_DATABASE_URL (or url below), for
#            example postgres://valkyr:password@db:5432/valkyr
#   files    the JSON files of earlier versions in state_dir
# Migrations are embedded and run on start or with `valkyr migrate`.
[storage]
backend = "sqlite"
# url = "valkyr-state/valkyr.db"
# schema = "valkyr"              # postgres only
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let c = ServerConfig::from_toml("").unwrap();
        assert_eq!(c.server.bind, "127.0.0.1:7420");
        assert_eq!(c.server.min_poll_action, Action::Kick);
        assert!(c.keys.is_empty());
    }

    #[test]
    fn example_parses_and_matches_engine_defaults() {
        let c = ServerConfig::from_toml(&example_config(&ExampleKeys::random().unwrap())).unwrap();
        assert_eq!(c.keys.len(), 5);
        assert_eq!(c.keys[2].juror, Some(1));
        assert_eq!(c.keys[3].all_roles(), vec![Role::Moderator, Role::Read]);
        assert_eq!(c.bans.auto, AutoBan::Temporary);
        assert_eq!(c.bans.wave_mode, WaveMode::Off);
        assert!(!c.links.enabled && !c.guard.enabled);
        assert_eq!(c.stream.max_clients, 16);
        let d = valkyr_core::Config::default();
        assert_eq!(c.engine.trust.policy, d.trust.policy);
        assert_eq!(c.engine.flag_cooldown_ms, d.flag_cooldown_ms);
        assert_eq!(c.review.board_config(), ReviewConfig::default());
        assert_eq!(c.client.verifier_config(), VerifierConfig::default());
        assert_eq!(
            c.audit_path(),
            Some(PathBuf::from("valkyr-state").join("audit.jsonl"))
        );
    }

    #[test]
    fn placeholders_are_rejected() {
        let e = ServerConfig::from_toml(&example_config(&ExampleKeys::placeholders())).unwrap_err();
        assert!(e.0.contains("placeholder"), "{e}");
    }

    #[test]
    fn docs_example_is_in_sync() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/config.example.toml");
        let on_disk = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        assert_eq!(on_disk, example_config(&ExampleKeys::placeholders()));
    }

    #[test]
    fn rejects_bad_values() {
        let bad = [
            "[server]\nworkers = 0",
            "[server]\nunknown = 1",
            "[[keys]]\nname = \"a\"\nkey = \"short\"\nroles = [\"read\"]",
            "[[keys]]\nname = \"a\"\nkey = \"0123456789abcdef\"\nroles = []",
            "[[keys]]\nname = \"a\"\nkey = \"0123456789abcdef\"\nroles = [\"root\"]",
            "[[keys]]\nname = \"a\"\nkey = \"0123456789abcdef\"\nrole = \"read\"\n[[keys]]\nname = \"b\"\nkey = \"0123456789abcdef\"\nrole = \"admin\"",
            "[[webhooks]]\nurl = \"https://example.com/x\"\nsecret = \"0123456789abcdef\"",
            "[[webhooks]]\nurl = \"ftp://example.com/x\"\nsecret = \"0123456789abcdef\"",
            "[[webhooks]]\nurl = \"http://127.0.0.1:1/x\"\nsecret = \"0123456789abcdef\"\nevents = [\"nope\"]",
            "[[webhooks]]\nurl = \"http://127.0.0.1:1/x\"\nsecret = \"0123456789abcdef\"\nformat = \"xml\"",
            "[engine]\nflag_cooldown_ms = \"x\"",
            "[bans]\nauto = \"forever\"",
            "[bans]\nauto_scope = \"planet:earth\"",
            "[links]\nenabled = true",
            "[guard]\nenabled = true",
            "[guard]\nstrong = [\"telepathy\"]",
            "[[guard.keys]]\nid = \"k\"\npublic_key = \"00\"",
            "[server]\nrate_per_sec = -1.0",
            "[stream]\nbuffer = 0",
        ];
        for b in bad {
            assert!(ServerConfig::from_toml(b).is_err(), "accepted: {b}");
        }
    }

    #[test]
    fn webhook_defaults_and_role_shorthand() {
        let c = ServerConfig::from_toml(
            "[[keys]]\nname = \"a\"\nkey = \"0123456789abcdef\"\nrole = \"review\"\njuror = 9\n\
             [[webhooks]]\nurl = \"http://127.0.0.1:9/x\"\nsecret = \"0123456789abcdef\"\n\
             format = \"discord\"\n[engine.trust]\nprior = 0.02",
        )
        .unwrap();
        assert_eq!(c.keys[0].all_roles(), vec![Role::Review]);
        let w = &c.webhooks[0];
        assert_eq!(w.events.len(), crate::webhook::EVENT_TYPES.len());
        assert_eq!(w.min_action, Action::Review);
        assert_eq!(w.format, WebhookFormat::Discord);
        assert_eq!(w.max_attempts, 6);
        assert!((c.engine.trust.prior - 0.02).abs() < 1e-12);
    }
}
