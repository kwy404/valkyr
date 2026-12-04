//! valkyr companion app.
//!
//! A tray (menu bar) icon that shows the protection state, a menu for the
//! common actions, and a dashboard window for history, privacy and the
//! tier 3 consent. It talks only to the local agent, over the
//! authenticated IPC channel of `valkyr-ipc`.
//!
//! Stack: `tray-icon` (and `muda` menus) for the tray on all three
//! platforms, `tao` for the event loop and the window, `wry` for the
//! dashboard, rendered by the web view the OS already ships (WebView2,
//! WKWebView, WebKitGTK). See `docs/companion-app.md` for why.
//!
//! Flags: `--background` starts in the tray without opening the dashboard
//! (used by start at login).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(unsafe_code)]

mod autostart;
mod dashboard;
mod i18n;
mod icons;
mod link;
mod menu;
mod settings;
mod single;

use dashboard::Dashboard;
use i18n::Strings;
use icons::{Animator, TrayState};
use link::{Cmd, Snapshot};
use serde::Deserialize;
use settings::TraySettings;
use std::sync::mpsc::Sender;
use std::time::Instant;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use valkyr_ipc::proto::Request;

/// Events delivered to the main loop.
#[derive(Debug)]
pub enum UserEvent {
    /// A menu item was chosen.
    Menu(MenuEvent),
    /// The tray icon was clicked.
    Tray(TrayIconEvent),
    /// New data from the agent.
    Snapshot(Box<Snapshot>),
    /// Another launch asked to show the dashboard.
    Show,
    /// A message from the dashboard page.
    Ui(String),
}

/// Messages from the dashboard page.
#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum UiMsg {
    Ready,
    Drag,
    Minimize,
    Close,
    Refresh,
    SetPause { value: bool },
    Consent { accept: bool },
    CheckUpdates,
    SetLang { value: String },
    SetTheme { value: String },
    SetAutostart { value: bool },
}

struct App {
    settings: TraySettings,
    strings: Strings,
    snapshot: Snapshot,
    tray: Option<TrayIcon>,
    animator: Animator,
    size: u32,
    dashboard: Option<Dashboard>,
    pending_page: Option<&'static str>,
    link: Sender<Cmd>,
    proxy: EventLoopProxy<UserEvent>,
}

impl App {
    fn ui_state(&self, with_strings: bool) -> String {
        let mut v = serde_json::json!({
            "type": "state",
            "lang": self.strings.code(),
            "platform": if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" },
            "settings": { "theme": self.settings.theme, "autostart": self.settings.autostart, "language": self.settings.language },
            "snapshot": self.snapshot,
            "langs": i18n::LANGS.iter().map(|(c, src)| {
                let name = serde_json::from_str::<serde_json::Value>(src).ok()
                    .and_then(|v| v.get("lang.name").and_then(|n| n.as_str()).map(str::to_string)).unwrap_or_default();
                serde_json::json!({"code": c, "name": name})
            }).collect::<Vec<_>>(),
        });
        if with_strings {
            v["strings"] = self.strings.to_json();
        }
        v.to_string()
    }

    fn push(&self, with_strings: bool) {
        if let Some(d) = &self.dashboard {
            d.push(&self.ui_state(with_strings));
        }
    }

    fn refresh_tray(&mut self) {
        let Some(tray) = &self.tray else { return };
        tray.set_menu(Some(Box::new(menu::build(
            &self.strings,
            &self.snapshot,
            &self.settings,
        ))));
        let tip = format!(
            "Valkyr: {}",
            menu::status_line(&self.strings, &self.snapshot)
        );
        let _ = tray.set_tooltip(Some(tip));
    }

    fn draw_icon(&self) {
        if let Some(tray) = &self.tray {
            let icon = icons::tray_icon(self.animator.state(), self.animator.frame(), self.size);
            let _ = tray.set_icon_with_as_template(Some(icon), icons::TEMPLATE);
        }
    }

