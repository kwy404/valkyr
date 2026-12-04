//! The installer user interface: screens, custom drawn widgets, keyboard
//! and mouse handling. Independent of the window system: the frontend in
//! `main.rs` feeds [`Input`] events and presents the [`Canvas`].

use crate::art::{color, Background};
use crate::engine::{self, InstallOptions, Outcome, Progress};
use crate::gfx::{linear, poly, rgb, Canvas, Fonts};
use crate::i18n::{Lang, Strings};
use crate::manifest::{verify_manifest, Manifest};
use crate::platform::{self, human_bytes, Integration};
use crate::receipt::Receipt;
use crate::source::Source;
use ed25519_dalek::VerifyingKey;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use tiny_skia::Shader;

/// Window width.
pub const W: u32 = 880;
/// Window height.
pub const H: u32 = 560;

const SIDEBAR: f32 = 240.0;
const X0: f32 = 272.0;
const CW: f32 = 576.0;
const BTN_Y: f32 = H as f32 - 64.0;
const BTN_H: f32 = 40.0;

/// Keys the interface reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Tab.
    Tab,
    /// Enter or keypad Enter.
    Enter,
    /// Space bar.
    Space,
    /// Escape.
    Escape,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
}

/// One input event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// A key press (with Shift state).
    Key(Key, bool),
    /// Typed text.
    Char(char),
    /// Mouse moved to a position.
    Move(f32, f32),
    /// Left button pressed at a position.
    Press(f32, f32),
    /// Wheel scrolled (positive is up).
    Wheel(f32),
}

/// Pages of the installer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Animated brand splash.
    Splash,
    /// Language picker.
    Language,
    /// License text and acceptance.
    License,
    /// Component toggles and options.
    Components,
    /// Install folder.
    Location,
    /// Per file progress.
    Progress,
    /// Success.
    Finish,
    /// Failure with details.
    Failed,
    /// Repair, update or uninstall an existing install.
    Maintenance,
    /// Uninstall confirmation.
    ConfirmUninstall,
    /// Uninstall finished.
    Uninstalled,
}

/// Focusable widgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    /// Back button.
    Back,
    /// Next or primary button.
    Next,
    /// Language row.
    Lang(usize),
    /// License text box (scrolls with arrows).
    LicenseText,
    /// License acceptance checkbox.
    Accept,
    /// Component toggle.
    Comp(usize),
    /// PATH or command links option.
    OptPath,
    /// Start menu option.
    OptShortcut,
    /// Install folder text field.
    PathField,
    /// Browse button.
    Browse,
    /// Open folder button.
    OpenFolder,
    /// Repair action.
    Repair,
    /// Update action.
    Update,
    /// Uninstall action.
    Uninstall,
}

#[derive(Clone, Copy, Debug)]
struct Widget {
    id: Id,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    enabled: bool,
}

impl Widget {
    fn hit(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// A loaded, verified manifest.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// The manifest.
    pub manifest: Manifest,
    /// Whether its signature was checked against a compiled in key.
    pub signed: bool,
}

/// Async state.
#[derive(Clone, Debug)]
pub enum Load<T> {
    /// Not requested.
    Idle,
    /// In progress.
    Loading,
    /// Available.
    Ready(T),
    /// Failed with a message.
    Failed(String),
}

/// What a running task is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Fresh install.
    Install,
    /// Re-verify and re-fetch changed files of the installed version.
    Repair,
    /// Install the latest version over the existing one.
    Update,
    /// Remove the installed files.
    Uninstall,
}

/// Results from background tasks.
pub enum Event {
    /// Manifest fetched and verified.
    Manifest(Result<Loaded, String>),
    /// Install progress.
    Progress(Progress),
    /// Install finished (files written, warnings).
    Done(Result<(usize, Vec<String>), String>),
    /// Update check result (newer version, if any).
    Update(Result<Option<String>, String>),
    /// Folder picker result.
    Picked(Option<PathBuf>),
    /// Uninstall finished (files removed).
    Uninstalled(Result<usize, String>),
}

/// Everything background tasks need.
pub struct Context {
    /// Where files come from.
    pub source: Arc<dyn Source>,
    /// Trusted signing keys.
    pub keys: Vec<VerifyingKey>,
    /// Accept unsigned manifests when no key is compiled in.
    pub allow_unsigned: bool,
    /// Target triple.
    pub target: String,
    /// Update checks against the GitHub API are allowed.
    pub online: bool,
}

#[derive(Default)]
struct ProgressView {
    files: Vec<(String, u64, Option<Outcome>)>,
    removed: Vec<String>,
    current: Option<usize>,
    done: u64,
    total: u64,
    samples: Vec<(f32, u64)>,
    speed: f64,
    finishing: bool,
}

/// The application state.
pub struct App {
    /// Current page.
    pub screen: Screen,
    /// Active strings.
    pub strings: Strings,
    /// Time since start in seconds (drives animation).
    pub t: f32,
    /// Set when the user asked to quit.
    pub quit: bool,
    lang_sel: usize,
    focus: Option<Id>,
    hover: Option<Id>,
    license_scroll: f32,
    license_lines: Option<(Lang, Vec<String>)>,
    accepted: bool,
    comps: Vec<(String, bool)>,
    opt_path: bool,
    opt_shortcut: bool,
    path: String,
    cursor: usize,
    manifest: Load<Loaded>,
    progress: ProgressView,
    error: String,
    warnings: Vec<String>,
    installed_files: usize,
    receipt: Option<Receipt>,
    update: Load<Option<String>>,
    mode: Mode,
    quit_armed: Option<f32>,
    removed_count: usize,
    picking: bool,
    pending: Option<Mode>,
    cjk: bool,
    cancel: Arc<AtomicBool>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    ctx: Option<Arc<Context>>,
}

/// The license shown on the license page (the full texts are installed
/// with the base component).
pub const LICENSE_TEXT: &str = include_str!("../assets/LICENSE.txt");

