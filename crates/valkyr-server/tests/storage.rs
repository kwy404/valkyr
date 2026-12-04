//! Storage backends: migrations, save and load, row level diffs, the audit
//! table and keys managed in the database. SQLite always runs; PostgreSQL
//! runs when VALKYR_TEST_PG_URL is set (each test in a schema of its own).

mod common;

use common::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;
use valkyr_server::storage::{self, KeyRecord, LinkState, Snapshot, Storage};
use valkyr_server::types::{AuditEntry, Ban};
use valkyr_server::ServerConfig;

/// Configurations of every backend to test, with a label.
fn backends(tag: &str) -> Vec<(String, ServerConfig)> {
    let dir = temp_dir(tag);
    let mut out = vec![(
        "sqlite".to_string(),
        ServerConfig::from_toml(&format!(
            "[server]\nstate_dir = '{}'\n[storage]\nbackend = \"sqlite\"\n",
            dir.display()
        ))
        .unwrap(),
    )];
    if let Ok(url) = std::env::var("VALKYR_TEST_PG_URL") {
        let schema = format!("valkyr_test_{}", valkyr_server::hex::random_hex(6).unwrap());
        out.push((
            "postgres".to_string(),
            ServerConfig::from_toml(&format!(
                "[storage]\nbackend = \"postgres\"\nurl = \"{url}\"\nschema = \"{schema}\"\n"
            ))
            .unwrap(),
        ));
    }
    out
}

fn open(cfg: &ServerConfig) -> Arc<dyn Storage> {
    storage::open_and_migrate(cfg).expect("storage opens")
}

fn verdict(player: u64, t: u64) -> valkyr_core::Verdict {
    serde_json::from_value(json!({
        "player": player, "server_time_ms": t, "flags": [], "probability": 0.7,
        "trust": 30.0, "action": "review", "reason": "test"
    }))
    .unwrap()
}

fn ban(id: u64, player: u64) -> Ban {
    serde_json::from_value(json!({
        "id": id, "player": player, "kind": "permanent", "scope": "global", "reason": "aimbot",
        "status": "active", "source": "manual", "created_by": "mod", "created_ms": 5
    }))
    .unwrap()
}

#[test]
fn migrations_are_versioned_and_idempotent() {
    for (name, cfg) in backends("migrate") {
        let s = storage::open(&cfg).unwrap();
        assert_eq!(s.schema_version().unwrap(), 0, "{name}: new database");
        assert_eq!(s.migrate().unwrap(), storage::latest_version(), "{name}");
        assert_eq!(
            s.migrate().unwrap(),
            storage::latest_version(),
            "{name}: twice"
        );
        drop(s);
        let again = storage::open(&cfg).unwrap();
        assert_eq!(
            again.schema_version().unwrap(),
            storage::latest_version(),
            "{name}"
        );
    }
}

#[test]
fn snapshot_round_trip_and_row_diffs() {
    for (name, cfg) in backends("roundtrip") {
        let s = open(&cfg);
        let mut snap = Snapshot::default();
        for p in [1u64, 2, u64::MAX] {
            snap.trust.insert(p, Default::default());
            snap.history.insert(p, vec![verdict(p, 10), verdict(p, 20)]);
        }
        snap.moderation.bans.insert(1, ban(1, 2));
        snap.moderation.next_ban = 2;
        let mut links = LinkState::default();
        links
            .tokens
            .insert("aa".into(), [1u64, 2].into_iter().collect());
        for a in [1u64, 2] {
            links
                .by_account
                .entry(a)
                .or_default()
                .insert(("device".into(), "aa".into()));
            links.last_seen.insert(a, 100 + a);
        }
        snap.links = Some(links.clone());
        snap.documents
            .insert("meta".into(), "{\"next_action_id\":9}".into());
        s.save(&snap, 1000).unwrap();

        let loaded = open(&cfg).load().unwrap();
        assert_eq!(loaded.trust.len(), 3, "{name}");
        assert!(loaded.trust.contains_key(&u64::MAX), "{name}: full u64 ids");
        assert_eq!(
            loaded.history[&2],
            vec![verdict(2, 10), verdict(2, 20)],
            "{name}"
        );
        assert_eq!(loaded.moderation.bans[&1], ban(1, 2), "{name}");
        assert_eq!(loaded.moderation.next_ban, 2, "{name}");
        assert_eq!(loaded.links.as_ref(), Some(&links), "{name}");
        assert_eq!(loaded.documents["meta"], "{\"next_action_id\":9}", "{name}");

        // A cleared player and a pruned link disappear on the next save;
        // a ban changes in place.
        let s2 = open(&cfg);
        let mut next = s2.load().unwrap();
        next.trust.remove(&1);
        next.history.remove(&1);
        next.moderation.bans.get_mut(&1).unwrap().reason = "aimbot, confirmed".into();
        let l = next.links.as_mut().unwrap();
        l.tokens.get_mut("aa").unwrap().remove(&1);
        l.by_account.remove(&1);
        l.last_seen.remove(&1);
        s2.save(&next, 2000).unwrap();
        let after = open(&cfg).load().unwrap();
        assert!(!after.trust.contains_key(&1), "{name}");
        assert!(!after.history.contains_key(&1), "{name}");
        assert_eq!(
            after.moderation.bans[&1].reason, "aimbot, confirmed",
            "{name}"
        );
        assert!(!after.links.unwrap().by_account.contains_key(&1), "{name}");
    }
}

