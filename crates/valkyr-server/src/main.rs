//! `valkyr-server`: runs the valkyr service from a TOML configuration.
//!
//! ```text
//! valkyr-server [--config valkyr.toml]
//! ```

#![forbid(unsafe_code)]

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match valkyr_server::cli::Args::parse(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("valkyr-server: {e}");
            std::process::exit(2);
        }
    };
    if parsed.has("help") {
        println!("usage: valkyr-server [--config valkyr.toml]\ncreate a config with: valkyr init");
        return;
    }
    if parsed.has("version") || parsed.positional.iter().any(|p| p == "version") {
        println!("valkyr-server {}", valkyr_server::VERSION);
        return;
    }
    let path = PathBuf::from(
        parsed
            .get("config")
            .or_else(|| parsed.get("c"))
            .unwrap_or("valkyr.toml"),
    );
    let mut out = std::io::stdout();
    if let Err(e) = valkyr_server::cli::serve(&path, &mut out) {
        eprintln!("valkyr-server: {e}");
        std::process::exit(1);
    }
}
