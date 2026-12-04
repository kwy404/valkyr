//! The `valkyr` command line tool (hand written argument parsing).
//!
//! ```text
//! valkyr init [--path valkyr.toml] [--force]
//! valkyr run [--config valkyr.toml]
//! valkyr simulate [--seed N] [--matches N]
//! valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F [--now-ms N] [--tolerance-ms N]
//! valkyr review list [--juror N]
//! valkyr review show <case> [--juror N]
//! valkyr review vote <case> <cheating|clean|unsure> [--juror N]
//! valkyr review close <case>
//!     review options: --server URL (default $VALKYR_SERVER or http://127.0.0.1:7420)
//!                     --token KEY  (default $VALKYR_TOKEN)
//! ```

use crate::config::{example_config, ExampleKeys, ServerConfig};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// Usage text.
pub const USAGE: &str = "valkyr: open anti-cheat for every game. Server first; client and kernel tiers are optional.

usage:
  valkyr init [--path valkyr.toml] [--force]
      write a commented example config with fresh random keys
  valkyr run [--config valkyr.toml]
      run the server (applies pending database migrations first)
  valkyr migrate [--config valkyr.toml] [--status]
      apply pending database migrations of the [storage] backend, or with
      --status only print the schema version
  valkyr simulate [--seed N] [--matches N]
      run the deterministic simulator and print its report
  valkyr verify-webhook --secret S --signature \"t=..,v1=..\" --body-file F [--now-ms N] [--tolerance-ms N]
      check a webhook signature; prints ok or the reason
  valkyr review list [--juror N]
  valkyr review show <case> [--juror N]
  valkyr review vote <case> <cheating|clean|unsure> [--juror N]
  valkyr review close <case>
      talk to a running server; options --server URL (default $VALKYR_SERVER or
      http://127.0.0.1:7420) and --token KEY (default $VALKYR_TOKEN)
  valkyr version
";

/// Parsed flags and positional arguments.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Positional arguments in order.
    pub positional: Vec<String>,
    /// `--name value` pairs in order (`--flag` alone has an empty value).
    pub flags: Vec<(String, String)>,
}

/// Flags that take no value.
const SWITCHES: &[&str] = &["force", "help", "status"];

impl Args {
    /// Splits arguments into flags and positionals. `--name=value` and
    /// `--name value` are both accepted.
    ///
    /// # Errors
    /// A flag that needs a value is last.
    pub fn parse(args: &[String]) -> Result<Args, String> {
        let mut out = Args::default();
        let mut i = 0;
        while i < args.len() {
            let a = &args[i];
            if a == "-h" {
                out.flags.push(("help".into(), String::new()));
            } else if let Some(name) = a.strip_prefix("--") {
                if let Some((k, v)) = name.split_once('=') {
                    out.flags.push((k.into(), v.into()));
                } else if SWITCHES.contains(&name) {
                    out.flags.push((name.into(), String::new()));
                } else {
                    let v = args
                        .get(i + 1)
                        .ok_or_else(|| format!("--{name} needs a value"))?;
                    out.flags.push((name.into(), v.clone()));
                    i += 1;
                }
            } else {
                out.positional.push(a.clone());
            }
            i += 1;
        }
        Ok(out)
    }

    /// Last value of a flag.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// True when a flag is present.
    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(k, _)| k == name)
    }

    fn u64(&self, name: &str) -> Result<Option<u64>, String> {
        self.get(name)
            .map(|v| {
                v.parse()
                    .map_err(|_| format!("--{name} must be an unsigned integer"))
            })
            .transpose()
    }

    fn only(&self, allowed: &[&str]) -> Result<(), String> {
        for (k, _) in &self.flags {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("unknown option --{k}"));
            }
        }
        Ok(())
    }
}

/// Runs the CLI. Returns the process exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match run_inner(args, out) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(err, "valkyr: {e}");
            2
        }
    }
}

