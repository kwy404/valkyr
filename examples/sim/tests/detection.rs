//! Detection regression test on fixed seeds.
//!
//! Every listed cheat plays in seeded matches next to honest players of all
//! archetypes. The thresholds are regression guards for these seeds: they
//! are set below what the current engine reaches, not claims about every
//! possible match. See `examples/sim/RESULTS.md` for the large evaluation.

use valkyr_core::Action;
use valkyr_sim::arena::Arena;
use valkyr_sim::eval::{honest_roles, run_batch, EngineSetup, MatchOutcome};
use valkyr_sim::profile::{Archetype, Cheat, Role};
use valkyr_sim::rng::mix;
use valkyr_sim::run::run_match;
use valkyr_sim::sim::{simulate, Scenario};

const SEED: u64 = 4242;
const SECONDS: f64 = 90.0;

/// Cheats checked, with the share of their players that must reach Review
/// and the share that must get at least one flag.
const EXPECT: [(Cheat, f64, f64); 9] = [
    (Cheat::Speedhack, 1.0, 1.0),
    (Cheat::Teleport, 1.0, 1.0),
    (Cheat::Fly, 1.0, 1.0),
    (Cheat::BlatantAimbot, 1.0, 1.0),
    (Cheat::FireRate, 1.0, 1.0),
    (Cheat::Replay, 1.0, 1.0),
    (Cheat::Dupe, 1.0, 1.0),
    // A triggerbot with a delay near 100 ms overlaps the fastest honest
    // players, and a decoy is only caught if the cheater happens to look
    // at it: both are flagged often but rarely reach Review in one match.
    (Cheat::Triggerbot, 0.0, 0.5),
    (Cheat::EspDecoy, 0.0, 0.25),
];

fn roles(cheats: &[Cheat], m: usize) -> Vec<Role> {
    let mut v = Vec::new();
    let mut c = cheats.iter();
    for slot in 0..10 {
        if slot % 3 == 1 {
            if let Some(ch) = c.next() {
                v.push(Role::Cheater(
                    *ch,
                    if slot % 2 == 0 {
                        Archetype::Average
                    } else {
                        Archetype::Skilled
                    },
                ));
                continue;
            }
        }
        v.push(Role::Honest(
            Archetype::CYCLE[(m * 7 + slot) % Archetype::CYCLE.len()],
        ));
    }
    v
}

fn scenarios() -> Vec<Scenario> {
    let cheats: Vec<Cheat> = EXPECT.iter().map(|e| e.0).collect();
    let mut out = Vec::new();
    // Every cheat three times, triggerbot and ESP six times.
    let mut list = Vec::new();
    for _ in 0..3 {
        list.extend(cheats.iter().copied());
        list.extend([Cheat::Triggerbot, Cheat::EspDecoy]);
    }
    for (m, chunk) in list.chunks(3).enumerate() {
        out.push(Scenario::new(mix(SEED, m as u64), roles(chunk, m), SECONDS));
    }
    for m in 0..6 {
        out.push(Scenario::new(
            mix(SEED, 100 + m as u64),
            honest_roles(m),
            SECONDS,
        ));
    }
    out
}

fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .clamp(1, 4)
}

#[test]
fn cheats_are_caught_and_honest_players_are_not_reviewed() {
    let arena = Arena::new();
    let setup = EngineSetup::new(valkyr_core::aim::default_model());
    let outs: Vec<MatchOutcome> = run_batch(&arena, &setup, &scenarios(), threads());
    let mut honest = 0;
    for o in &outs {
        for r in &o.players {
            if let Role::Honest(a) = r.role {
                honest += 1;
                assert!(
                    r.max_action < Action::Review,
                    "honest {} (seed {}, player {}) reached {:?} with {:?}",
                    a.name(),
                    o.seed,
                    r.id,
                    r.max_action,
                    r.rules
                );
            }
        }
    }
    assert!(honest >= 130, "only {} honest players", honest);
    for (cheat, review, flag) in EXPECT {
        let rs: Vec<_> = outs
            .iter()
            .flat_map(|o| o.players.iter())
            .filter(|r| r.role.cheat() == Some(cheat))
            .collect();
        assert!(rs.len() >= 3, "{} played {} times", cheat.name(), rs.len());
        let n = rs.len() as f64;
        let reviewed = rs.iter().filter(|r| r.reviewed()).count() as f64 / n;
        let flagged = rs.iter().filter(|r| r.flagged()).count() as f64 / n;
        assert!(
            reviewed >= review && flagged >= flag,
            "{}: reviewed {:.2} (need {:.2}), flagged {:.2} (need {:.2}); rules {:?}",
            cheat.name(),
            reviewed,
            review,
            flagged,
            flag,
            rs.iter().map(|r| &r.rules).collect::<Vec<_>>()
        );
    }
}

#[test]
fn simulation_and_recording_are_deterministic() {
    let arena = Arena::new();
    let sc = Scenario::new(
        mix(SEED, 7),
        roles(
            &[Cheat::BlatantAimbot, Cheat::Speedhack, Cheat::EspDecoy],
            1,
        ),
        30.0,
    );
    let a = simulate(&arena, &sc);
    let b = simulate(&arena, &sc);
    let ja = serde_json::to_string(&a.events).expect("json");
    assert_eq!(ja, serde_json::to_string(&b.events).expect("json"));

    let mut engine = EngineSetup::new(valkyr_core::aim::default_model()).engine(&arena);
    engine.start_recording();
    let mut live = Vec::new();
    run_match(&mut engine, &a, Some(&mut live));
    let rec = engine.take_recording().expect("recording");
    let replayed = rec.replay();
    assert!(!live.is_empty());
    assert_eq!(
        serde_json::to_string(&live).expect("json"),
        serde_json::to_string(&replayed).expect("json")
    );
    // The recording survives a round trip through JSON.
    let text = serde_json::to_string(&rec).expect("json");
    let back: valkyr_core::Recording = serde_json::from_str(&text).expect("parse");
    assert_eq!(
        serde_json::to_string(&back.replay()).expect("json"),
        serde_json::to_string(&replayed).expect("json")
    );
}