    fn open_dashboard(
        &mut self,
        target: &EventLoopWindowTarget<UserEvent>,
        page: Option<&'static str>,
    ) {
        if let Some(d) = &self.dashboard {
            d.focus();
            if let Some(p) = page {
                d.push(&serde_json::json!({"type": "navigate", "page": p}).to_string());
            }
            return;
        }
        match Dashboard::open(target, self.proxy.clone(), "Valkyr") {
            Ok(d) => {
                self.dashboard = Some(d);
                self.pending_page = page;
                let _ = self.link.send(Cmd::Refresh);
            }
            Err(e) => eprintln!("valkyr-tray: cannot open the dashboard: {e}"),
        }
    }

    fn set_language(&mut self, code: &str) {
        let Some(code) = i18n::normalize(code) else {
            return;
        };
        self.settings.language = Some(code.to_string());
        let _ = self.settings.save();
        self.strings = Strings::load(code);
        self.refresh_tray();
        self.push(true);
    }

    fn set_autostart(&mut self, on: bool) {
        if autostart::set(on).is_ok() {
            self.settings.autostart = on;
            let _ = self.settings.save();
        }
        self.refresh_tray();
        self.push(false);
    }

    fn call(&self, req: Request) {
        let _ = self.link.send(Cmd::Call(req));
    }

    fn on_menu(
        &mut self,
        target: &EventLoopWindowTarget<UserEvent>,
        e: MenuEvent,
        flow: &mut ControlFlow,
    ) {
        let id = e.id.0.as_str();
        match id {
            menu::id::DASHBOARD => self.open_dashboard(target, Some("overview")),
            menu::id::PRIVACY => self.open_dashboard(target, Some("privacy")),
            menu::id::LOGS => self.open_dashboard(target, Some("logs")),
            menu::id::PAUSE => {
                let now = self
                    .snapshot
                    .status
                    .as_ref()
                    .map_or(true, |s| s.pause_when_idle);
                self.call(Request::SetPauseWhenIdle { enabled: !now });
            }
            menu::id::UPDATES => {
                self.call(Request::CheckUpdates);
                if self
                    .snapshot
                    .status
                    .as_ref()
                    .is_some_and(|s| s.update.is_some())
                {
                    self.open_dashboard(target, Some("settings"));
                }
            }
            menu::id::AUTOSTART => self.set_autostart(!self.settings.autostart),
            menu::id::QUIT => {
                self.dashboard = None;
                self.tray = None;
                *flow = ControlFlow::Exit;
            }
            other if other.starts_with(menu::id::LANG) => {
                self.set_language(&other[menu::id::LANG.len()..])
            }
            other if other.starts_with(menu::id::GAME) => {
                self.open_dashboard(target, Some("games"))
            }
            _ => {}
        }
    }

    fn on_ui(&mut self, raw: &str, flow: &mut ControlFlow) {
        let _ = flow;
        let Ok(msg) = serde_json::from_str::<UiMsg>(raw) else {
            return;
        };
        match msg {
            UiMsg::Ready => {
                self.push(true);
                if let (Some(p), Some(d)) = (self.pending_page.take(), &self.dashboard) {
                    d.push(&serde_json::json!({"type": "navigate", "page": p}).to_string());
                }
            }
            UiMsg::Drag => {
                if let Some(d) = &self.dashboard {
                    let _ = d.window().drag_window();
                }
            }
            UiMsg::Minimize => {
                if let Some(d) = &self.dashboard {
                    d.window().set_minimized(true);
                }
            }
            UiMsg::Close => self.dashboard = None,
            UiMsg::Refresh => {
                let _ = self.link.send(Cmd::Refresh);
            }
            UiMsg::SetPause { value } => self.call(Request::SetPauseWhenIdle { enabled: value }),
            UiMsg::Consent { accept } => self.call(Request::KernelConsent {
                accept,
                language: self.strings.code().into(),
            }),
            UiMsg::CheckUpdates => self.call(Request::CheckUpdates),
            UiMsg::SetLang { value } => self.set_language(&value),
            UiMsg::SetTheme { value } => {
                if matches!(value.as_str(), "system" | "dark" | "light") {
                    self.settings.theme = value;
                    let _ = self.settings.save();
                    self.push(false);
                }
            }
            UiMsg::SetAutostart { value } => self.set_autostart(value),
        }
    }
}