impl App {
    /// Creates the app. With a context, background tasks run (manifest
    /// download, install); without one (screenshot mode) nothing runs.
    pub fn new(lang: Lang, dir: PathBuf, ctx: Option<Arc<Context>>) -> App {
        let (tx, rx) = channel();
        let path = dir.display().to_string();
        let receipt = Receipt::load(&dir);
        let mut app = App {
            screen: Screen::Splash,
            strings: Strings::new(lang),
            t: 0.0,
            quit: false,
            lang_sel: Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0),
            focus: None,
            hover: None,
            license_scroll: 0.0,
            license_lines: None,
            accepted: false,
            comps: Vec::new(),
            opt_path: true,
            opt_shortcut: true,
            cursor: path.chars().count(),
            path,
            manifest: Load::Idle,
            progress: ProgressView::default(),
            error: String::new(),
            warnings: Vec::new(),
            installed_files: 0,
            receipt,
            update: Load::Idle,
            mode: Mode::Install,
            quit_armed: None,
            removed_count: 0,
            picking: false,
            pending: None,
            cjk: true,
            cancel: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
            ctx,
        };
        if app.receipt.is_none() {
            app.load_manifest(None);
        }
        app
    }

    /// True when an install or uninstall is running.
    pub fn busy(&self) -> bool {
        self.screen == Screen::Progress
    }

    /// Asks a running task to stop.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn load_manifest(&mut self, version: Option<String>) {
        let Some(ctx) = self.ctx.clone() else {
            return;
        };
        self.manifest = Load::Loading;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = ctx
                .source
                .manifest(version.as_deref())
                .and_then(|(bytes, sig)| {
                    verify_manifest(&bytes, sig.as_deref(), &ctx.keys, ctx.allow_unsigned)
                        .map_err(|e| e.to_string())
                })
                .map(|m| Loaded {
                    manifest: m,
                    signed: !ctx.keys.is_empty(),
                });
            let _ = tx.send(Event::Manifest(r));
        });
    }

    fn check_update(&mut self) {
        let Some(ctx) = self.ctx.clone() else {
            return;
        };
        let Some(installed) = self.receipt.as_ref().map(|r| r.version.clone()) else {
            return;
        };
        self.update = Load::Loading;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let latest = latest_version(&ctx);
            let r = latest.map(|v| crate::source::version_newer(&v, &installed).then_some(v));
            let _ = tx.send(Event::Update(r));
        });
    }

    /// Test and screenshot hook: sets a verified manifest directly.
    pub fn set_manifest(&mut self, loaded: Loaded) {
        self.apply_manifest(Ok(loaded));
    }

    fn apply_manifest(&mut self, r: Result<Loaded, String>) {
        match r {
            Ok(l) => {
                let target = self
                    .ctx
                    .as_ref()
                    .map(|c| c.target.clone())
                    .unwrap_or_else(|| platform::current_target().to_string());
                let previous: Option<Vec<String>> =
                    self.receipt.as_ref().map(|r| r.components.clone());
                self.comps = l
                    .manifest
                    .components_for(&target)
                    .into_iter()
                    .map(|c| {
                        let on = c == "base"
                            || previous
                                .as_ref()
                                .map_or(c != "dashboard", |p| p.contains(&c));
                        (c, on)
                    })
                    .collect();
                self.manifest = Load::Ready(l);
            }
            Err(e) => self.manifest = Load::Failed(e),
        }
        if let Some(mode) = self.pending.take() {
            match &self.manifest {
                Load::Ready(_) => self.start_install(mode),
                Load::Failed(e) => {
                    self.error = e.clone();
                    self.go(Screen::Failed);
                }
                _ => {}
            }
        }
    }

    /// Moves to a page and focuses its default widget.
    pub fn go(&mut self, s: Screen) {
        self.screen = s;
        self.quit_armed = None;
        self.focus = match s {
            Screen::Splash => None,
            Screen::Language => Some(Id::Lang(self.lang_sel)),
            Screen::License => Some(if self.accepted { Id::Next } else { Id::Accept }),
            Screen::Components => self
                .comps
                .iter()
                .position(|(c, _)| c != "base")
                .map(Id::Comp)
                .or(Some(Id::Next)),
            Screen::Location => Some(Id::PathField),
            Screen::Progress => Some(Id::Back),
            Screen::Finish | Screen::Uninstalled => Some(Id::Next),
            Screen::Failed => Some(Id::Back),
            Screen::Maintenance => Some(Id::Repair),
            Screen::ConfirmUninstall => Some(Id::Back),
        };
        if s == Screen::Maintenance && matches!(self.update, Load::Idle) {
            self.check_update();
        }
    }

    /// Leaves the splash for the first real page.
    fn after_splash(&mut self) {
        if self.receipt.is_some() {
            self.go(Screen::Maintenance);
        } else {
            self.go(Screen::Language);
        }
    }

    /// Opens the uninstall confirmation directly (`--uninstall`).
    pub fn start_uninstall(&mut self) {
        self.go(Screen::ConfirmUninstall);
    }

    /// Advances time and drains background events.
    pub fn tick(&mut self, dt: f32) {
        self.t += dt;
        if self.screen == Screen::Splash && self.t > 3.2 {
            self.after_splash();
        }
        if let Some(t0) = self.quit_armed {
            if self.t - t0 > 2.5 {
                self.quit_armed = None;
            }
        }
        while let Ok(ev) = self.rx.try_recv() {
            self.on_event(ev);
        }
        // Speed over the last two seconds.
        let p = &mut self.progress;
        p.samples.push((self.t, p.done));
        let t = self.t;
        p.samples.retain(|(st, _)| t - st <= 2.0);
        if let (Some(a), Some(b)) = (p.samples.first(), p.samples.last()) {
            if b.0 - a.0 > 0.25 {
                p.speed = (b.1 - a.1) as f64 / f64::from(b.0 - a.0);
            }
        }
    }

    fn on_event(&mut self, ev: Event) {
        match ev {
            Event::Manifest(r) => self.apply_manifest(r),
            Event::Progress(p) => self.on_progress(p),
            Event::Done(r) => match r {
                Ok((n, warnings)) => {
                    self.installed_files = n;
                    self.warnings = warnings;
                    self.receipt = Receipt::load(Path::new(&self.path));
                    self.go(Screen::Finish);
                }
                Err(e) => {
                    self.error = e;
                    self.go(Screen::Failed);
                }
            },
            Event::Update(r) => {
                self.update = match r {
                    Ok(v) => Load::Ready(v),
                    Err(e) => Load::Failed(e),
                }
            }
            Event::Picked(p) => {
                self.picking = false;
                if let Some(p) = p {
                    self.path = p.display().to_string();
                    self.cursor = self.path.chars().count();
                }
            }
            Event::Uninstalled(r) => match r {
                Ok(n) => {
                    self.removed_count = n;
                    self.receipt = None;
                    self.go(Screen::Uninstalled);
                }
                Err(e) => {
                    self.error = e;
                    self.go(Screen::Failed);
                }
            },
        }
    }

    fn on_progress(&mut self, p: Progress) {
        let v = &mut self.progress;
        match p {
            Progress::Start { files: _, bytes } => {
                v.total = bytes;
                v.done = 0;
            }
            Progress::File { index, path, size } => {
                if v.files.len() <= index {
                    v.files.resize(index + 1, (String::new(), 0, None));
                }
                v.files[index] = (path, size, None);
                v.current = Some(index);
            }
            Progress::Bytes(n) => v.done += n,
            Progress::FileDone {
                index,
                path,
                outcome,
            } => {
                if outcome == Outcome::Removed {
                    v.removed.push(path);
                } else if let Some(f) = v.files.get_mut(index) {
                    f.2 = Some(outcome);
                }
            }
            Progress::Finishing => v.finishing = true,
        }
    }

    fn selected_components(&self) -> Vec<String> {
        self.comps
            .iter()
            .filter(|(_, on)| *on)
            .map(|(c, _)| c.clone())
            .collect()
    }

    fn start_install(&mut self, mode: Mode) {
        let Load::Ready(loaded) = &self.manifest else {
            return;
        };
        let manifest = loaded.manifest.clone();
        self.mode = mode;
        self.progress = ProgressView::default();
        self.cancel.store(false, Ordering::Relaxed);
        self.go(Screen::Progress);
        let Some(ctx) = self.ctx.clone() else {
            return;
        };
        let opts = InstallOptions {
            dir: PathBuf::from(self.path.trim()),
            components: self.selected_components(),
            target: ctx.target.clone(),
            integration: Integration {
                path: self.opt_path,
                shortcut: self.opt_shortcut && cfg!(windows),
                uninstall_entry: cfg!(windows),
            },
            copy_self: true,
        };
        let tx = self.tx.clone();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let r = engine::install(&manifest, ctx.source.as_ref(), &opts, &cancel, &mut |p| {
                let _ = tx.send(Event::Progress(p));
            });
            let _ = tx.send(Event::Done(
                r.map(|s| (s.fetched + s.unchanged, s.warnings)),
            ));
        });
    }

    fn run_uninstall(&mut self) {
        let dir = PathBuf::from(self.path.trim());
        let tx = self.tx.clone();
        self.mode = Mode::Uninstall;
        self.progress = ProgressView::default();
        self.go(Screen::Progress);
        if self.ctx.is_none() {
            return;
        }
        std::thread::spawn(move || {
            let r = engine::uninstall(&dir).map(|rep| rep.removed);
            let _ = tx.send(Event::Uninstalled(r));
        });
    }

    // ---------------------------------------------------------------
    // Layout
    // ---------------------------------------------------------------

    fn comp_rows_y(&self) -> f32 {
        164.0
    }

    fn widgets(&self) -> Vec<Widget> {
        let mut v = Vec::new();
        let w = |id, x, y, w, h, enabled| Widget {
            id,
            x,
            y,
            w,
            h,
            enabled,
        };
        let next_x = W as f32 - 32.0 - 150.0;
        let back_x = next_x - 12.0 - 120.0;
        match self.screen {
            Screen::Splash => {}
            Screen::Language => {
                for i in 0..Lang::ALL.len() {
                    v.push(w(Id::Lang(i), X0, 160.0 + i as f32 * 58.0, CW, 48.0, true));
                }
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, true));
            }
            Screen::License => {
                v.push(w(Id::LicenseText, X0, 150.0, CW, 240.0, true));
                v.push(w(Id::Accept, X0, 404.0, CW, 30.0, true));
                v.push(w(Id::Back, back_x, BTN_Y, 120.0, BTN_H, true));
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, self.accepted));
            }
            Screen::Components => {
                let y0 = self.comp_rows_y();
                for (i, (c, _)) in self.comps.iter().enumerate() {
                    v.push(w(
                        Id::Comp(i),
                        X0,
                        y0 + i as f32 * 54.0,
                        CW,
                        48.0,
                        c != "base",
                    ));
                }
                let oy = y0 + self.comps.len().max(3) as f32 * 54.0 + 30.0;
                v.push(w(Id::OptPath, X0, oy, CW / 2.0 - 6.0, 30.0, true));
                if cfg!(windows) {
                    v.push(w(
                        Id::OptShortcut,
                        X0 + CW / 2.0 + 6.0,
                        oy,
                        CW / 2.0 - 6.0,
                        30.0,
                        true,
                    ));
                }
                let ready = matches!(self.manifest, Load::Ready(_))
                    && self.comps.iter().any(|(c, on)| *on && c != "base");
                v.push(w(Id::Back, back_x, BTN_Y, 120.0, BTN_H, true));
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, ready));
            }
            Screen::Location => {
                v.push(w(Id::PathField, X0, 186.0, CW - 130.0, 44.0, true));
                v.push(w(
                    Id::Browse,
                    X0 + CW - 118.0,
                    186.0,
                    118.0,
                    44.0,
                    !self.picking,
                ));
                let ok = Path::new(self.path.trim()).is_absolute();
                v.push(w(Id::Back, back_x, BTN_Y, 120.0, BTN_H, true));
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, ok));
            }
            Screen::Progress => {
                v.push(w(
                    Id::Back,
                    next_x,
                    BTN_Y,
                    150.0,
                    BTN_H,
                    self.mode != Mode::Uninstall,
                ));
            }
            Screen::Finish => {
                v.push(w(Id::OpenFolder, back_x - 40.0, BTN_Y, 160.0, BTN_H, true));
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, true));
            }
            Screen::Failed => {
                v.push(w(Id::Back, back_x, BTN_Y, 120.0, BTN_H, true));
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, true));
            }
            Screen::Maintenance => {
                let update_ok = matches!(self.update, Load::Ready(Some(_)));
                for (i, id) in [Id::Repair, Id::Update, Id::Uninstall]
                    .into_iter()
                    .enumerate()
                {
                    let en = id != Id::Update || update_ok;
                    v.push(w(id, X0, 150.0 + i as f32 * 86.0, CW, 74.0, en));
                }
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, true));
            }
            Screen::ConfirmUninstall => {
                v.push(w(Id::Back, back_x, BTN_Y, 120.0, BTN_H, true));
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, true));
            }
            Screen::Uninstalled => {
                v.push(w(Id::Next, next_x, BTN_Y, 150.0, BTN_H, true));
            }
        }
        v
    }

    // ---------------------------------------------------------------
    // Input
    // ---------------------------------------------------------------

    /// Handles one input event.
    pub fn input(&mut self, ev: Input) {
        let widgets = self.widgets();
        match ev {
            Input::Move(x, y) => {
                self.hover = widgets
                    .iter()
                    .find(|w| w.enabled && w.hit(x, y))
                    .map(|w| w.id);
            }
            Input::Press(x, y) => {
                if self.screen == Screen::Splash {
                    self.after_splash();
                    return;
                }
                if let Some(w) = widgets.iter().find(|w| w.enabled && w.hit(x, y)) {
                    self.focus = Some(w.id);
                    if w.id == Id::PathField {
                        self.cursor = self.path.chars().count();
                    } else if w.id != Id::LicenseText {
                        self.activate(w.id);
                    }
                }
            }
            Input::Wheel(d) => {
                if self.screen == Screen::License {
                    self.scroll_license(-d * 40.0);
                }
            }
            Input::Char(c) => {
                if self.focus == Some(Id::PathField) && !c.is_control() {
                    let byte = self.byte_at(self.cursor);
                    self.path.insert(byte, c);
                    self.cursor += 1;
                }
            }
            Input::Key(k, shift) => self.key(k, shift, &widgets),
        }
    }

    fn byte_at(&self, chars: usize) -> usize {
        self.path
            .char_indices()
            .nth(chars)
            .map_or(self.path.len(), |(i, _)| i)
    }

    fn scroll_license(&mut self, d: f32) {
        let lines = self.license_lines.as_ref().map_or(0, |l| l.1.len());
        let max = (lines as f32 * 19.0 - 220.0).max(0.0);
        self.license_scroll = (self.license_scroll + d).clamp(0.0, max);
    }

    fn key(&mut self, k: Key, shift: bool, widgets: &[Widget]) {
        if self.screen == Screen::Splash {
            match k {
                Key::Escape => self.arm_quit(),
                _ => self.after_splash(),
            }
            return;
        }
        let order: Vec<Id> = widgets.iter().filter(|w| w.enabled).map(|w| w.id).collect();
        let pos = self.focus.and_then(|f| order.iter().position(|x| *x == f));
        let field = self.focus == Some(Id::PathField);
        match k {
            Key::Tab => {
                if order.is_empty() {
                    return;
                }
                let n = order.len();
                let i = match (pos, shift) {
                    (Some(p), false) => (p + 1) % n,
                    (Some(p), true) => (p + n - 1) % n,
                    (None, false) => 0,
                    (None, true) => n - 1,
                };
                self.focus = Some(order[i]);
            }
            Key::Escape => self.escape(),
            Key::Enter => match self.focus {
                Some(
                    id @ (Id::Back
                    | Id::Next
                    | Id::Browse
                    | Id::OpenFolder
                    | Id::Repair
                    | Id::Update
                    | Id::Uninstall),
                ) => {
                    if widgets.iter().any(|w| w.id == id && w.enabled) {
                        self.activate(id);
                    }
                }
                _ => {
                    if widgets.iter().any(|w| w.id == Id::Next && w.enabled) {
                        self.activate(Id::Next);
                    }
                }
            },
            Key::Space => {
                if field {
                    return;
                }
                if let Some(id) = self.focus {
                    if id != Id::LicenseText && widgets.iter().any(|w| w.id == id && w.enabled) {
                        self.activate(id);
                    }
                }
            }
            Key::Up | Key::Down => {
                let d: isize = if k == Key::Up { -1 } else { 1 };
                match (self.screen, self.focus) {
                    (Screen::Language, _) => {
                        let n = Lang::ALL.len() as isize;
                        let i = (self.lang_sel as isize + d).rem_euclid(n) as usize;
                        self.set_lang(i);
                        self.focus = Some(Id::Lang(i));
                    }
                    (Screen::License, Some(Id::LicenseText)) => {
                        self.scroll_license(d as f32 * 19.0)
                    }
                    _ => self.move_focus(&order, pos, d),
                }
            }
            Key::PageUp | Key::PageDown => {
                if self.screen == Screen::License {
                    let d = if k == Key::PageUp { -200.0 } else { 200.0 };
                    self.scroll_license(d);
                }
            }
            Key::Left | Key::Right => {
                let d: isize = if k == Key::Left { -1 } else { 1 };
                if field {
                    let n = self.path.chars().count();
                    self.cursor = (self.cursor as isize + d).clamp(0, n as isize) as usize;
                } else {
                    self.move_focus(&order, pos, d);
                }
            }
            Key::Home | Key::End => {
                if field {
                    self.cursor = if k == Key::Home {
                        0
                    } else {
                        self.path.chars().count()
                    };
                } else if self.screen == Screen::License {
                    self.license_scroll = if k == Key::Home { 0.0 } else { f32::MAX };
                    self.scroll_license(0.0);
                }
            }
            Key::Backspace => {
                if field && self.cursor > 0 {
                    let b = self.byte_at(self.cursor - 1);
                    self.path.remove(b);
                    self.cursor -= 1;
                }
            }
            Key::Delete => {
                if field && self.cursor < self.path.chars().count() {
                    let b = self.byte_at(self.cursor);
                    self.path.remove(b);
                }
            }
        }
    }

    fn move_focus(&mut self, order: &[Id], pos: Option<usize>, d: isize) {
        if order.is_empty() {
            return;
        }
        let n = order.len() as isize;
        let i = match pos {
            Some(p) => (p as isize + d).rem_euclid(n),
            None => 0,
        };
        self.focus = Some(order[i as usize]);
    }

    fn arm_quit(&mut self) {
        if self.quit_armed.is_some() {
            self.quit = true;
        } else {
            self.quit_armed = Some(self.t);
        }
    }

    fn escape(&mut self) {
        match self.screen {
            Screen::Splash | Screen::Language | Screen::Maintenance => self.arm_quit(),
            Screen::License => self.go(Screen::Language),
            Screen::Components => self.go(Screen::License),
            Screen::Location => self.go(Screen::Components),
            Screen::Progress => self.cancel(),
            Screen::ConfirmUninstall => self.go(Screen::Maintenance),
            Screen::Finish | Screen::Failed | Screen::Uninstalled => self.quit = true,
        }
    }

    fn set_lang(&mut self, i: usize) {
        self.lang_sel = i;
        let lang = Lang::ALL[i];
        // Without a system font for Japanese the pages stay in English.
        let shown = if lang == Lang::Ja && !self.cjk {
            Lang::En
        } else {
            lang
        };
        self.strings = Strings::new(shown);
    }

    /// Tells the app whether Japanese text can be drawn (a system CJK font
    /// was found). When not, choosing Japanese keeps English pages.
    pub fn set_cjk_available(&mut self, ok: bool) {
        self.cjk = ok;
        self.set_lang(self.lang_sel);
    }

    fn activate(&mut self, id: Id) {
        match (self.screen, id) {
            (_, Id::Lang(i)) => {
                self.set_lang(i);
            }
            (_, Id::Accept) => self.accepted = !self.accepted,
            (_, Id::Comp(i)) => {
                if let Some(c) = self.comps.get_mut(i) {
                    if c.0 != "base" {
                        c.1 = !c.1;
                    }
                }
            }
            (_, Id::OptPath) => self.opt_path = !self.opt_path,
            (_, Id::OptShortcut) => self.opt_shortcut = !self.opt_shortcut,
            (_, Id::PathField) | (_, Id::LicenseText) => {}
            (_, Id::Browse) => self.browse(),
            (_, Id::OpenFolder) => platform::open_folder(Path::new(self.path.trim())),
            (Screen::Maintenance, Id::Repair) => {
                let v = self.receipt.as_ref().map(|r| r.version.clone());
                self.after_load(v, Mode::Repair);
            }
            (Screen::Maintenance, Id::Update) => self.after_load(None, Mode::Update),
            (Screen::Maintenance, Id::Uninstall) => self.go(Screen::ConfirmUninstall),
            (_, Id::Repair | Id::Update | Id::Uninstall) => {}
            (Screen::Language, Id::Next) => self.go(Screen::License),
            (Screen::License, Id::Back) => self.go(Screen::Language),
            (Screen::License, Id::Next) => {
                if matches!(self.manifest, Load::Failed(_)) {
                    self.load_manifest(None);
                }
                self.go(Screen::Components);
            }
            (Screen::Components, Id::Back) => self.go(Screen::License),
            (Screen::Components, Id::Next) => self.go(Screen::Location),
            (Screen::Location, Id::Back) => self.go(Screen::Components),
            (Screen::Location, Id::Next) => self.start_install(Mode::Install),
            (Screen::Progress, Id::Back) => self.cancel(),
            (Screen::Finish | Screen::Uninstalled | Screen::Maintenance, Id::Next) => {
                self.quit = true
            }
            (Screen::Failed, Id::Back) => {
                // Retry from the components page with a fresh manifest.
                if self.receipt.is_some() {
                    self.go(Screen::Maintenance);
                } else {
                    if !matches!(self.manifest, Load::Ready(_)) {
                        self.load_manifest(None);
                    }
                    self.go(Screen::Components);
                }
            }
            (Screen::Failed, Id::Next) => self.quit = true,
            (Screen::ConfirmUninstall, Id::Back) => {
                if self.receipt.is_some() {
                    self.go(Screen::Maintenance)
                } else {
                    self.quit = true
                }
            }
            (Screen::ConfirmUninstall, Id::Next) => self.run_uninstall(),
            _ => {}
        }
    }

    /// Repair and update need the right manifest first; they start once it
    /// arrives (see [`App::poll_pending`]).
    fn after_load(&mut self, version: Option<String>, mode: Mode) {
        if let Some(r) = &self.receipt {
            self.comps = r.components.iter().map(|c| (c.clone(), true)).collect();
            self.opt_path = r.extras.iter().any(|e| {
                matches!(
                    e,
                    crate::receipt::Extra::UserPath { .. } | crate::receipt::Extra::Symlink { .. }
                )
            });
            self.opt_shortcut = r
                .extras
                .iter()
                .any(|e| matches!(e, crate::receipt::Extra::Shortcut { .. }));
        }
        self.mode = mode;
        self.progress = ProgressView::default();
        self.go(Screen::Progress);
        self.manifest = Load::Idle;
        self.pending = Some(mode);
        self.load_manifest(version);
    }

    fn browse(&mut self) {
        if self.picking || self.ctx.is_none() {
            return;
        }
        self.picking = true;
        let tx = self.tx.clone();
        let start = PathBuf::from(self.path.trim());
        let title = self.strings.t("path.empty").to_string();
        std::thread::spawn(move || {
            let p = platform::pick_folder(&start, &title);
            let _ = tx.send(Event::Picked(p));
        });
    }

    // ---------------------------------------------------------------
    // Drawing
    // ---------------------------------------------------------------

    /// Renders the current page.
    pub fn draw(&mut self, cv: &mut Canvas, fonts: &mut Fonts, bg: &Background) {
        let splash = self.screen == Screen::Splash;
        bg.draw(cv, self.t, if splash { 1.0 } else { 0.55 });
        if splash {
            self.draw_splash(cv, fonts);
        } else {
            self.draw_sidebar(cv, fonts);
            match self.screen {
                Screen::Language => self.draw_language(cv, fonts),
                Screen::License => self.draw_license(cv, fonts),
                Screen::Components => self.draw_components(cv, fonts),
                Screen::Location => self.draw_location(cv, fonts),
                Screen::Progress => self.draw_progress(cv, fonts),
                Screen::Finish => self.draw_finish(cv, fonts),
                Screen::Failed => self.draw_failed(cv, fonts),
                Screen::Maintenance => self.draw_maintenance(cv, fonts),
                Screen::ConfirmUninstall => self.draw_confirm(cv, fonts),
                Screen::Uninstalled => self.draw_uninstalled(cv, fonts),
                Screen::Splash => {}
            }
            self.draw_buttons(cv, fonts);
        }
        if self.quit_armed.is_some() {
            let msg = self.strings.t("quit.confirm").to_string();
            let tw = fonts.measure(&msg, 14.0);
            let x = (W as f32 - tw) / 2.0 - 16.0;
            cv.rrect(
                x,
                18.0,
                tw + 32.0,
                34.0,
                17.0,
                Shader::SolidColor(rgb(0x000000, 0.75)),
            );
            cv.rrect_line(x, 18.0, tw + 32.0, 34.0, 17.0, 1.0, rgb(color::EMBER, 0.8));
            fonts.draw(cv, &msg, x + 16.0, 40.0, 14.0, rgb(color::TEXT, 1.0));
        }
    }

    fn draw_splash(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        let cx = W as f32 / 2.0;
        let rise = (self.t / 0.9).min(1.0);
        let ease = 1.0 - (1.0 - rise).powi(3);
        let pulse = 0.75 + 0.25 * (self.t * 2.2).sin();
        crate::art::mark(
            cv,
            cx,
            232.0 + (1.0 - ease) * 30.0,
            270.0,
            self.t,
            pulse * ease,
        );
        let word = "VALKYR";
        let ww = fonts.measure_spaced(word, 42.0, 16.0);
        fonts.draw_spaced(
            cv,
            word,
            cx - ww / 2.0,
            412.0,
            42.0,
            16.0,
            rgb(color::TEXT, ease),
        );
        // Thin ember rule under the word mark.
        let rule = 140.0 * ease;
        cv.rect(
            cx - rule / 2.0,
            428.0,
            rule,
            2.0,
            linear(
                cx - rule / 2.0,
                0.0,
                cx + rule / 2.0,
                0.0,
                &[
                    (0.0, rgb(color::EMBER, 0.0)),
                    (0.5, rgb(color::EMBER, 1.0)),
                    (1.0, rgb(color::EMBER, 0.0)),
                ],
            ),
        );
        let tag = self.strings.t("splash.tagline").to_string();
        centered(cv, fonts, &tag, cx, 458.0, 15.0, rgb(color::MUTED, ease));
        let status = if self.t > 1.2 {
            self.strings.t("splash.press").to_string()
        } else {
            let dots = ".".repeat(((self.t * 3.0) as usize % 3) + 1);
            format!("{}{dots}", self.strings.t("splash.loading"))
        };
        centered(cv, fonts, &status, cx, 528.0, 13.0, rgb(color::FROST, 0.8));
    }

    fn draw_sidebar(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        cv.rect(
            0.0,
            0.0,
            SIDEBAR,
            H as f32,
            linear(
                0.0,
                0.0,
                SIDEBAR,
                0.0,
                &[(0.0, rgb(0x060912, 0.72)), (1.0, rgb(0x0b1124, 0.55))],
            ),
        );
        cv.rect(
            SIDEBAR - 1.0,
            0.0,
            1.0,
            H as f32,
            Shader::SolidColor(rgb(color::LINE, 0.9)),
        );
        crate::art::mark(cv, SIDEBAR / 2.0, 86.0, 120.0, self.t, 0.6);
        let ww = fonts.measure_spaced("VALKYR", 20.0, 7.0);
        fonts.draw_spaced(
            cv,
            "VALKYR",
            SIDEBAR / 2.0 - ww / 2.0,
            166.0,
            20.0,
            7.0,
            rgb(color::TEXT, 1.0),
        );
        let steps: &[(&str, Screen)] = &[
            ("steps.language", Screen::Language),
            ("steps.license", Screen::License),
            ("steps.components", Screen::Components),
            ("steps.location", Screen::Location),
            ("steps.install", Screen::Progress),
            ("steps.done", Screen::Finish),
        ];
        let maint = matches!(
            self.screen,
            Screen::Maintenance | Screen::ConfirmUninstall | Screen::Uninstalled
        ) || self.mode != Mode::Install;
        if !maint {
            let cur = steps
                .iter()
                .position(|(_, s)| *s == self.screen)
                .unwrap_or(if self.screen == Screen::Failed { 4 } else { 0 });
            for (i, (key, _)) in steps.iter().enumerate() {
                let y = 214.0 + i as f32 * 36.0;
                let (dot, text) = match i.cmp(&cur) {
                    std::cmp::Ordering::Less => (color::FROST, color::MUTED),
                    std::cmp::Ordering::Equal => (color::EMBER, color::TEXT),
                    std::cmp::Ordering::Greater => (color::LINE, 0x6b7896),
                };
                if i == cur {
                    cv.rrect(
                        16.0,
                        y - 4.0,
                        SIDEBAR - 32.0,
                        30.0,
                        8.0,
                        Shader::SolidColor(rgb(color::EMBER, 0.10)),
                    );
                    cv.rect(
                        16.0,
                        y - 4.0,
                        3.0,
                        30.0,
                        Shader::SolidColor(rgb(color::EMBER, 1.0)),
                    );
                }
                if i < cur {
                    check(cv, 40.0, y + 11.0, 6.0, dot);
                } else {
                    cv.circle(40.0, y + 11.0, 5.0, Shader::SolidColor(rgb(dot, 1.0)));
                }
                let label = self.strings.t(key).to_string();
                fonts.draw(cv, &label, 58.0, y + 16.0, 14.0, rgb(text, 1.0));
            }
        }
        // Trust badge.
        let (label, c) = match &self.manifest {
            Load::Ready(l) if l.signed => (
                self.strings
                    .f("trust.signed", &[("version", &l.manifest.version)]),
                color::OK,
            ),
            Load::Ready(_) => (self.strings.t("trust.unsigned").to_string(), color::EMBER),
            _ => (String::new(), color::MUTED),
        };
        if !label.is_empty() {
            let lines = fonts.wrap(&label, 12.0, SIDEBAR - 52.0);
            let y0 = H as f32 - 22.0 - (lines.len() as f32 - 1.0) * 16.0;
            shield(cv, 26.0, y0 - 5.0, c);
            for (i, l) in lines.iter().enumerate() {
                fonts.draw(cv, l, 40.0, y0 + i as f32 * 16.0, 12.0, rgb(c, 0.95));
            }
            if crate::keys::dev_key_enabled() {
                let d = self.strings.t("trust.dev").to_string();
                fonts.draw(cv, &d, 40.0, y0 - 18.0, 11.0, rgb(color::DANGER, 1.0));
            }
        }
    }

    fn title(&self, cv: &mut Canvas, fonts: &mut Fonts, key: &str, args: &[(&str, &str)]) {
        let s = self.strings.f(key, args);
        fonts.draw_bold(cv, &s, X0, 76.0, 26.0, rgb(color::TEXT, 1.0));
        cv.rect(
            X0,
            90.0,
            44.0,
            3.0,
            Shader::SolidColor(rgb(color::EMBER, 1.0)),
        );
    }

    fn body(&self, cv: &mut Canvas, fonts: &mut Fonts, text: &str, y: f32) -> f32 {
        paragraph(
            cv,
            fonts,
            text,
            X0,
            y,
            CW,
            15.0,
            22.0,
            rgb(color::MUTED, 1.0),
        )
    }

    fn focus_ring(&self, cv: &mut Canvas, w: &Widget, r: f32) {
        if self.focus == Some(w.id) {
            cv.rrect_line(
                w.x - 3.0,
                w.y - 3.0,
                w.w + 6.0,
                w.h + 6.0,
                r + 3.0,
                2.0,
                rgb(color::EMBER, 1.0),
            );
        }
    }

    fn widget(&self, id: Id) -> Option<Widget> {
        self.widgets().into_iter().find(|w| w.id == id)
    }

    fn draw_language(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        self.title(cv, fonts, "lang.title", &[]);
        let body = self.strings.t("lang.body").to_string();
        self.body(cv, fonts, &body, 122.0);
        for (i, lang) in Lang::ALL.iter().enumerate() {
            let Some(w) = self.widget(Id::Lang(i)) else {
                continue;
            };
            let sel = i == self.lang_sel;
            let hover = self.hover == Some(w.id);
            card(cv, &w, sel, hover);
            self.focus_ring(cv, &w, 10.0);
            // Radio.
            let (rx, ry) = (w.x + 26.0, w.y + w.h / 2.0);
            cv.circle(
                rx,
                ry,
                9.0,
                Shader::SolidColor(rgb(if sel { color::EMBER } else { color::LINE }, 1.0)),
            );
            cv.circle(rx, ry, 7.0, Shader::SolidColor(rgb(color::PANEL, 1.0)));
            if sel {
                cv.circle(rx, ry, 4.5, Shader::SolidColor(rgb(color::EMBER, 1.0)));
            }
            let name = lang.native_name();
            let col = if fonts.covers_str(name) {
                color::TEXT
            } else {
                color::MUTED
            };
            let shown = if fonts.covers_str(name) {
                name
            } else {
                "Japanese"
            };
            fonts.draw(cv, shown, w.x + 50.0, w.y + 31.0, 18.0, rgb(col, 1.0));
            let code = lang.code().to_uppercase();
            let cw = fonts.measure(&code, 12.0);
            fonts.draw(
                cv,
                &code,
                w.x + w.w - 20.0 - cw,
                w.y + 29.0,
                12.0,
                rgb(color::MUTED, 1.0),
            );
        }
    }

    fn draw_license(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        self.title(cv, fonts, "license.title", &[]);
        let body = self.strings.t("license.body").to_string();
        self.body(cv, fonts, &body, 122.0);
        let Some(w) = self.widget(Id::LicenseText) else {
            return;
        };
        let lang = self.strings.lang;
        if self.license_lines.as_ref().map(|l| l.0) != Some(lang) {
            let lines = fonts.wrap(LICENSE_TEXT, 13.0, w.w - 44.0);
            self.license_lines = Some((lang, lines));
        }
        cv.rrect(
            w.x,
            w.y,
            w.w,
            w.h,
            10.0,
            Shader::SolidColor(rgb(0x070b17, 0.85)),
        );
        cv.rrect_line(w.x, w.y, w.w, w.h, 10.0, 1.0, rgb(color::LINE, 1.0));
        self.focus_ring(cv, &w, 10.0);
        let lines = self
            .license_lines
            .as_ref()
            .map(|l| l.1.clone())
            .unwrap_or_default();
        let lh = 19.0;
        let first = (self.license_scroll / lh).floor() as usize;
        let off = self.license_scroll - first as f32 * lh;
        let visible = ((w.h - 20.0) / lh) as usize;
        for (k, line) in lines.iter().skip(first).take(visible).enumerate() {
            let y = w.y + 24.0 + k as f32 * lh - off;
            if y > w.y + 12.0 && y < w.y + w.h - 4.0 {
                fonts.draw(cv, line, w.x + 18.0, y, 13.0, rgb(0xc9d1e3, 1.0));
            }
        }
        // Scroll bar.
        let total = lines.len() as f32 * lh;
        if total > w.h {
            let track_h = w.h - 20.0;
            let thumb = (track_h * w.h / total).max(24.0);
            let max = (total - 220.0).max(1.0);
            let ty = w.y + 10.0 + (track_h - thumb) * (self.license_scroll / max).min(1.0);
            cv.rrect(
                w.x + w.w - 12.0,
                w.y + 10.0,
                4.0,
                track_h,
                2.0,
                Shader::SolidColor(rgb(color::LINE, 0.8)),
            );
            cv.rrect(
                w.x + w.w - 12.0,
                ty,
                4.0,
                thumb,
                2.0,
                Shader::SolidColor(rgb(color::FROST, 0.9)),
            );
        }
        if let Some(a) = self.widget(Id::Accept) {
            self.focus_ring(cv, &a, 6.0);
            checkbox(
                cv,
                a.x + 4.0,
                a.y + 5.0,
                self.accepted,
                self.hover == Some(a.id),
            );
            let label = self.strings.t("license.accept").to_string();
            fonts.draw(
                cv,
                &label,
                a.x + 36.0,
                a.y + 21.0,
                15.0,
                rgb(color::TEXT, 1.0),
            );
        }
    }

    fn draw_components(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        self.title(cv, fonts, "comp.title", &[]);
        let body = self.strings.t("comp.body").to_string();
        self.body(cv, fonts, &body, 122.0);
        match &self.manifest {
            Load::Loading | Load::Idle => {
                let s = self.strings.t("comp.loading").to_string();
                spinner(cv, X0 + 12.0, 190.0, self.t);
                fonts.draw(cv, &s, X0 + 34.0, 195.0, 15.0, rgb(color::TEXT, 1.0));
                return;
            }
            Load::Failed(e) => {
                let s = self.strings.f("comp.unavailable", &[("error", e)]);
                paragraph(
                    cv,
                    fonts,
                    &s,
                    X0,
                    190.0,
                    CW,
                    14.0,
                    20.0,
                    rgb(color::DANGER, 1.0),
                );
                return;
            }
            Load::Ready(_) => {}
        }
        for (i, (c, on)) in self.comps.clone().iter().enumerate() {
            let Some(w) = self.widget(Id::Comp(i)) else {
                continue;
            };
            let hover = self.hover == Some(w.id);
            card(cv, &w, *on && c != "base", hover);
            self.focus_ring(cv, &w, 10.0);
            let name = self.strings.t(&format!("comp.{c}")).to_string();
            let desc = self.strings.t(&format!("comp.{c}.desc")).to_string();
            fonts.draw(
                cv,
                &name,
                w.x + 18.0,
                w.y + 22.0,
                15.0,
                rgb(color::TEXT, 1.0),
            );
            let d = fit(fonts, &desc, 12.5, w.w - 120.0);
            fonts.draw(cv, &d, w.x + 18.0, w.y + 40.0, 12.5, rgb(color::MUTED, 1.0));
            if c == "base" {
                let req = self.strings.t("comp.required").to_string();
                let rw = fonts.measure(&req, 11.0) + 18.0;
                cv.rrect(
                    w.x + w.w - rw - 16.0,
                    w.y + 14.0,
                    rw,
                    22.0,
                    11.0,
                    Shader::SolidColor(rgb(color::LINE, 1.0)),
                );
                fonts.draw(
                    cv,
                    &req,
                    w.x + w.w - rw - 7.0,
                    w.y + 29.0,
                    11.0,
                    rgb(color::MUTED, 1.0),
                );
            } else {
                toggle(cv, w.x + w.w - 64.0, w.y + 13.0, *on, self.t);
            }
        }
        let opt_y = self.widget(Id::OptPath).map_or(0.0, |w| w.y);
        let ot = self.strings.t("opt.title").to_string();
        fonts.draw(
            cv,
            &ot.to_uppercase(),
            X0,
            opt_y - 10.0,
            11.0,
            rgb(color::MUTED, 1.0),
        );
        let path_key = if cfg!(windows) {
            "opt.path"
        } else {
            "opt.links"
        };
        for (id, key, on) in [
            (Id::OptPath, path_key, self.opt_path),
            (Id::OptShortcut, "opt.shortcut", self.opt_shortcut),
        ] {
            let Some(w) = self.widget(id) else {
                continue;
            };
            self.focus_ring(cv, &w, 6.0);
            checkbox(cv, w.x + 2.0, w.y + 5.0, on, self.hover == Some(id));
            let label = fit(fonts, self.strings.t(key), 13.0, w.w - 40.0);
            fonts.draw(
                cv,
                &label,
                w.x + 32.0,
                w.y + 20.0,
                13.0,
                rgb(color::TEXT, 1.0),
            );
        }
        if let Load::Ready(l) = &self.manifest {
            let target = self
                .ctx
                .as_ref()
                .map(|c| c.target.clone())
                .unwrap_or_else(|| platform::current_target().to_string());
            let size = l.manifest.size_of(&target, &self.selected_components());
            let s = self.strings.f("comp.size", &[("size", &human_bytes(size))]);
            fonts.draw(cv, &s, X0, BTN_Y + 26.0, 13.0, rgb(color::MUTED, 1.0));
        }
    }

    fn draw_location(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        self.title(cv, fonts, "path.title", &[]);
        let body = self.strings.t("path.body").to_string();
        self.body(cv, fonts, &body, 122.0);
        let label = self.strings.t("path.label").to_string();
        fonts.draw(
            cv,
            &label.to_uppercase(),
            X0,
            176.0,
            11.0,
            rgb(color::MUTED, 1.0),
        );
        if let Some(w) = self.widget(Id::PathField) {
            let focused = self.focus == Some(w.id);
            cv.rrect(
                w.x,
                w.y,
                w.w,
                w.h,
                8.0,
                Shader::SolidColor(rgb(0x070b17, 0.9)),
            );
            cv.rrect_line(
                w.x,
                w.y,
                w.w,
                w.h,
                8.0,
                if focused { 2.0 } else { 1.0 },
                rgb(if focused { color::EMBER } else { color::LINE }, 1.0),
            );
            // Folder glyph.
            folder(cv, w.x + 14.0, w.y + 14.0, color::FROST);
            let inner = w.w - 56.0;
            let before: String = self.path.chars().take(self.cursor).collect();
            let full_w = fonts.measure(&self.path, 14.0);
            let cur_x = fonts.measure(&before, 14.0);
            // Scroll so the caret stays visible.
            let shift = (cur_x - inner + 8.0)
                .max(0.0)
                .min((full_w - inner + 8.0).max(0.0));
            let shown = clip_left(fonts, &self.path, 14.0, shift);
            let text_x = w.x + 44.0;
            let visible = fit(fonts, &shown.0, 14.0, inner);
            if self.path.is_empty() {
                let ph = self.strings.t("path.empty").to_string();
                fonts.draw(cv, &ph, text_x, w.y + 27.0, 14.0, rgb(color::MUTED, 0.8));
            } else {
                fonts.draw(
                    cv,
                    &visible,
                    text_x,
                    w.y + 27.0,
                    14.0,
                    rgb(color::TEXT, 1.0),
                );
            }
            if focused && (self.t * 2.0).fract() < 0.6 {
                let cx = text_x + cur_x - shown.1;
                cv.rect(
                    cx,
                    w.y + 11.0,
                    1.5,
                    22.0,
                    Shader::SolidColor(rgb(color::EMBER, 1.0)),
                );
            }
        }
        if let Some(w) = self.widget(Id::Browse) {
            let label = self.strings.t("nav.browse").to_string();
            button(
                cv,
                fonts,
                &w,
                &label,
                false,
                self.hover == Some(w.id),
                w.enabled,
            );
            self.focus_ring(cv, &w, 8.0);
        }
        // What will happen.
        let dir = PathBuf::from(self.path.trim());
        let mut y = 268.0;
        let target = platform::current_target();
        if let Load::Ready(l) = &self.manifest {
            let size = l.manifest.size_of(target, &self.selected_components());
            let s = self.strings.f("comp.size", &[("size", &human_bytes(size))]);
            bullet(cv, fonts, &s, y);
            y += 26.0;
        }
        let comps: Vec<String> = self
            .comps
            .iter()
            .filter(|(c, on)| *on && c != "base")
            .map(|(c, _)| self.strings.t(&format!("comp.{c}")).to_string())
            .collect();
        if !comps.is_empty() {
            bullet(cv, fonts, &comps.join(", "), y);
            y += 26.0;
        }
        let d = fit(
            fonts,
            &dir.join("bin").display().to_string(),
            13.0,
            CW - 30.0,
        );
        bullet(cv, fonts, &d, y);
    }

    fn draw_progress(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        let key = match self.mode {
            Mode::Install => "progress.title",
            Mode::Repair => "maint.repair",
            Mode::Update => "maint.update",
            Mode::Uninstall => "maint.uninstall",
        };
        self.title(cv, fonts, key, &[]);
        let p = &self.progress;
        let total_files = p.files.len().max(1);
        let cur = p.current.map_or(0, |c| c + 1);
        let line = if p.finishing {
            self.strings.t("progress.finishing").to_string()
        } else if let Some(i) = p.current {
            format!(
                "{}  {}",
                self.strings.f(
                    "progress.file",
                    &[("n", &cur.to_string()), ("total", &total_files.to_string())]
                ),
                p.files[i].0
            )
        } else if self.mode == Mode::Uninstall {
            String::new()
        } else {
            self.strings.t("comp.loading").to_string()
        };
        let line = fit(fonts, &line, 14.0, CW);
        fonts.draw(cv, &line, X0, 130.0, 14.0, rgb(color::TEXT, 1.0));
        // Overall bar.
        let frac = if p.total > 0 {
            (p.done as f32 / p.total as f32).min(1.0)
        } else {
            0.0
        };
        let (bx, by, bw, bh) = (X0, 146.0, CW, 12.0);
        cv.rrect(
            bx,
            by,
            bw,
            bh,
            6.0,
            Shader::SolidColor(rgb(color::LINE, 0.9)),
        );
        if frac > 0.0 {
            let fw = (bw * frac).max(bh);
            cv.rrect(
                bx,
                by,
                fw,
                bh,
                6.0,
                linear(
                    bx,
                    0.0,
                    bx + bw,
                    0.0,
                    &[(0.0, rgb(color::FROST, 1.0)), (1.0, rgb(color::EMBER, 1.0))],
                ),
            );
            // Moving sheen.
            let sx = bx + ((self.t * 0.8).fract() * fw);
            cv.fill(
                crate::gfx::rrect_path(bx, by, fw, bh, 6.0),
                linear(
                    sx - 40.0,
                    0.0,
                    sx + 40.0,
                    0.0,
                    &[
                        (0.0, rgb(0xffffff, 0.0)),
                        (0.5, rgb(0xffffff, 0.35)),
                        (1.0, rgb(0xffffff, 0.0)),
                    ],
                ),
            );
        }
        let amount = format!(
            "{} / {}  ({:.0}%)",
            human_bytes(p.done),
            human_bytes(p.total),
            frac * 100.0
        );
        fonts.draw(cv, &amount, X0, 182.0, 13.0, rgb(color::MUTED, 1.0));
        let speed = self.strings.f(
            "progress.speed",
            &[("speed", &human_bytes(p.speed.max(0.0) as u64))],
        );
        let sw = fonts.measure(&speed, 13.0);
        fonts.draw(
            cv,
            &speed,
            X0 + CW - sw,
            182.0,
            13.0,
            rgb(color::FROST, 1.0),
        );
        // Per file steps: the last few.
        let list_y = 200.0;
        cv.rrect(
            X0,
            list_y,
            CW,
            270.0,
            10.0,
            Shader::SolidColor(rgb(0x070b17, 0.7)),
        );
        cv.rrect_line(X0, list_y, CW, 270.0, 10.0, 1.0, rgb(color::LINE, 1.0));
        let mut rows: Vec<(String, u64, Option<Outcome>, bool)> = p
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.0.clone(), f.1, f.2, Some(i) == p.current))
            .collect();
        rows.extend(
            p.removed
                .iter()
                .map(|r| (r.clone(), 0, Some(Outcome::Removed), false)),
        );
        let show = 10usize;
        let start = rows.len().saturating_sub(show);
        for (k, (path, size, outcome, active)) in rows.iter().skip(start).enumerate() {
            let y = list_y + 26.0 + k as f32 * 24.5;
            let (status, c) = match outcome {
                Some(Outcome::Fetched) => (self.strings.t("progress.verified"), color::OK),
                Some(Outcome::Unchanged) => (self.strings.t("progress.unchanged"), color::FROST),
                Some(Outcome::Removed) => (self.strings.t("progress.removed"), color::MUTED),
                None => (self.strings.t("progress.downloading"), color::EMBER),
            };
            let status = status.to_string();
            match outcome {
                Some(Outcome::Removed) => cv.rect(
                    X0 + 14.0,
                    y - 5.0,
                    10.0,
                    2.0,
                    Shader::SolidColor(rgb(c, 1.0)),
                ),
                Some(_) => check(cv, X0 + 19.0, y - 4.0, 5.5, c),
                None => spinner(cv, X0 + 19.0, y - 4.0, self.t),
            }
            let pc = if *active { color::TEXT } else { 0xc9d1e3 };
            let pth = fit(fonts, path, 13.0, CW - 250.0);
            fonts.draw(cv, &pth, X0 + 36.0, y, 13.0, rgb(pc, 1.0));
            if *size > 0 {
                let sz = human_bytes(*size);
                fonts.draw(cv, &sz, X0 + CW - 210.0, y, 12.0, rgb(color::MUTED, 1.0));
            }
            let sw = fonts.measure(&status, 12.0);
            fonts.draw(cv, &status, X0 + CW - 18.0 - sw, y, 12.0, rgb(c, 1.0));
        }
    }

    fn draw_finish(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        badge(cv, X0 + 28.0, 150.0, color::OK, self.t);
        let title = self.strings.t("finish.title").to_string();
        fonts.draw_bold(cv, &title, X0 + 70.0, 160.0, 26.0, rgb(color::TEXT, 1.0));
        let signed = matches!(&self.manifest, Load::Ready(l) if l.signed);
        let key = if signed {
            "finish.body"
        } else {
            "finish.body.unsigned"
        };
        let body = self
            .strings
            .f(key, &[("n", &self.installed_files.to_string())]);
        let mut y = paragraph(
            cv,
            fonts,
            &body,
            X0,
            212.0,
            CW,
            15.0,
            22.0,
            rgb(color::MUTED, 1.0),
        );
        y += 12.0;
        let dir = fit(fonts, self.path.trim(), 13.0, CW - 30.0);
        bullet(cv, fonts, &dir, y);
        y += 26.0;
        if let Some(r) = &self.receipt {
            let line = format!("valkyr {}  ({})", r.version, r.target);
            bullet(cv, fonts, &line, y);
            y += 26.0;
        }
        for w in self.warnings.clone() {
            y = paragraph(
                cv,
                fonts,
                &w,
                X0,
                y + 4.0,
                CW,
                13.0,
                18.0,
                rgb(color::EMBER, 1.0),
            );
        }
    }

    fn draw_failed(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        badge(cv, X0 + 28.0, 150.0, color::DANGER, self.t);
        let title = self.strings.t("error.title").to_string();
        fonts.draw_bold(cv, &title, X0 + 70.0, 160.0, 24.0, rgb(color::TEXT, 1.0));
        let body = self.strings.t("error.body").to_string();
        let y = paragraph(
            cv,
            fonts,
            &body,
            X0,
            212.0,
            CW,
            15.0,
            22.0,
            rgb(color::MUTED, 1.0),
        );
        cv.rrect(
            X0,
            y + 6.0,
            CW,
            120.0,
            10.0,
            Shader::SolidColor(rgb(0x1a0b12, 0.8)),
        );
        cv.rrect_line(X0, y + 6.0, CW, 120.0, 10.0, 1.0, rgb(color::DANGER, 0.6));
        let e = self.error.clone();
        paragraph(
            cv,
            fonts,
            &e,
            X0 + 16.0,
            y + 32.0,
            CW - 32.0,
            13.0,
            19.0,
            rgb(0xffc9c9, 1.0),
        );
    }

    fn draw_maintenance(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        let version = self
            .receipt
            .as_ref()
            .map(|r| r.version.clone())
            .unwrap_or_default();
        self.title(cv, fonts, "maint.title", &[("version", &version)]);
        let body = self.strings.t("maint.body").to_string();
        self.body(cv, fonts, &body, 122.0);
        for (id, key, icon) in [
            (Id::Repair, "maint.repair", 0),
            (Id::Update, "maint.update", 1),
            (Id::Uninstall, "maint.uninstall", 2),
        ] {
            let Some(w) = self.widget(id) else {
                continue;
            };
            let hover = self.hover == Some(id);
            card(cv, &w, false, hover && w.enabled);
            self.focus_ring(cv, &w, 10.0);
            let ic = match icon {
                0 => color::FROST,
                1 => color::OK,
                _ => color::DANGER,
            };
            cv.circle(
                w.x + 34.0,
                w.y + w.h / 2.0,
                16.0,
                Shader::SolidColor(rgb(ic, 0.15)),
            );
            match icon {
                0 => check(cv, w.x + 34.0, w.y + w.h / 2.0, 7.0, ic),
                1 => arrow_up(cv, w.x + 34.0, w.y + w.h / 2.0, ic),
                _ => cv.rect(
                    w.x + 27.0,
                    w.y + w.h / 2.0 - 1.5,
                    14.0,
                    3.0,
                    Shader::SolidColor(rgb(ic, 1.0)),
                ),
            }
            let a = if w.enabled { 1.0 } else { 0.5 };
            let name = self.strings.t(key).to_string();
            fonts.draw(cv, &name, w.x + 64.0, w.y + 30.0, 16.0, rgb(color::TEXT, a));
            let desc = if id == Id::Update {
                match &self.update {
                    Load::Idle | Load::Loading => {
                        self.strings.t("maint.update.checking").to_string()
                    }
                    Load::Ready(Some(v)) => {
                        self.strings.f("maint.update.available", &[("version", v)])
                    }
                    Load::Ready(None) => self.strings.t("maint.update.none").to_string(),
                    Load::Failed(_) => self.strings.t("maint.update.failed").to_string(),
                }
            } else {
                self.strings.t(&format!("{key}.desc")).to_string()
            };
            let d = fit(fonts, &desc, 13.0, w.w - 90.0);
            fonts.draw(cv, &d, w.x + 64.0, w.y + 52.0, 13.0, rgb(color::MUTED, a));
        }
    }

    fn draw_confirm(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        self.title(cv, fonts, "uninstall.title", &[]);
        let n = self.receipt.as_ref().map_or(0, |r| r.files.len());
        let body = self.strings.f("uninstall.body", &[("n", &n.to_string())]);
        let y = self.body(cv, fonts, &body, 122.0);
        let dir = fit(fonts, self.path.trim(), 13.0, CW - 30.0);
        bullet(cv, fonts, &dir, y + 16.0);
    }

    fn draw_uninstalled(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        badge(cv, X0 + 28.0, 150.0, color::FROST, self.t);
        let title = self.strings.t("uninstall.done.title").to_string();
        fonts.draw_bold(cv, &title, X0 + 70.0, 160.0, 26.0, rgb(color::TEXT, 1.0));
        let body = self.strings.f(
            "uninstall.done.body",
            &[("n", &self.removed_count.to_string())],
        );
        paragraph(
            cv,
            fonts,
            &body,
            X0,
            212.0,
            CW,
            15.0,
            22.0,
            rgb(color::MUTED, 1.0),
        );
    }

    fn draw_buttons(&mut self, cv: &mut Canvas, fonts: &mut Fonts) {
        for w in self.widgets() {
            let (label, primary) = match (self.screen, w.id) {
                (Screen::Progress, Id::Back) => ("nav.cancel", false),
                (Screen::Failed, Id::Back) => ("nav.retry", false),
                (_, Id::Back) => ("nav.back", false),
                (Screen::Location, Id::Next) => ("nav.install", true),
                (Screen::ConfirmUninstall, Id::Next) => ("uninstall.confirm", true),
                (
                    Screen::Finish | Screen::Failed | Screen::Uninstalled | Screen::Maintenance,
                    Id::Next,
                ) => ("nav.close", true),
                (_, Id::Next) => ("nav.next", true),
                (_, Id::OpenFolder) => ("finish.open", false),
                _ => continue,
            };
            let text = self.strings.t(label).to_string();
            let danger = self.screen == Screen::ConfirmUninstall && w.id == Id::Next;
            if danger {
                cv.rrect(
                    w.x,
                    w.y,
                    w.w,
                    w.h,
                    8.0,
                    Shader::SolidColor(rgb(color::DANGER, 0.9)),
                );
                centered(
                    cv,
                    fonts,
                    &text,
                    w.x + w.w / 2.0,
                    w.y + 26.0,
                    15.0,
                    rgb(0x1a0b12, 1.0),
                );
            } else {
                button(
                    cv,
                    fonts,
                    &w,
                    &text,
                    primary,
                    self.hover == Some(w.id),
                    w.enabled,
                );
            }
            self.focus_ring(cv, &w, 8.0);
        }
    }

    /// Screenshot hook: fills the progress page with sample data.
    pub fn demo_progress(
        &mut self,
        files: &[(&str, u64, Option<Outcome>)],
        current: usize,
        done: u64,
        total: u64,
        speed: f64,
    ) {
        self.progress = ProgressView {
            files: files
                .iter()
                .map(|(p, s, o)| (p.to_string(), *s, *o))
                .collect(),
            removed: Vec::new(),
            current: Some(current),
            done,
            total,
            samples: Vec::new(),
            speed,
            finishing: false,
        };
        self.screen = Screen::Progress;
        self.focus = Some(Id::Back);
    }

    /// Screenshot hook: sets the license acceptance, existing receipt,
    /// update state and finish counters.
    pub fn demo_state(
        &mut self,
        accepted: bool,
        receipt: Option<Receipt>,
        update: Option<String>,
        installed: usize,
    ) {
        self.accepted = accepted;
        self.receipt = receipt;
        self.update = Load::Ready(update);
        self.installed_files = installed;
    }

    /// Screenshot hook: moves focus.
    pub fn demo_focus(&mut self, id: Option<Id>) {
        self.focus = id;
    }
}

