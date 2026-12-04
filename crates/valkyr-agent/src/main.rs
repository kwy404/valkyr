//! `valkyr-agent`: the local valkyr service.
//!
//! ```text
//! valkyr-agent run  [--dir PATH] [--demo]
//! valkyr-agent help
//! ```

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use valkyr_agent::agent::Agent;
use valkyr_agent::config::AgentConfig;
use valkyr_agent::sensor::{self, sim::SimSensor};
use valkyr_agent::{demo, server};

fn usage() -> ! {
    eprintln!("usage: valkyr-agent run [--dir PATH] [--demo]");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("run") {
        usage();
    }
    let mut dir = valkyr_ipc::endpoint::default_dir();
    let mut demo_mode = false;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => dir = PathBuf::from(it.next().unwrap_or_else(|| usage())),
            "--demo" => demo_mode = true,
            _ => usage(),
        }
    }
    let cfg = match AgentConfig::load(&dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("valkyr-agent: {e}");
            std::process::exit(1)
        }
    };
    let (agent, injector) = if demo_mode {
        let seed = valkyr_driver_identity::dev_seed();
        let (s, inj) = SimSensor::new(seed, false);
        let pk = valkyr_driver_identity::public_key_of(&seed);
        let mut a = Agent::new(None, Box::new(s), Some(pk));
        demo::seed(&mut a);
        (a, Some(inj))
    } else {
        let (s, pinned) = sensor::for_platform(&cfg);
        (Agent::new(Some(dir.clone()), s, pinned), None)
    };
    let agent = Arc::new(Mutex::new(agent));
    agent
        .lock()
        .expect("fresh lock")
        .set_update_manifest(cfg.update_manifest.clone());
    let running = match server::start(agent.clone(), &dir) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("valkyr-agent: cannot listen: {e}");
            std::process::exit(1)
        }
    };
    eprintln!(
        "valkyr-agent listening ({:?}), data in {}",
        running.endpoint,
        running.dir.display()
    );
    if let Some(inj) = injector {
        demo::simulate_game(dir.clone(), inj);
    }
    loop {
        std::thread::park();
    }
}
