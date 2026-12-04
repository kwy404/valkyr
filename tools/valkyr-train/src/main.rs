//! `valkyr-train`: regenerates the bundled sequence aim model and its
//! evaluation.
//!
//! ```text
//! cargo run -p valkyr-train --release -- --seed 20261204
//! ```
//!
//! Options: `--seed N` (default 20261204), `--labels FILE` (reviewer
//! labels, recordings relative to the file), `--threads N`, `--quick`
//! (tiny data, for smoke tests), `--out DIR` (write there instead of the
//! repository paths), `--no-write`.

use std::path::PathBuf;
use valkyr_train::{repo_root, run, Options, Sizes, DEFAULT_SEED};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut seed = DEFAULT_SEED;
    let mut labels = None;
    let mut threads = None;
    let mut quick = false;
    let mut out: Option<PathBuf> = None;
    let mut write = true;
    let mut i = 0;
    let usage = || -> ! {
        eprintln!(
            "usage: valkyr-train [--seed N] [--labels FILE] [--threads N] [--quick] [--out DIR] [--no-write]"
        );
        std::process::exit(2)
    };
    while i < args.len() {
        let val = |i: usize| args.get(i + 1).cloned().unwrap_or_else(|| usage());
        match args[i].as_str() {
            "--seed" => {
                seed = val(i).parse().unwrap_or_else(|_| usage());
                i += 1;
            }
            "--labels" => {
                labels = Some(PathBuf::from(val(i)));
                i += 1;
            }
            "--threads" => {
                threads = Some(val(i).parse().unwrap_or_else(|_| usage()));
                i += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(val(i)));
                i += 1;
            }
            "--quick" => quick = true,
            "--no-write" => write = false,
            _ => usage(),
        }
        i += 1;
    }
    let mut o = Options::new(seed);
    o.labels = labels;
    if let Some(t) = threads {
        o.threads = t;
        o.train.threads = t;
    }
    if quick {
        o.sizes = Sizes::quick();
        o.train.epochs = 2;
    }
    let res = match run(&o) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("valkyr-train: {}", e);
            std::process::exit(1);
        }
    };
    print!("{}", res.summary);
    if !write {
        return;
    }
    let root = repo_root();
    let (model_p, ref_p, eval_p) = match out.as_ref() {
        Some(d) => (
            d.join("aim-seq.json"),
            d.join("drift-reference.json"),
            d.join("ml-eval.json"),
        ),
        None => (
            root.join("crates/valkyr-core/models/aim-seq.json"),
            root.join("crates/valkyr-core/models/drift-reference.json"),
            root.join("docs/data/ml-eval.json"),
        ),
    };
    let mut reference = serde_json::to_string(&res.reference).expect("reference");
    reference.push('\n');
    let mut eval = serde_json::to_string_pretty(&res.eval).expect("eval");
    eval.push('\n');
    for (p, text) in [
        (&model_p, &res.model_json),
        (&ref_p, &reference),
        (&eval_p, &eval),
    ] {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        match std::fs::write(p, text) {
            Ok(()) => println!("wrote {}", p.display()),
            Err(e) => eprintln!("could not write {}: {}", p.display(), e),
        }
    }
}
