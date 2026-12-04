//! `valkyr-installer`: the window frontend and the command line.
//!
//! ```text
//! valkyr-installer                      open the installer window
//! valkyr-installer --quiet [--components server,cli,sdk] [--dir DIR]
//! valkyr-installer --repair|--update|--uninstall [--quiet] [--dir DIR]
//! valkyr-installer --check-update
//! valkyr-installer --payload DIR        install from a local payload folder
//! valkyr-installer --screenshot DIR     render every page to PNG and exit
//! valkyr-installer --icons DIR          write the app icon PNGs and .ico
//! valkyr-installer keygen               print a new ed25519 key pair
//! valkyr-installer sign --key FILE manifest.json
//! ```

// The only unsafe code is the Windows icon call in `win_icon`.
#![deny(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;
use valkyr_installer::art::{self, Background};
use valkyr_installer::engine::{self, InstallOptions, Outcome, Progress};
use valkyr_installer::gfx::{Canvas, Fonts};
use valkyr_installer::i18n::{self, Lang};
use valkyr_installer::manifest::{verify_manifest, Manifest};
use valkyr_installer::platform::{self, human_bytes, Integration};
use valkyr_installer::receipt::{Receipt, ReceiptFile, RECEIPT_NAME};
use valkyr_installer::source::{self, DirSource, Source};
use valkyr_installer::ui::{App, Context, Id, Input, Key, Loaded, Screen, H, W};
use valkyr_installer::{keys, png};

const USAGE: &str =
    "valkyr-installer: install, repair, update or remove valkyr (per user, no admin)

usage:
  valkyr-installer [--dir DIR] [--lang en|pt|es|ja]
      open the installer window
  valkyr-installer --quiet [--components server,cli,sdk] [--dir DIR] [--no-path] [--no-shortcut]
      [--no-uninstall-entry]
      install without a window
  valkyr-installer --repair | --update | --uninstall [--quiet] [--dir DIR]
      maintain an existing install (window unless --quiet)
  valkyr-installer --check-update [--dir DIR]
      print the installed and the latest version
  options:
    --payload DIR       read manifest.json and payload files from DIR instead of GitHub
    --allow-unsigned    accept an unsigned manifest when this build has no release key
  valkyr-installer --screenshot DIR      render every page to PNG and exit
  valkyr-installer --icons DIR           write icon PNGs and valkyr.ico
  valkyr-installer --msi-art DIR         write the MSI dialog bitmaps
  valkyr-installer keygen                print a new ed25519 key pair (hex)
  valkyr-installer sign --key FILE MANIFEST   write MANIFEST.sig
";

#[derive(Default)]
struct Args {
    flags: Vec<(String, Option<String>)>,
    positional: Vec<String>,
}

const VALUED: &[&str] = &[
    "dir",
    "payload",
    "lang",
    "components",
    "screenshot",
    "icons",
    "msi-art",
    "key",
];

impl Args {
    fn parse() -> Result<Args, String> {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(s) = it.next() {
            if let Some(name) = s.strip_prefix("--") {
                if let Some((k, v)) = name.split_once('=') {
                    a.flags.push((k.into(), Some(v.into())));
                } else if VALUED.contains(&name) {
                    let v = it.next().ok_or(format!("--{name} needs a value"))?;
                    a.flags.push((name.into(), Some(v)));
                } else {
                    a.flags.push((name.into(), None));
                }
            } else {
                a.positional.push(s);
            }
        }
        Ok(a)
    }

    fn has(&self, k: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == k)
    }

    fn get(&self, k: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(n, _)| n == k)
            .and_then(|(_, v)| v.as_deref())
    }
}