fn main() {
    let background = std::env::args().any(|a| a == "--background");
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    let event_loop = {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        let mut el = event_loop;
        el.set_activation_policy(ActivationPolicy::Accessory);
        el
    };
    let proxy = event_loop.create_proxy();

    let show_proxy = proxy.clone();
    let _guard = match single::acquire(&settings::dir(), move || {
        let _ = show_proxy.send_event(UserEvent::Show);
    }) {
        Ok(Some(g)) => g,
        Ok(None) => return,
        Err(e) => {
            eprintln!("valkyr-tray: {e}");
            return;
        }
    };

    let mut settings = TraySettings::load();
    settings.autostart =
        autostart::is_enabled() || (settings.autostart && autostart::set(true).is_ok());

    let p = proxy.clone();
    MenuEvent::set_event_handler(Some(move |e| {
        let _ = p.send_event(UserEvent::Menu(e));
    }));
    let p = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e| {
        let _ = p.send_event(UserEvent::Tray(e));
    }));
    let p = proxy.clone();
    let link = link::spawn(valkyr_ipc::endpoint::default_dir(), move |s| {
        let _ = p.send_event(UserEvent::Snapshot(Box::new(s)));
    });

    let scale = event_loop
        .primary_monitor()
        .map_or(1.0, |m| m.scale_factor());
    let mut app = App {
        strings: Strings::load(settings.language()),
        settings,
        snapshot: Snapshot::default(),
        tray: None,
        animator: Animator::new(TrayState::Offline, Instant::now()),
        size: icons::pick_size(scale),
        dashboard: None,
        pending_page: None,
        link,
        proxy,
    };

    event_loop.run(move |event, target, flow| {
        *flow = match app.animator.deadline() {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        };
        match event {
            Event::NewEvents(StartCause::Init) => {
                // The tray must be created inside the running loop (GTK on Linux).
                let icon = icons::tray_icon(app.animator.state(), 0, app.size);
                app.tray = TrayIconBuilder::new()
                    .with_icon(icon)
                    .with_icon_as_template(icons::TEMPLATE)
                    .with_tooltip("Valkyr")
                    .with_menu(Box::new(menu::build(
                        &app.strings,
                        &app.snapshot,
                        &app.settings,
                    )))
                    .with_menu_on_left_click(false)
                    .build()
                    .map_err(|e| eprintln!("valkyr-tray: tray icon: {e}"))
                    .ok();
                if !background {
                    app.open_dashboard(target, Some("overview"));
                }
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                if app.animator.tick(Instant::now()) {
                    app.draw_icon();
                }
            }
            Event::UserEvent(UserEvent::Snapshot(s)) => {
                app.snapshot = *s;
                if app
                    .animator
                    .set_state(icons::state_of(&app.snapshot), Instant::now())
                {
                    app.draw_icon();
                }
                app.refresh_tray();
                app.push(false);
            }
            Event::UserEvent(UserEvent::Menu(e)) => app.on_menu(target, e, flow),
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            })) => app.open_dashboard(target, None),
            Event::UserEvent(UserEvent::Tray(_)) => {}
            Event::UserEvent(UserEvent::Show) => app.open_dashboard(target, Some("overview")),
            Event::UserEvent(UserEvent::Ui(raw)) => app.on_ui(&raw, flow),
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => app.dashboard = None,
            Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { scale_factor, .. },
                ..
            } => {
                let size = icons::pick_size(scale_factor);
                if size != app.size {
                    app.size = size;
                    app.draw_icon();
                }
            }
            _ => {}
        }
    });
}