fn run_inner(args: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let w = |out: &mut dyn Write, s: &str| {
        let _ = out.write_all(s.as_bytes());
    };
    let Some(cmd) = args.first() else {
        w(out, USAGE);
        return Ok(2);
    };
    let a = Args::parse(&args[1..])?;
    if a.has("help") || cmd == "help" || cmd == "--help" || cmd == "-h" {
        w(out, USAGE);
        return Ok(0);
    }
    match cmd.as_str() {
        "version" | "--version" | "-V" => {
            w(out, &format!("valkyr {}\n", crate::VERSION));
            Ok(0)
        }
        "init" => {
            a.only(&["path", "force"])?;
            let path = PathBuf::from(a.get("path").unwrap_or("valkyr.toml"));
            if path.exists() && !a.has("force") {
                return Err(format!(
                    "{} already exists (use --force to overwrite)",
                    path.display()
                ));
            }
            let keys = ExampleKeys::random().map_err(|e| format!("random generator: {e}"))?;
            let text = example_config(&keys);
            ServerConfig::from_toml(&text).map_err(|e| format!("internal: {e}"))?;
            std::fs::write(&path, text)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            w(
                out,
                &format!(
                    "wrote {} with fresh keys; keep it private\nstart the server with: valkyr run --config {}\n",
                    path.display(),
                    path.display()
                ),
            );
            Ok(0)
        }
        "run" => {
            a.only(&["config"])?;
            let path = PathBuf::from(a.get("config").unwrap_or("valkyr.toml"));
            serve(&path, out)
        }
        "migrate" => {
            a.only(&["config", "status"])?;
            let path = PathBuf::from(a.get("config").unwrap_or("valkyr.toml"));
            let cfg = ServerConfig::load(&path).map_err(|e| e.to_string())?;
            let s = crate::storage::open(&cfg).map_err(|e| e.to_string())?;
            let before = s.schema_version().map_err(|e| e.to_string())?;
            let backend = cfg.storage.backend.as_str();
            let latest = crate::storage::latest_version();
            if a.has("status") {
                w(
                    out,
                    &format!("{backend}: schema version {before}, latest {latest}\n"),
                );
                return Ok(if before == latest || backend == "files" {
                    0
                } else {
                    1
                });
            }
            let after = s.migrate().map_err(|e| e.to_string())?;
            w(
                out,
                &format!("{backend}: schema version {before} -> {after} (latest {latest})\n"),
            );
            Ok(0)
        }
        "simulate" => {
            a.only(&["seed", "matches"])?;
            let seed = a.u64("seed")?.unwrap_or(1);
            let matches = a.u64("matches")?.unwrap_or(20) as usize;
            simulate(seed, matches, out)
        }
        "verify-webhook" => {
            a.only(&["secret", "signature", "body-file", "now-ms", "tolerance-ms"])?;
            let secret = a.get("secret").ok_or("--secret is required")?;
            let sig = a.get("signature").ok_or("--signature is required")?;
            let file = a.get("body-file").ok_or("--body-file is required")?;
            let body = std::fs::read(file).map_err(|e| format!("cannot read {file}: {e}"))?;
            let now = a.u64("now-ms")?.unwrap_or_else(crate::now_ms);
            let tol = a
                .u64("tolerance-ms")?
                .unwrap_or(crate::signature::DEFAULT_TOLERANCE_MS);
            match crate::signature::verify_signature(secret.as_bytes(), sig, &body, now, tol) {
                Ok(()) => {
                    w(out, "ok\n");
                    Ok(0)
                }
                Err(e) => {
                    w(out, &format!("invalid: {e}\n"));
                    Ok(1)
                }
            }
        }
        "review" => review(&a, out),
        other => Err(format!("unknown command '{other}' (try valkyr help)")),
    }
}

/// Loads the config, starts the server and blocks.
pub fn serve(path: &std::path::Path, out: &mut dyn Write) -> Result<i32, String> {
    if !path.exists() {
        return Err(format!(
            "{} not found; create one with `valkyr init --path {}`",
            path.display(),
            path.display()
        ));
    }
    let config = ServerConfig::load(path).map_err(|e| e.to_string())?;
    let keys = config.keys.len();
    let hooks = config.webhooks.len();
    let running = crate::start(config).map_err(|e| e.to_string())?;
    let _ = writeln!(
        out,
        "valkyr-server {} listening on {} ({keys} key(s), {hooks} webhook(s)); review page at {}/review",
        crate::VERSION,
        running.addr(),
        running.url()
    );
    let _ = out.flush();
    running.wait();
    Ok(0)
}