fn main() {
    let args = match Args::parse() {
        Ok(a) => a,
        Err(e) => fail(&e),
    };
    if args.has("help") || args.has("h") {
        print!("{USAGE}");
        return;
    }
    if args.has("version") {
        println!("valkyr-installer {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let r = match args.positional.first().map(String::as_str) {
        Some("keygen") => keygen(),
        Some("sign") => sign(&args),
        Some(other) => Err(format!("unknown command {other}\n\n{USAGE}")),
        None => run(&args),
    };
    if let Err(e) = r {
        fail(&e);
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("valkyr-installer: {msg}");
    std::process::exit(1);
}

fn keygen() -> Result<(), String> {
    let (secret, public) = keys::generate()?;
    println!("# secret seed: store it as the VALKYR_SIGNING_KEY secret, never commit it");
    println!("secret {secret}");
    println!("# public key: installer/keys/release.pub or the VALKYR_RELEASE_PUBKEY variable");
    println!("public {public}");
    Ok(())
}

fn sign(args: &Args) -> Result<(), String> {
    let key_file = args.get("key").ok_or("sign needs --key FILE")?;
    let manifest = args
        .positional
        .get(1)
        .ok_or("sign needs the manifest path")?;
    let text = std::fs::read_to_string(key_file).map_err(|e| format!("{key_file}: {e}"))?;
    let key = keys::parse_secret(&text).ok_or("the key file must hold a 64 hex digit seed")?;
    let bytes = std::fs::read(manifest).map_err(|e| format!("{manifest}: {e}"))?;
    let sig = keys::sign_hex(&key, &bytes);
    let out = format!("{manifest}.sig");
    std::fs::write(&out, format!("{sig}\n")).map_err(|e| format!("{out}: {e}"))?;
    println!(
        "wrote {out} (public key {})",
        valkyr_installer::hex::encode(key.verifying_key().as_bytes())
    );
    Ok(())
}

fn install_dir(args: &Args) -> PathBuf {
    if let Some(d) = args.get("dir") {
        return PathBuf::from(d);
    }
    // Started from an installed copy: maintain that install.
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        if dir.join(RECEIPT_NAME).is_file() {
            return dir;
        }
    }
    platform::default_install_dir()
}

fn context(args: &Args) -> Context {
    let payload = args
        .get("payload")
        .map(PathBuf::from)
        .or_else(source::adjacent_payload);
    let (source, online): (Arc<dyn Source>, bool) = match payload {
        Some(p) => (Arc::new(DirSource(p)), false),
        None => github(),
    };
    Context {
        source,
        keys: keys::trusted(),
        allow_unsigned: args.has("allow-unsigned"),
        target: platform::current_target().to_string(),
        online,
    }
}

#[cfg(feature = "net")]
fn github() -> (Arc<dyn Source>, bool) {
    (Arc::new(source::GithubSource::new()), true)
}

#[cfg(not(feature = "net"))]
fn github() -> (Arc<dyn Source>, bool) {
    let dir = std::env::current_dir().unwrap_or_default().join("payload");
    (Arc::new(DirSource(dir)), false)
}

fn run(args: &Args) -> Result<(), String> {
    if let Some(dir) = args.get("screenshot") {
        return screenshots(Path::new(dir));
    }
    if let Some(dir) = args.get("icons") {
        return icons(Path::new(dir));
    }
    if let Some(dir) = args.get("msi-art") {
        return msi_art(Path::new(dir));
    }
    let dir = install_dir(args);
    if args.has("check-update") {
        return check_update(&dir);
    }
    if args.has("quiet") {
        return headless(args, &dir);
    }
    let lang = args
        .get("lang")
        .and_then(Lang::from_code)
        .unwrap_or_else(i18n::detect);
    let mut ctx = context(args);
    // A build without a release key still installs from the window: every
    // file is checked against the SHA-256 hashes in the release manifest and
    // the window says the build is unsigned. The command line stays strict.
    if ctx.keys.is_empty() {
        ctx.allow_unsigned = true;
    }
    let mut app = App::new(lang, dir, Some(Arc::new(ctx)));
    if args.has("uninstall") {
        app.start_uninstall();
    } else if args.has("repair") || args.has("update") {
        app.go(Screen::Maintenance);
    }
    window(app)
}

fn check_update(dir: &Path) -> Result<(), String> {
    let installed = Receipt::load(dir).map(|r| r.version);
    println!("installed: {}", installed.as_deref().unwrap_or("none"));
    #[cfg(feature = "net")]
    {
        let latest = source::GithubSource::new().latest_version()?;
        println!("latest: {latest}");
        if let Some(i) = installed {
            if source::version_newer(&latest, &i) {
                println!("an update is available: run valkyr-installer --update");
            }
        }
    }
    Ok(())
}

fn headless(args: &Args, dir: &Path) -> Result<(), String> {
    if args.has("uninstall") {
        let rep = engine::uninstall(dir)?;
        println!("removed {} files from {}", rep.removed, dir.display());
        for w in rep.warnings {
            eprintln!("warning: {w}");
        }
        return Ok(());
    }
    let ctx = context(args);
    let receipt = Receipt::load(dir);
    let version = if args.has("repair") {
        Some(
            receipt
                .as_ref()
                .map(|r| r.version.clone())
                .ok_or("nothing installed to repair")?,
        )
    } else {
        None
    };
    let (bytes, sig) = ctx.source.manifest(version.as_deref())?;
    let m = verify_manifest(&bytes, sig.as_deref(), &ctx.keys, ctx.allow_unsigned)
        .map_err(|e| e.to_string())?;
    if ctx.keys.is_empty() {
        eprintln!("warning: no release key in this build; checking file hashes only");
    }
    let components: Vec<String> = match (args.get("components"), &receipt) {
        (Some(c), _) => c.split(',').map(|s| s.trim().to_string()).collect(),
        (None, Some(r)) => r.components.clone(),
        (None, None) => m
            .components_for(&ctx.target)
            .into_iter()
            .filter(|c| c != "dashboard")
            .collect(),
    };
    let opts = InstallOptions {
        dir: dir.to_path_buf(),
        components,
        target: ctx.target.clone(),
        integration: Integration {
            path: !args.has("no-path"),
            shortcut: !args.has("no-shortcut") && cfg!(windows),
            uninstall_entry: cfg!(windows) && !args.has("no-uninstall-entry"),
        },
        copy_self: true,
    };
    let cancel = AtomicBool::new(false);
    let started = Instant::now();
    let mut done = 0u64;
    let s = engine::install(&m, ctx.source.as_ref(), &opts, &cancel, &mut |p| match p {
        Progress::Start { files, bytes } => println!(
            "valkyr {} for {}: {files} files, {}",
            m.version,
            ctx.target,
            human_bytes(bytes)
        ),
        Progress::Bytes(n) => done += n,
        Progress::FileDone { path, outcome, .. } => {
            let what = match outcome {
                Outcome::Fetched => "verified",
                Outcome::Unchanged => "unchanged",
                Outcome::Removed => "removed",
            };
            let secs = started.elapsed().as_secs_f64().max(0.001);
            println!(
                "  {what:9} {path}  ({}/s)",
                human_bytes((done as f64 / secs) as u64)
            );
        }
        _ => {}
    })?;
    println!(
        "done: {} fetched, {} unchanged, {} removed, in {}",
        s.fetched,
        s.unchanged,
        s.removed,
        dir.display()
    );
    for w in s.warnings {
        eprintln!("warning: {w}");
    }
    Ok(())
}

// -------------------------------------------------------------------
// Window
// -------------------------------------------------------------------

struct Chars(Rc<RefCell<Vec<char>>>);

impl minifb::InputCallback for Chars {
    fn add_char(&mut self, c: u32) {
        if let Some(ch) = char::from_u32(c) {
            self.0.borrow_mut().push(ch);
        }
    }
}

fn map_key(k: minifb::Key) -> Option<Key> {
    use minifb::Key as M;
    Some(match k {
        M::Tab => Key::Tab,
        M::Enter | M::NumPadEnter => Key::Enter,
        M::Space => Key::Space,
        M::Escape => Key::Escape,
        M::Up => Key::Up,
        M::Down => Key::Down,
        M::Left => Key::Left,
        M::Right => Key::Right,
        M::Home => Key::Home,
        M::End => Key::End,
        M::PageUp => Key::PageUp,
        M::PageDown => Key::PageDown,
        M::Backspace => Key::Backspace,
        M::Delete => Key::Delete,
        _ => return None,
    })
}

fn window(mut app: App) -> Result<(), String> {
    let title = app.strings.t("app.title").to_string();
    let mut win = minifb::Window::new(
        &title,
        W as usize,
        H as usize,
        minifb::WindowOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    #[cfg(windows)]
    win_icon::apply(win.get_window_handle());
    #[cfg(target_os = "linux")]
    {
        // _NET_WM_ICON: width, height, then ARGB pixels, one per long.
        let size = 64u32;
        let rgba = icon(size).to_rgba();
        let mut argb: Vec<u64> = vec![u64::from(size), u64::from(size)];
        argb.extend(rgba.chunks_exact(4).map(|p| {
            (u64::from(p[3]) << 24)
                | (u64::from(p[0]) << 16)
                | (u64::from(p[1]) << 8)
                | u64::from(p[2])
        }));
        if let Ok(i) = minifb::Icon::try_from(&argb[..]) {
            win.set_icon(i);
        }
    }
    win.set_target_fps(60);
    let chars = Rc::new(RefCell::new(Vec::new()));
    win.set_input_callback(Box::new(Chars(chars.clone())));
    let mut fonts = Fonts::new();
    app.set_cjk_available(fonts.covers_str(Lang::Ja.native_name()));
    let bg = Background::new(W, H);
    let mut cv = Canvas::new(W, H);
    let mut buf = Vec::new();
    let mut last = Instant::now();
    let mut was_down = false;
    let mut last_mouse = (-1.0f32, -1.0f32);
    let mut lang = app.strings.lang;
    while win.is_open() && !app.quit {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        let shift =
            win.is_key_down(minifb::Key::LeftShift) || win.is_key_down(minifb::Key::RightShift);
        for k in win.get_keys_pressed(minifb::KeyRepeat::Yes) {
            if let Some(k) = map_key(k) {
                app.input(Input::Key(k, shift));
            }
        }
        let typed: Vec<char> = chars.borrow_mut().drain(..).collect();
        for c in typed {
            app.input(Input::Char(c));
        }
        if let Some((x, y)) = win.get_mouse_pos(minifb::MouseMode::Discard) {
            if (x, y) != last_mouse {
                last_mouse = (x, y);
                app.input(Input::Move(x, y));
            }
            let down = win.get_mouse_down(minifb::MouseButton::Left);
            if down && !was_down {
                app.input(Input::Press(x, y));
            }
            was_down = down;
        }
        if let Some((_, dy)) = win.get_scroll_wheel() {
            app.input(Input::Wheel(dy.signum()));
        }
        app.tick(dt);
        if app.strings.lang != lang {
            lang = app.strings.lang;
            win.set_title(app.strings.t("app.title"));
        }
        app.draw(&mut cv, &mut fonts, &bg);
        cv.to_u32(&mut buf);
        win.update_with_buffer(&buf, W as usize, H as usize)
            .map_err(|e| e.to_string())?;
    }
    if app.busy() {
        app.cancel();
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    Ok(())
}

// -------------------------------------------------------------------
// Offscreen rendering (website screenshots, icons)
// -------------------------------------------------------------------

fn save_png(cv: &Canvas, path: &Path, alpha: bool) -> Result<(), String> {
    let (w, h) = (cv.pm.width(), cv.pm.height());
    let data = if alpha { cv.to_rgba() } else { cv.to_rgb() };
    std::fs::write(path, png::encode(w, h, &data, alpha))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn demo_app(lang: Lang) -> App {
    // A neutral example path: screenshots must not show the local user name.
    let dir = if cfg!(windows) {
        r"C:\Users\you\AppData\Local\Programs\valkyr"
    } else if cfg!(target_os = "macos") {
        "/Users/you/Applications/Valkyr"
    } else {
        "/home/you/.local/share/valkyr"
    };
    let mut a = App::new(lang, PathBuf::from(dir), None);
    a.set_manifest(Loaded {
        manifest: valkyr_installer::demo::manifest(),
        signed: true,
    });
    a
}

fn demo_receipt(m: &Manifest) -> Receipt {
    Receipt {
        product: "valkyr".into(),
        version: m.version.clone(),
        target: platform::current_target().into(),
        components: vec!["server".into(), "cli".into(), "sdk".into()],
        files: m
            .files_for(platform::current_target())
            .into_iter()
            .map(|f| ReceiptFile {
                path: f.path.clone(),
                sha256: f.sha256.clone(),
                size: f.size,
            })
            .collect(),
        dirs: vec![],
        extras: vec![],
    }
}

fn screenshots(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut fonts = Fonts::new();
    let bg = Background::new(W, H);
    let mut cv = Canvas::new(W, H);
    let m = valkyr_installer::demo::manifest();
    let comps: Vec<String> = vec!["server".into(), "cli".into(), "sdk".into()];
    let files: Vec<(String, u64)> = engine::selection(&m, platform::current_target(), &comps)
        .into_iter()
        .map(|f| (f.path.clone(), f.size))
        .collect();
    let mut shots: Vec<(&str, App)> = Vec::new();

    let mut a = demo_app(Lang::En);
    a.t = 1.7;
    shots.push(("01-splash", a));

    let mut a = demo_app(Lang::En);
    a.go(Screen::Language);
    a.t = 8.0;
    shots.push(("02-language", a));

    let mut a = demo_app(Lang::En);
    a.demo_state(true, None, None, 0);
    a.go(Screen::License);
    a.t = 11.0;
    shots.push(("03-license", a));

    let mut a = demo_app(Lang::En);
    a.go(Screen::Components);
    a.t = 14.0;
    shots.push(("04-components", a));

    let mut a = demo_app(Lang::En);
    a.go(Screen::Location);
    a.t = 17.3;
    shots.push(("05-location", a));

    let mut a = demo_app(Lang::En);
    let rows: Vec<(&str, u64, Option<Outcome>)> = files
        .iter()
        .enumerate()
        .take(7)
        .map(|(i, (p, s))| {
            let o = match i {
                0..=2 => Some(Outcome::Unchanged),
                3..=5 => Some(Outcome::Fetched),
                _ => None,
            };
            (p.as_str(), *s, o)
        })
        .collect();
    let total: u64 = files.iter().map(|f| f.1).sum();
    let current = rows.len().saturating_sub(1);
    a.demo_progress(
        &rows,
        current,
        total * 62 / 100,
        total,
        4.7 * 1024.0 * 1024.0,
    );
    a.t = 20.4;
    shots.push(("06-progress", a));

    let mut a = demo_app(Lang::En);
    a.demo_state(true, Some(demo_receipt(&m)), None, files.len());
    a.go(Screen::Finish);
    a.t = 23.0;
    shots.push(("07-finish", a));

    let mut a = demo_app(Lang::En);
    a.demo_state(true, Some(demo_receipt(&m)), Some("0.2.0".into()), 0);
    a.go(Screen::Maintenance);
    a.demo_focus(Some(Id::Update));
    a.t = 26.0;
    shots.push(("08-maintenance", a));

    let mut a = demo_app(Lang::En);
    a.demo_state(true, Some(demo_receipt(&m)), None, 0);
    a.go(Screen::ConfirmUninstall);
    a.t = 29.0;
    shots.push(("09-uninstall", a));

    for (lang, name) in [
        (Lang::Ja, "10-components-ja"),
        (Lang::Pt, "11-components-pt"),
    ] {
        let mut a = demo_app(lang);
        a.go(Screen::Components);
        a.t = 31.0;
        shots.push((name, a));
    }
    for (name, mut app) in shots {
        app.draw(&mut cv, &mut fonts, &bg);
        let p = dir.join(format!("{name}.png"));
        save_png(&cv, &p, false)?;
        println!("wrote {}", p.display());
    }
    if !fonts.covers_str(Lang::Ja.native_name()) {
        eprintln!("note: no Japanese system font found; Japanese text shows missing glyphs");
    }
    Ok(())
}

/// Renders the app icon at a size: the mark on a dark rounded tile.
fn icon(size: u32) -> Canvas {
    use valkyr_installer::gfx::{linear, rgb};
    let mut cv = Canvas::new(size, size);
    let s = size as f32;
    let pad = s * 0.04;
    cv.rrect(
        pad,
        pad,
        s - 2.0 * pad,
        s - 2.0 * pad,
        s * 0.22,
        linear(
            0.0,
            0.0,
            s * 0.4,
            s,
            &[
                (0.0, rgb(0x1a2550, 1.0)),
                (1.0, rgb(art::color::NIGHT, 1.0)),
            ],
        ),
    );
    let glow = if size >= 64 { 0.7 } else { 0.0 };
    art::mark(&mut cv, s / 2.0, s * 0.56, s * 0.8, 0.9, glow);
    cv
}

fn icons(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut ico = Vec::new();
    for size in [16u32, 24, 32, 48, 64, 128, 256, 512, 1024] {
        let cv = icon(size);
        let data = png::encode(size, size, &cv.to_rgba(), true);
        if size <= 256 {
            ico.push((size, data.clone()));
        }
        let p = dir.join(format!("valkyr-{size}.png"));
        std::fs::write(&p, data).map_err(|e| e.to_string())?;
        println!("wrote {}", p.display());
    }
    let p = dir.join("valkyr.ico");
    std::fs::write(&p, png::ico(&ico)).map_err(|e| e.to_string())?;
    println!("wrote {}", p.display());
    Ok(())
}

/// Writes the WiX dialog (493x312) and banner (493x58) bitmaps.
fn msi_art(dir: &Path) -> Result<(), String> {
    use valkyr_installer::gfx::{linear, rgb};
    use valkyr_installer::tiny_skia::Shader;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut fonts = Fonts::new();
    let light = Shader::SolidColor(rgb(0xf5f7fc, 1.0));

    let mut cv = Canvas::new(493, 312);
    cv.rect(0.0, 0.0, 493.0, 312.0, light.clone());
    cv.rect(
        0.0,
        0.0,
        164.0,
        312.0,
        linear(
            0.0,
            0.0,
            80.0,
            312.0,
            &[
                (0.0, rgb(0x1a2550, 1.0)),
                (1.0, rgb(art::color::NIGHT, 1.0)),
            ],
        ),
    );
    cv.rect(
        164.0,
        0.0,
        2.0,
        312.0,
        Shader::SolidColor(rgb(art::color::EMBER, 1.0)),
    );
    art::mark(&mut cv, 82.0, 120.0, 130.0, 0.9, 0.6);
    let w = fonts.measure_spaced("VALKYR", 17.0, 5.0);
    fonts.draw_spaced(
        &mut cv,
        "VALKYR",
        82.0 - w / 2.0,
        200.0,
        17.0,
        5.0,
        rgb(art::color::TEXT, 1.0),
    );
    let p = dir.join("dialog.bmp");
    std::fs::write(&p, png::bmp(493, 312, &cv.to_rgb())).map_err(|e| e.to_string())?;
    println!("wrote {}", p.display());

    let mut cv = Canvas::new(493, 58);
    cv.rect(0.0, 0.0, 493.0, 58.0, light);
    cv.rrect(
        440.0,
        5.0,
        48.0,
        48.0,
        10.0,
        linear(
            440.0,
            5.0,
            460.0,
            53.0,
            &[
                (0.0, rgb(0x1a2550, 1.0)),
                (1.0, rgb(art::color::NIGHT, 1.0)),
            ],
        ),
    );
    art::mark(&mut cv, 464.0, 31.0, 42.0, 0.9, 0.0);
    cv.rect(
        0.0,
        56.0,
        493.0,
        2.0,
        Shader::SolidColor(rgb(art::color::EMBER, 1.0)),
    );
    let p = dir.join("banner.bmp");
    std::fs::write(&p, png::bmp(493, 58, &cv.to_rgb())).map_err(|e| e.to_string())?;
    println!("wrote {}", p.display());
    Ok(())
}

/// Sets the window icon from the icon resource that build.rs embeds, so the
/// title bar and the taskbar show the valkyr mark instead of a blank window.
#[cfg(windows)]
#[allow(unsafe_code)]
mod win_icon {
    use std::ffi::c_void;

    const IMAGE_ICON: u32 = 1;
    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const SM_CXICON: i32 = 11;
    const SM_CYICON: i32 = 12;
    const SM_CXSMICON: i32 = 49;
    const SM_CYSMICON: i32 = 50;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        fn LoadImageW(
            inst: *mut c_void,
            name: *const u16,
            kind: u32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> *mut c_void;
        fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetSystemMetrics(index: i32) -> i32;
    }

    pub fn apply(hwnd: *mut c_void) {
        if hwnd.is_null() {
            return;
        }
        // SAFETY: plain Win32 calls with a live window handle from minifb.
        // Resource id 1 is passed as MAKEINTRESOURCEW(1). A missing icon
        // returns null and is skipped.
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let id = std::ptr::without_provenance::<u16>(1);
            for (which, cx, cy) in [
                (ICON_SMALL, SM_CXSMICON, SM_CYSMICON),
                (ICON_BIG, SM_CXICON, SM_CYICON),
            ] {
                let icon = LoadImageW(
                    inst,
                    id,
                    IMAGE_ICON,
                    GetSystemMetrics(cx),
                    GetSystemMetrics(cy),
                    0,
                );
                if !icon.is_null() {
                    SendMessageW(hwnd, WM_SETICON, which, icon as isize);
                }
            }
        }
    }
}