fn latest_version(ctx: &Context) -> Result<String, String> {
    if !ctx.online {
        return Err("offline".into());
    }
    #[cfg(feature = "net")]
    {
        crate::source::GithubSource::new().latest_version()
    }
    #[cfg(not(feature = "net"))]
    {
        Err("built without network support".into())
    }
}

// -------------------------------------------------------------------
// Widget painters
// -------------------------------------------------------------------

fn centered(
    cv: &mut Canvas,
    fonts: &mut Fonts,
    s: &str,
    cx: f32,
    y: f32,
    px: f32,
    c: tiny_skia::Color,
) {
    let w = fonts.measure(s, px);
    fonts.draw(cv, s, cx - w / 2.0, y, px, c);
}

#[allow(clippy::too_many_arguments)]
fn paragraph(
    cv: &mut Canvas,
    fonts: &mut Fonts,
    s: &str,
    x: f32,
    y: f32,
    w: f32,
    px: f32,
    lh: f32,
    c: tiny_skia::Color,
) -> f32 {
    let lines = fonts.wrap(s, px, w);
    for (i, l) in lines.iter().enumerate() {
        fonts.draw(cv, l, x, y + i as f32 * lh, px, c);
    }
    y + lines.len() as f32 * lh
}

/// Shortens text with an ellipsis to fit a width.
fn fit(fonts: &mut Fonts, s: &str, px: f32, max_w: f32) -> String {
    if fonts.measure(s, px) <= max_w {
        return s.to_string();
    }
    let mut out: Vec<char> = s.chars().collect();
    while !out.is_empty() {
        out.pop();
        let cand: String = out.iter().collect::<String>() + "...";
        if fonts.measure(&cand, px) <= max_w {
            return cand;
        }
    }
    String::new()
}

