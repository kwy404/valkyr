//! The tray menu.

use crate::i18n::{Strings, LANGS};
use crate::icons::{state_of, TrayState};
use crate::link::Snapshot;
use crate::settings::TraySettings;
use tray_icon::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

/// Menu item ids.
pub mod id {
    /// Open the dashboard.
    pub const DASHBOARD: &str = "dashboard";
    /// Toggle pause when idle.
    pub const PAUSE: &str = "pause";
    /// Check for updates.
    pub const UPDATES: &str = "updates";
    /// Privacy page.
    pub const PRIVACY: &str = "privacy";
    /// Logs page.
    pub const LOGS: &str = "logs";
    /// Toggle autostart.
    pub const AUTOSTART: &str = "autostart";
    /// Quit.
    pub const QUIT: &str = "quit";
    /// Prefix of language items (`lang:pt`).
    pub const LANG: &str = "lang:";
    /// Prefix of game items (`game:arena`).
    pub const GAME: &str = "game:";
}

/// One line describing the state, used as the first menu item and as the
/// tooltip.
pub fn status_line(s: &Strings, snap: &Snapshot) -> String {
    match state_of(snap) {
        TrayState::Offline => s.t("state.offline"),
        TrayState::Issue => s.t("state.issue"),
        TrayState::Game => {
            let name = snap
                .status
                .as_ref()
                .and_then(|st| st.game.as_ref())
                .map(|g| g.name.clone())
                .unwrap_or_default();
            s.f("state.game", &[("game", &name)])
        }
        TrayState::Update | TrayState::Protected => s.t("state.protected"),
    }
}

/// Builds the menu for the current snapshot and settings.
pub fn build(s: &Strings, snap: &Snapshot, settings: &TraySettings) -> Menu {
    let status = MenuItem::with_id("status", status_line(s, snap), false, None);
    let dashboard = MenuItem::with_id(id::DASHBOARD, s.t("menu.dashboard"), true, None);

    let games = Submenu::with_id("games", s.t("menu.games"), true);
    if snap.games.is_empty() {
        let _ = games.append(&MenuItem::with_id(
            "games.none",
            s.t("menu.games.none"),
            false,
            None,
        ));
    } else {
        for g in &snap.games {
            let _ = games.append(&MenuItem::with_id(
                format!("{}{}", id::GAME, g.policy.id),
                &g.policy.name,
                true,
                None,
            ));
        }
    }

    let st = snap.status.as_ref();
    let pause = CheckMenuItem::with_id(
        id::PAUSE,
        s.t("menu.pause_idle"),
        snap.connected,
        st.map_or(true, |x| x.pause_when_idle),
        None,
    );
    let update_text = match st.and_then(|x| x.update.as_ref()) {
        Some(u) => s.f("menu.update_available", &[("version", &u.version)]),
        None => s.t("menu.updates"),
    };
    let updates = MenuItem::with_id(id::UPDATES, update_text, snap.connected, None);
    let privacy = MenuItem::with_id(id::PRIVACY, s.t("menu.privacy"), true, None);
    let logs = MenuItem::with_id(id::LOGS, s.t("menu.logs"), true, None);

    let language = Submenu::with_id("language", s.t("menu.language"), true);
    for (code, src) in LANGS {
        let name = serde_json::from_str::<serde_json::Value>(src)
            .ok()
            .and_then(|v| {
                v.get("lang.name")
                    .and_then(|n| n.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| code.to_string());
        let _ = language.append(&CheckMenuItem::with_id(
            format!("{}{code}", id::LANG),
            name,
            true,
            s.code() == *code,
            None,
        ));
    }
    let autostart = CheckMenuItem::with_id(
        id::AUTOSTART,
        s.t("menu.autostart"),
        true,
        settings.autostart,
        None,
    );
    let quit = MenuItem::with_id(id::QUIT, s.t("menu.quit"), true, None);

    let sep1 = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();
    let sep3 = PredefinedMenuItem::separator();
    let items: [&dyn IsMenuItem; 13] = [
        &status, &sep1, &dashboard, &games, &sep2, &pause, &updates, &privacy, &logs, &language,
        &autostart, &sep3, &quit,
    ];
    Menu::with_items(&items).unwrap_or_default()
}
