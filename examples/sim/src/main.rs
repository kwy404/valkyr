//! Command line entry point of the simulator.

use valkyr_sim::arena::Arena;
use valkyr_sim::report;
use valkyr_sim::sim::Scenario;

/// Base seed of the published evaluation.
const SEED: u64 = 20_261_204;
/// Seed of the demo match.
const DEMO_SEED: u64 = 77;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("quick");
    match cmd {
        "train" => {
            let t0 = std::time::Instant::now();
            let arena = Arena::new();
            let t = report::train(&arena, SEED, 160, 160, 120.0);
            print!("{}", report::train_text(&t));
            match report::write_model(&t.model) {
                Ok(p) => println!("wrote {}", p.display()),
                Err(e) => eprintln!("could not write the model: {}", e),
            }
            println!("train took {:.1} s", t0.elapsed().as_secs_f64());
        }
        "eval" => {
            let t0 = std::time::Instant::now();
            let arena = Arena::new();
            let retrain = !args.iter().any(|a| a == "--no-train");
            let train = if retrain {
                let t = report::train(&arena, SEED, 160, 160, 120.0);
                print!("{}", report::train_text(&t));
                if let Err(e) = report::write_model(&t.model) {
                    eprintln!("could not write the model: {}", e);
                }
                Some(t)
            } else {
                None
            };
            let model = train
                .as_ref()
                .map_or_else(report::load_model, |t| t.model.clone());
            let sizes = report::Sizes::full();
            let e = report::evaluate(&arena, &model, SEED, &sizes);
            println!("{}", e.mixed.text());
            let info = report::RunInfo {
                seed: SEED,
                sizes,
                machine: report::machine(),
                command: format!(
                    "cargo run -p valkyr-sim --release -- eval{}",
                    if retrain { "" } else { " --no-train" }
                ),
                runtime_s: t0.elapsed().as_secs_f64(),
                train,
            };
            let root = report::repo_root();
            let md = report::results_md(&e, &model, &info);
            let json = report::eval_json(&e, &model, &info);
            let r1 = report::write_generated(
                &root.join("examples").join("sim").join("RESULTS.md"),
                "valkyr-sim results",
                &md,
            );
            let r2 = report::write_json(
                &root.join("docs").join("data").join("eval.json"),
                &json,
                true,
            );
            for r in [r1, r2] {
                if let Err(e) = r {
                    eprintln!("write failed: {}", e);
                }
            }
            println!("eval took {:.1} s", info.runtime_s);
        }
        "demo" => {
            let arena = Arena::new();
            let v = report::demo(&arena, DEMO_SEED, 50.0);
            let p = report::repo_root()
                .join("docs")
                .join("data")
                .join("demo.json");
            match report::write_json(&p, &v, false) {
                Ok(()) => println!("wrote {}", p.display()),
                Err(e) => eprintln!("write failed: {}", e),
            }
        }
        "ml-demo" => {
            let arena = Arena::new();
            let cheat = valkyr_sim::profile::Cheat::HumanizedAimbot;
            let fixed: Option<u64> = args.get(2).and_then(|s| s.parse().ok());
            let mut pick = None;
            for seed in fixed.map_or(1..=40, |s| s..=s) {
                let (doc, (honest, cheater)) = report::ml_demo(&arena, seed, 45.0, cheat);
                if fixed.is_some() || (cheater && !honest) {
                    pick = Some((seed, doc));
                    break;
                }
            }
            let Some((seed, doc)) = pick else {
                eprintln!("no demo seed found");
                std::process::exit(1);
            };
            let p = report::repo_root()
                .join("docs")
                .join("data")
                .join("ml-demo.json");
            match report::write_json(&p, &doc, false) {
                Ok(()) => println!("wrote {} (seed {})", p.display(), seed),
                Err(e) => eprintln!("write failed: {}", e),
            }
        }
        "quick" => {
            let seed = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
            let n = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(6);
            print!("{}", valkyr_sim::quick_report(seed, n));
        }
        "diag" => {
            let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            let dur: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(120.0);
            let arena = Arena::new();
            let setup = valkyr_sim::eval::EngineSetup::new(valkyr_core::aim::default_model());
            let sc: Vec<Scenario> = (0..n)
                .map(|m| Scenario::new(5000 + m as u64, valkyr_sim::eval::mixed_roles(m), dur))
                .collect();
            let t0 = std::time::Instant::now();
            let outs = valkyr_sim::eval::run_batch(
                &arena,
                &setup,
                &sc,
                valkyr_sim::eval::default_threads(),
            );
            let mut table = valkyr_sim::eval::Table::default();
            for o in &outs {
                table.add(o);
            }
            println!("{} matches in {:?}", n, t0.elapsed());
            println!("{}", table.text());
            println!("honest rules: {:?}", table.honest_total().rules);
            println!(
                "honest review rules: {:?}",
                table.honest_total().review_rules
            );
            for (c, r) in &table.cheats {
                println!("{:<18} {:?}", c.name(), r.rules);
            }
            let mut feats: std::collections::BTreeMap<
                String,
                std::collections::BTreeMap<String, Vec<f64>>,
            > = Default::default();
            for o in &outs {
                for r in &o.players {
                    if let Some(rep) = &r.report {
                        let key = r.role.label();
                        for (k, v) in &rep.features {
                            feats
                                .entry(k.clone())
                                .or_default()
                                .entry(key.clone())
                                .or_default()
                                .push(*v);
                        }
                        feats
                            .entry("aim_p".into())
                            .or_default()
                            .entry(key.clone())
                            .or_default()
                            .push(rep.aim_probability);
                    }
                }
            }
            if let Ok(name) = std::env::var("VALKYR_FEATURE") {
                if let Some(by) = feats.get(&name) {
                    let mut honest: Vec<f64> = by
                        .iter()
                        .filter(|(k, _)| k.starts_with("honest"))
                        .flat_map(|(_, v)| v.iter().copied())
                        .collect();
                    honest.sort_by(|a, b| a.total_cmp(b));
                    println!(
                        "{} honest n={} lowest {:?} highest {:?}",
                        name,
                        honest.len(),
                        &honest[..honest.len().min(8)],
                        &honest[honest.len().saturating_sub(8)..]
                    );
                    for (k, v) in by.iter().filter(|(k, _)| !k.starts_with("honest")) {
                        let mut v = v.clone();
                        v.sort_by(|a, b| a.total_cmp(b));
                        println!("  {} {:?}", k, v);
                    }
                }
            }
            for (f, by) in &feats {
                let row: Vec<String> = by
                    .iter()
                    .map(|(k, v)| {
                        format!(
                            "{}={:.2}",
                            k.trim_start_matches("honest:"),
                            valkyr_sim::eval::median(v).unwrap_or(f64::NAN)
                        )
                    })
                    .collect();
                println!("{:<20} {}", f, row.join(" "));
            }
        }
        _ => {
            eprintln!("usage: valkyr-sim eval [--no-train] | train | demo | ml-demo [seed] | quick [seed] [matches] | diag [matches] [seconds]");
            std::process::exit(2);
        }
    }
}
