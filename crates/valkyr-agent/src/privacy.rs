//! The privacy table shown by the companion app.
//!
//! Each row is a data item with the tier it belongs to, whether it ever
//! leaves the machine, and whether it is collected with the current
//! settings. The text for each key lives in the app's translations, so
//! this list and the wording stay in one place each.

use valkyr_ipc::proto::PrivacyItem;
use valkyr_tiers::Tier;

/// Builds the table. `tier2` is true while a game with `valkyr-client`
/// runs; `kernel` while the sensor is armed.
pub fn table(tier2: bool, kernel: bool) -> Vec<PrivacyItem> {
    let row = |key: &str, tier: Tier, sent: bool, active: bool| PrivacyItem {
        key: key.into(),
        tier,
        sent,
        active,
    };
    vec![
        row("server.gameplay", Tier::Server, true, true),
        row("heartbeat.keys", Tier::ClientUser, true, tier2),
        row("heartbeat.build_hash", Tier::ClientUser, true, tier2),
        row("heartbeat.manifest_root", Tier::ClientUser, true, tier2),
        row("heartbeat.code_hash", Tier::ClientUser, true, tier2),
        row("heartbeat.clock", Tier::ClientUser, true, tier2),
        row("heartbeat.debug_signals", Tier::ClientUser, true, tier2),
        row("heartbeat.modules", Tier::ClientUser, true, false),
        row("heartbeat.overlays", Tier::ClientUser, true, false),
        // Real time checks of valkyr-scan (see its crate docs for each
        // signal). Matching happens on this computer; only typed findings
        // with pack ids or salted hashes are sent.
        row("scan.integrity", Tier::ClientUser, true, tier2),
        row("scan.injection", Tier::ClientUser, true, tier2),
        row("scan.tools", Tier::ClientUser, true, tier2),
        row("scan.access", Tier::ClientUser, true, tier2),
        row("scan.input", Tier::ClientUser, true, tier2),
        row("scan.environment", Tier::ClientUser, true, tier2),
        row("scan.liveness", Tier::ClientUser, true, tier2),
        row("kernel.counters", Tier::Kernel, true, kernel),
        row("kernel.process_ids", Tier::Kernel, false, kernel),
        row("kernel.name_hashes", Tier::Kernel, false, kernel),
        row("never.files", Tier::Server, false, false),
        row("never.identifiers", Tier::Server, false, false),
        row("never.screens", Tier::Server, false, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_machine_collects_only_server_side() {
        let t = table(false, false);
        let active: Vec<&str> = t
            .iter()
            .filter(|r| r.active)
            .map(|r| r.key.as_str())
            .collect();
        assert_eq!(active, ["server.gameplay"]);
        assert!(t
            .iter()
            .filter(|r| r.key.starts_with("never."))
            .all(|r| !r.sent && !r.active));
    }

    #[test]
    fn every_scan_signal_family_has_a_row() {
        let keys: Vec<String> = table(true, false).into_iter().map(|r| r.key).collect();
        for k in [
            "integrity",
            "injection",
            "tools",
            "access",
            "input",
            "environment",
            "liveness",
        ] {
            assert!(keys.contains(&format!("scan.{k}")), "{k}");
        }
    }

    #[test]
    fn kernel_names_never_leave() {
        for r in table(true, true) {
            if r.key == "kernel.name_hashes" || r.key == "kernel.process_ids" {
                assert!(!r.sent);
                assert!(r.active);
            }
        }
    }
}