#[cfg(feature = "sim")]
fn simulate(seed: u64, matches: usize, out: &mut dyn Write) -> Result<i32, String> {
    let _ = out.write_all(valkyr_sim::quick_report(seed, matches).as_bytes());
    let _ = out.write_all(b"\n");
    Ok(0)
}

#[cfg(not(feature = "sim"))]
fn simulate(_seed: u64, _matches: usize, _out: &mut dyn Write) -> Result<i32, String> {
    Err("this build has no simulator (rebuild with the default `sim` feature)".into())
}

fn review(a: &Args, out: &mut dyn Write) -> Result<i32, String> {
    a.only(&["server", "token", "juror"])?;
    let server = a
        .get("server")
        .map(String::from)
        .or_else(|| std::env::var("VALKYR_SERVER").ok())
        .unwrap_or_else(|| "http://127.0.0.1:7420".into());
    let server = server.trim_end_matches('/').to_string();
    let token = a
        .get("token")
        .map(String::from)
        .or_else(|| std::env::var("VALKYR_TOKEN").ok())
        .ok_or("--token (or VALKYR_TOKEN) is required")?;
    let juror = a.u64("juror")?;
    let jq = juror.map(|j| format!("?juror={j}")).unwrap_or_default();
    let sub = a.positional.first().map(String::as_str).unwrap_or("");
    let case = || -> Result<u64, String> {
        a.positional
            .get(1)
            .ok_or("missing case id")?
            .parse()
            .map_err(|_| "case id must be a number".to_string())
    };
    let (method, path, body) = match sub {
        "list" => ("GET", format!("/v1/review/cases{jq}"), None),
        "show" => ("GET", format!("/v1/review/cases/{}{jq}", case()?), None),
        "vote" => {
            let choice = a
                .positional
                .get(2)
                .ok_or("missing choice (cheating, clean or unsure)")?
                .to_ascii_lowercase();
            if !["cheating", "clean", "unsure"].contains(&choice.as_str()) {
                return Err("choice must be cheating, clean or unsure".into());
            }
            let mut b = serde_json::json!({ "choice": choice });
            if let Some(j) = juror {
                b["juror"] = j.into();
            }
            (
                "POST",
                format!("/v1/review/cases/{}/votes", case()?),
                Some(b),
            )
        }
        "close" => ("POST", format!("/v1/review/cases/{}/close", case()?), None),
        "" => return Err("review needs a subcommand: list, show, vote or close".into()),
        other => return Err(format!("unknown review subcommand '{other}'")),
    };
    let auth = format!("Bearer {token}");
    let body_bytes = body
        .map(|b| serde_json::to_vec(&b).unwrap_or_default())
        .unwrap_or_default();
    let mut headers = vec![
        ("Authorization", auth.as_str()),
        ("Accept", "application/json"),
    ];
    if !body_bytes.is_empty() {
        headers.push(("Content-Type", "application/json"));
    }
    let r = crate::http_client::request(
        method,
        &format!("{server}{path}"),
        &headers,
        &body_bytes,
        Duration::from_secs(15),
    )
    .map_err(|e| e.to_string())?;
    let text = if r.body.is_empty() {
        String::new()
    } else {
        match serde_json::from_slice::<serde_json::Value>(&r.body) {
            Ok(v) => serde_json::to_string_pretty(&v).unwrap_or_default(),
            Err(_) => r.text(),
        }
    };
    if (200..300).contains(&r.status) {
        if text.is_empty() {
            let _ = writeln!(out, "ok");
        } else {
            let _ = writeln!(out, "{text}");
        }
        Ok(0)
    } else {
        let _ = writeln!(out, "HTTP {}: {text}", r.status);
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn run_str(v: &[&str]) -> (i32, String, String) {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let code = run(&s(v), &mut o, &mut e);
        (
            code,
            String::from_utf8(o).unwrap(),
            String::from_utf8(e).unwrap(),
        )
    }

    #[test]
    fn parses_args() {
        let a = Args::parse(&s(&[
            "vote",
            "3",
            "--juror",
            "4",
            "--server=http://x",
            "--force",
            "clean",
        ]))
        .unwrap();
        assert_eq!(a.positional, s(&["vote", "3", "clean"]));
        assert_eq!(a.get("juror"), Some("4"));
        assert_eq!(a.get("server"), Some("http://x"));
        assert!(a.has("force"));
        assert!(Args::parse(&s(&["--juror"])).is_err());
    }

    #[test]
    fn usage_and_errors() {
        assert_eq!(run_str(&[]).0, 2);
        let (c, o, _) = run_str(&["help"]);
        assert_eq!(c, 0);
        assert!(o.contains("verify-webhook"));
        let (c, _, e) = run_str(&["bogus"]);
        assert_eq!(c, 2);
        assert!(e.contains("unknown command"));
        let (c, _, e) = run_str(&["init", "--nope", "1"]);
        assert_eq!(c, 2);
        assert!(e.contains("unknown option"));
        assert_eq!(
            run_str(&["version"]).1,
            format!("valkyr {}\n", crate::VERSION)
        );
    }

    #[test]
    fn init_writes_valid_config() {
        let dir =
            std::env::temp_dir().join(format!("valkyr-cli-{}", crate::hex::random_hex(6).unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("v.toml");
        let ps = p.to_string_lossy().to_string();
        let (c, o, e) = run_str(&["init", "--path", &ps]);
        assert_eq!(c, 0, "{e}");
        assert!(o.contains("fresh keys"));
        let first = std::fs::read_to_string(&p).unwrap();
        let cfg = ServerConfig::from_toml(&first).unwrap();
        assert_eq!(cfg.keys.len(), 5);
        assert!(cfg
            .keys
            .iter()
            .all(|k| k.key.starts_with("vk_") && k.key.len() == 51));
        assert_eq!(run_str(&["init", "--path", &ps]).0, 2);
        assert_eq!(run_str(&["init", "--path", &ps, "--force"]).0, 0);
        assert_ne!(
            std::fs::read_to_string(&p).unwrap(),
            first,
            "keys must be fresh"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn verify_webhook_command() {
        let dir =
            std::env::temp_dir().join(format!("valkyr-cli-{}", crate::hex::random_hex(6).unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let body = dir.join("body.json");
        std::fs::write(&body, br#"{"id":"evt_1"}"#).unwrap();
        let bs = body.to_string_lossy().to_string();
        let header =
            crate::signature::sign_header(b"secret-secret-secret", 1000, br#"{"id":"evt_1"}"#);
        let (c, o, _) = run_str(&[
            "verify-webhook",
            "--secret",
            "secret-secret-secret",
            "--signature",
            &header,
            "--body-file",
            &bs,
            "--now-ms",
            "2000",
        ]);
        assert_eq!((c, o.as_str()), (0, "ok\n"));
        let (c, o, _) = run_str(&[
            "verify-webhook",
            "--secret",
            "other-secret-secret!",
            "--signature",
            &header,
            "--body-file",
            &bs,
            "--now-ms",
            "2000",
        ]);
        assert_eq!(c, 1);
        assert!(o.contains("does not match"));
        let (c, o, _) = run_str(&[
            "verify-webhook",
            "--secret",
            "secret-secret-secret",
            "--signature",
            &header,
            "--body-file",
            &bs,
            "--now-ms",
            "999999999",
        ]);
        assert_eq!(c, 1);
        assert!(o.contains("stale"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn review_needs_token_and_subcommand() {
        let (c, _, e) = run_str(&[
            "review",
            "frobnicate",
            "--token",
            "x",
            "--server",
            "http://127.0.0.1:1",
        ]);
        assert_eq!(c, 2);
        assert!(e.contains("unknown review subcommand"));
        let (c, _, e) = run_str(&["review", "vote", "1", "maybe", "--token", "x"]);
        assert_eq!(c, 2);
        assert!(e.contains("choice"));
    }
}