#[test]
fn audit_keys_webhooks_and_rules() {
    for (name, cfg) in backends("audit") {
        let s = open(&cfg);
        for i in 0..5u64 {
            s.append_audit(&AuditEntry {
                at_ms: i,
                actor: "ops".into(),
                action: format!("a{i}"),
                target: String::new(),
                detail: String::new(),
            })
            .unwrap();
        }
        let recent = s.recent_audit(3).unwrap().unwrap();
        let actions: Vec<&str> = recent.iter().map(|e| e.action.as_str()).collect();
        assert_eq!(actions, ["a4", "a3", "a2"], "{name}: newest first");

        let k = KeyRecord {
            name: "game".into(),
            key_sha256: [7; 32],
            roles: vec!["ingest".into(), "read".into()],
            juror: None,
            rate_per_sec: Some(5.0),
            rate_burst: None,
            source: storage::SOURCE_CONFIG.into(),
        };
        let keys = s.sync_keys(std::slice::from_ref(&k), 1).unwrap();
        assert_eq!(keys, vec![k.clone()], "{name}");
        // Removed from the config: gone from the database too.
        assert!(s.sync_keys(&[], 2).unwrap().is_empty(), "{name}");

        let mut rules = BTreeMap::new();
        rules.insert("movement.speed".to_string(), 2.0);
        assert_eq!(s.sync_rules(&rules, 1).unwrap(), rules, "{name}");
        let hook: valkyr_server::config::WebhookConfig =
            toml::from_str("url = \"http://127.0.0.1:9/h\"\nsecret = \"0123456789abcdef0123\"")
                .unwrap();
        let hooks = s.sync_webhooks(std::slice::from_ref(&hook), 1).unwrap();
        assert_eq!(hooks.len(), 1, "{name}");
        assert_eq!(hooks[0].url, hook.url, "{name}");
    }
}

/// A key inserted into the database by an operator (source `db`) works
/// after a restart, next to the configured keys.
#[test]
fn database_managed_key_is_accepted() {
    let dir = temp_dir("dbkey");
    let extra = format!("state_dir = '{}'\n", dir.display());
    let srv = start(&extra);
    srv.shutdown();
    let key = "db-managed-key-0123456789abcdef";
    let hash = valkyr_server::hex::encode(&<sha2::Sha256 as sha2::Digest>::digest(key.as_bytes()));
    let c = rusqlite::Connection::open(dir.join("valkyr.db")).unwrap();
    c.execute(
        "INSERT INTO api_keys (name, key_sha256, roles, source, updated_ms) VALUES ('tool', ?1, 'read', 'db', 0)",
        [hash],
    )
    .unwrap();
    drop(c);
    let srv = start(&extra);
    let (s, _) = call(&srv, "GET", "/v1/players/1/trust", Some(key), None);
    assert_eq!(s, 200);
    let (s, _) = call(
        &srv,
        "POST",
        "/v1/matches/m/events",
        Some(key),
        Some(&json!({"events": []})),
    );
    assert_eq!(s, 403, "roles come from the row");
    let (s, _) = call(&srv, "GET", "/v1/players/1/trust", Some(READ), None);
    assert_eq!(s, 200, "configured keys still work");
    srv.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn postgres_without_url_is_a_clear_error() {
    if std::env::var(valkyr_server::config::DATABASE_URL_ENV).is_ok() {
        return;
    }
    let cfg = ServerConfig::from_toml("[storage]\nbackend = \"postgres\"\n").unwrap();
    let e = storage::open(&cfg).unwrap_err();
    assert!(e.to_string().contains("VALKYR_DATABASE_URL"), "{e}");
}
