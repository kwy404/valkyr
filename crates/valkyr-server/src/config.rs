//! TOML configuration of the service.
//!
//! Every section is optional except `[[keys]]` (a server without keys can
//! only answer `/v1/health`, `/metrics` and `/review`). See
//! `docs/config.example.toml` or run `valkyr init` for a commented example.

use crate::auth::Role;
use serde::Deserialize;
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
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
#[derive(Clone, Debug, Deserialize)]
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
# (periodically and on shutdown). Remove the line to keep everything in memory.
state_dir = "valkyr-state"
save_interval_secs = 60
# Append only audit log (JSON lines). Defaults to <state_dir>/audit.jsonl.
# audit_log = "valkyr-state/audit.jsonl"
audit_tail = 1000
# Uncomment to require `Authorization: Bearer <token>` on /metrics.
# metrics_token = "a-long-random-token"

# API keys. Roles: ingest (telemetry, sessions, action polling), read (trust,
# verdicts, evidence), review (jury: list cases, read evidence, vote), admin
# (everything, including appeals, jurors and closing cases).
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
# events = ["verdict", "action", "review.closed"]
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
        assert_eq!(c.keys.len(), 4);
        assert_eq!(c.keys[2].juror, Some(1));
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
        assert_eq!(w.events.len(), 3);
        assert_eq!(w.min_action, Action::Review);
        assert_eq!(w.format, WebhookFormat::Discord);
        assert_eq!(w.max_attempts, 6);
        assert!((c.engine.trust.prior - 0.02).abs() < 1e-12);
    }
}
