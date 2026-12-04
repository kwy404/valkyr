//! Full handshake between a `ClientSession` and a `SessionVerifier` in one
//! process. In a real game the JSON strings travel over the network.
//!
//! Run with `cargo run -p valkyr-client --example heartbeat`.

use std::time::Duration;
use valkyr_client::clock::wall_ms;
use valkyr_client::integrity::code_hash;
use valkyr_client::{
    Challenge, ClientConfig, ClientSession, Heartbeat, HeartbeatReport, Hello, Hex32, Scheduler,
    SessionVerifier, SignalCollector, SignalConfig, VerifierConfig,
};

fn main() {
    let build_hash = Hex32([0x42; 32]);
    let manifest_root = Hex32([0x24; 32]);

    // Client side: session key and signal collector.
    let mut client = ClientSession::new(ClientConfig {
        build_hash,
        manifest_root,
        rotate_every: 2,
    })
    .expect("os random generator");
    let mut collector = SignalCollector::new(SignalConfig::default());
    let mut scheduler = Scheduler::new(Duration::from_secs(10), 25);

    // 1. Client -> server: hello.
    let hello_json = serde_json::to_string(&client.hello()).unwrap();
    println!("hello: {hello_json}");

    // Server side: accept the hello.
    let hello: Hello = serde_json::from_str(&hello_json).unwrap();
    let config = VerifierConfig {
        allowed_builds: vec![build_hash],
        expected_manifest_root: Some(manifest_root),
        rotate_after: 2,
        ..VerifierConfig::default()
    };
    let mut server = SessionVerifier::new(&hello, config, wall_ms()).expect("hello accepted");

    for round in 1..=3 {
        // 2. Server -> client: challenge.
        let challenge_json =
            serde_json::to_string(&server.issue_challenge(wall_ms()).unwrap()).unwrap();
        println!("challenge {round}: {challenge_json}");

        // 3. Client -> server: signed heartbeat.
        let challenge: Challenge = serde_json::from_str(&challenge_json).unwrap();
        client.handle_challenge(&challenge);
        collector
            .clock_mut()
            .observe_server_time(challenge.server_time_ms);
        let signals = collector.collect();
        let heartbeat = client.heartbeat(signals, code_hash()).unwrap();
        let heartbeat_json = serde_json::to_string(&heartbeat).unwrap();
        println!("heartbeat {round}: {heartbeat_json}");

        // 4. Server verifies.
        let heartbeat: Heartbeat = serde_json::from_str(&heartbeat_json).unwrap();
        let report: HeartbeatReport = server.verify(&heartbeat, wall_ms());
        println!(
            "report {round}: {}",
            serde_json::to_string(&report).unwrap()
        );
        for p in &report.problems {
            println!("  problem: {p}");
        }
        println!(
            "  next check in {:?} (a real game would wait)",
            scheduler.next_delay()
        );
    }

    // A replayed heartbeat is refused.
    let challenge = server.issue_challenge(wall_ms()).unwrap();
    client.handle_challenge(&challenge);
    let hb = client.heartbeat(collector.collect(), None).unwrap();
    assert!(server.verify(&hb, wall_ms()).ok);
    let replay = server.verify(&hb, wall_ms());
    println!("replay: ok={} problems={:?}", replay.ok, replay.problems);
}