/// Drops leading characters worth `shift` pixels; returns the rest and
/// the width actually dropped.
fn clip_left(fonts: &mut Fonts, s: &str, px: f32, shift: f32) -> (String, f32) {
    let mut dropped = 0.0;
    let mut chars = s.chars();
    let mut buf = [0u8; 4];
    while dropped < shift {
        let Some(c) = chars.next() else {
            break;
        };
        dropped += fonts.measure(c.encode_utf8(&mut buf), px);
    }
    (chars.collect(), dropped)
}

fn card(cv: &mut Canvas, w: &Widget, selected: bool, hover: bool) {
    let fill = if selected {
        rgb(0x1b2546, 0.92)
    } else if hover {
        rgb(0x172040, 0.9)
    } else {
        rgb(color::PANEL, 0.82)
    };
    cv.rrect(w.x, w.y, w.w, w.h, 10.0, Shader::SolidColor(fill));
    let border = if selected {
        rgb(color::FROST, 0.8)
    } else {
        rgb(color::LINE, 1.0)
    };
    cv.rrect_line(w.x, w.y, w.w, w.h, 10.0, 1.0, border);
    if selected {
        // Angled corner notch, part of the brand language.
        cv.fill(
            poly(&[
                (w.x + w.w - 18.0, w.y),
                (w.x + w.w - 6.0, w.y),
                (w.x + w.w, w.y + 6.0),
                (w.x + w.w, w.y + 18.0),
            ]),
            Shader::SolidColor(rgb(color::EMBER, 0.9)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn button(
    cv: &mut Canvas,
    fonts: &mut Fonts,
    w: &Widget,
    label: &str,
    primary: bool,
    hover: bool,
    enabled: bool,
) {
    let a = if enabled { 1.0 } else { 0.4 };
    if primary {
        let (c0, c1) = if hover && enabled {
            (0xffd27f, 0xffa94d)
        } else {
            (color::EMBER, 0xf29a3a)
        };
        cv.rrect(
            w.x,
            w.y,
            w.w,
            w.h,
            8.0,
            linear(
                w.x,
                w.y,
                w.x,
                w.y + w.h,
                &[(0.0, rgb(c0, a)), (1.0, rgb(c1, a))],
            ),
        );
        centered(
            cv,
            fonts,
            label,
            w.x + w.w / 2.0,
            w.y + 26.0,
            15.0,
            rgb(0x1a1206, a),
        );
    } else {
        let fill = if hover && enabled { 0x1d2747 } else { 0x131a33 };
        cv.rrect(w.x, w.y, w.w, w.h, 8.0, Shader::SolidColor(rgb(fill, 0.95)));
        cv.rrect_line(w.x, w.y, w.w, w.h, 8.0, 1.0, rgb(color::LINE, a));
        centered(
            cv,
            fonts,
            label,
            w.x + w.w / 2.0,
            w.y + 26.0,
            15.0,
            rgb(color::TEXT, a),
        );
    }
}

fn toggle(cv: &mut Canvas, x: f32, y: f32, on: bool, _t: f32) {
    let (w, h) = (46.0, 24.0);
    if on {
        cv.rrect(
            x,
            y,
            w,
            h,
            h / 2.0,
            linear(
                x,
                0.0,
                x + w,
                0.0,
                &[(0.0, rgb(color::FROST, 1.0)), (1.0, rgb(color::EMBER, 1.0))],
            ),
        );
    } else {
        cv.rrect(
            x,
            y,
            w,
            h,
            h / 2.0,
            Shader::SolidColor(rgb(color::LINE, 1.0)),
        );
    }
    let kx = if on { x + w - h / 2.0 } else { x + h / 2.0 };
    cv.circle(
        kx,
        y + h / 2.0,
        h / 2.0 - 3.0,
        Shader::SolidColor(rgb(if on { 0x0b1020 } else { color::MUTED }, 1.0)),
    );
}

fn checkbox(cv: &mut Canvas, x: f32, y: f32, on: bool, hover: bool) {
    let s = 20.0;
    if on {
        cv.rrect(x, y, s, s, 5.0, Shader::SolidColor(rgb(color::EMBER, 1.0)));
        let p = [
            (x + 4.5, y + 10.5),
            (x + 8.5, y + 14.5),
            (x + 15.5, y + 6.0),
        ];
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(p[0].0, p[0].1);
        pb.line_to(p[1].0, p[1].1);
        pb.line_to(p[2].0, p[2].1);
        cv.stroke(pb.finish(), 2.4, rgb(0x1a1206, 1.0));
    } else {
        cv.rrect(x, y, s, s, 5.0, Shader::SolidColor(rgb(0x070b17, 1.0)));
        cv.rrect_line(
            x,
            y,
            s,
            s,
            5.0,
            1.5,
            rgb(if hover { color::FROST } else { color::MUTED }, 1.0),
        );
    }
}

fn check(cv: &mut Canvas, cx: f32, cy: f32, r: f32, c: u32) {
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(cx - r, cy);
    pb.line_to(cx - r * 0.3, cy + r * 0.7);
    pb.line_to(cx + r, cy - r * 0.7);
    cv.stroke(pb.finish(), 2.2, rgb(c, 1.0));
}

fn arrow_up(cv: &mut Canvas, cx: f32, cy: f32, c: u32) {
    cv.fill(
        poly(&[
            (cx, cy - 8.0),
            (cx + 7.0, cy),
            (cx + 2.5, cy),
            (cx + 2.5, cy + 8.0),
            (cx - 2.5, cy + 8.0),
            (cx - 2.5, cy),
            (cx - 7.0, cy),
        ]),
        Shader::SolidColor(rgb(c, 1.0)),
    );
}

fn spinner(cv: &mut Canvas, cx: f32, cy: f32, t: f32) {
    for i in 0..8 {
        let a = (i as f32 / 8.0) * std::f32::consts::TAU + t * 5.0;
        let alpha = (i as f32 + 1.0) / 8.0;
        cv.circle(
            cx + a.cos() * 6.0,
            cy + a.sin() * 6.0,
            1.6,
            Shader::SolidColor(rgb(color::EMBER, alpha)),
        );
    }
}

fn badge(cv: &mut Canvas, cx: f32, cy: f32, c: u32, t: f32) {
    let pulse = 1.0 + 0.05 * (t * 3.0).sin();
    cv.circle(cx, cy, 26.0 * pulse, Shader::SolidColor(rgb(c, 0.15)));
    cv.circle(cx, cy, 19.0, Shader::SolidColor(rgb(c, 0.9)));
    if c == color::DANGER {
        cv.rect(
            cx - 2.0,
            cy - 10.0,
            4.0,
            12.0,
            Shader::SolidColor(rgb(0x1a0b12, 1.0)),
        );
        cv.rect(
            cx - 2.0,
            cy + 5.0,
            4.0,
            4.0,
            Shader::SolidColor(rgb(0x1a0b12, 1.0)),
        );
    } else {
        check(cv, cx, cy, 8.0, 0x0b1020);
    }
}

fn shield(cv: &mut Canvas, cx: f32, cy: f32, c: u32) {
    cv.fill(
        poly(&[
            (cx, cy - 7.0),
            (cx + 6.0, cy - 4.5),
            (cx + 5.0, cy + 3.0),
            (cx, cy + 7.0),
            (cx - 5.0, cy + 3.0),
            (cx - 6.0, cy - 4.5),
        ]),
        Shader::SolidColor(rgb(c, 0.95)),
    );
}

fn folder(cv: &mut Canvas, x: f32, y: f32, c: u32) {
    cv.rrect(x, y + 2.0, 8.0, 4.0, 1.5, Shader::SolidColor(rgb(c, 0.9)));
    cv.rrect(x, y + 4.0, 18.0, 12.0, 2.0, Shader::SolidColor(rgb(c, 0.9)));
}

fn bullet(cv: &mut Canvas, fonts: &mut Fonts, s: &str, y: f32) {
    cv.fill(
        poly(&[
            (X0 + 4.0, y - 9.0),
            (X0 + 9.0, y - 4.5),
            (X0 + 4.0, y),
            (X0 - 1.0, y - 4.5),
        ]),
        Shader::SolidColor(rgb(color::EMBER, 1.0)),
    );
    fonts.draw(cv, s, X0 + 20.0, y, 13.0, rgb(0xc9d1e3, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new(Lang::En, PathBuf::from("/nonexistent/valkyr-test"), None);
        a.set_manifest(Loaded {
            manifest: crate::demo::manifest(),
            signed: true,
        });
        a
    }

    #[test]
    fn keyboard_walks_the_install_flow() {
        let mut a = app();
        a.input(Input::Key(Key::Enter, false));
        assert_eq!(a.screen, Screen::Language);
        a.input(Input::Key(Key::Down, false));
        assert_eq!(a.strings.lang, Lang::Pt);
        a.input(Input::Key(Key::Up, false));
        a.input(Input::Key(Key::Enter, false));
        assert_eq!(a.screen, Screen::License);
        // Next is disabled until the license is accepted.
        a.input(Input::Key(Key::Enter, false));
        a.input(Input::Key(Key::Space, false));
        assert!(a.accepted);
        a.input(Input::Key(Key::Enter, false));
        assert_eq!(a.screen, Screen::Components);
        let before = a.comps.iter().filter(|c| c.1).count();
        a.input(Input::Key(Key::Space, false));
        assert_eq!(a.comps.iter().filter(|c| c.1).count(), before - 1);
        a.input(Input::Key(Key::Escape, false));
        assert_eq!(a.screen, Screen::License);
        a.input(Input::Key(Key::Tab, true));
        a.input(Input::Key(Key::Tab, false));
        a.input(Input::Key(Key::Escape, false));
        assert_eq!(a.screen, Screen::Language);
        a.input(Input::Key(Key::Escape, false));
        assert!(!a.quit);
        a.input(Input::Key(Key::Escape, false));
        assert!(a.quit);
    }

    #[test]
    fn path_field_edits() {
        let mut a = app();
        a.go(Screen::Location);
        a.path.clear();
        a.cursor = 0;
        for c in "/opt/vk".chars() {
            a.input(Input::Char(c));
        }
        a.input(Input::Key(Key::Left, false));
        a.input(Input::Key(Key::Backspace, false));
        a.input(Input::Key(Key::Home, false));
        a.input(Input::Key(Key::Delete, false));
        assert_eq!(a.path, "opt/k");
        a.input(Input::Key(Key::Space, false));
        assert_eq!(a.path, "opt/k");
    }

    #[test]
    fn every_screen_renders() {
        let mut a = app();
        let mut cv = Canvas::new(W, H);
        let mut fonts = Fonts::new();
        let bg = Background::new(W, H);
        for s in [
            Screen::Splash,
            Screen::Language,
            Screen::License,
            Screen::Components,
            Screen::Location,
            Screen::Progress,
            Screen::Finish,
            Screen::Failed,
            Screen::Maintenance,
            Screen::ConfirmUninstall,
            Screen::Uninstalled,
        ] {
            a.go(s);
            a.draw(&mut cv, &mut fonts, &bg);
        }
    }
}
