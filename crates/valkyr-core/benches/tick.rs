//! Engine cost per player per server tick.
//!
//! Players run circles through an arena with walls, crates and foliage and
//! fire now and then (about one shot per player every two seconds, half of
//! them hits). Every tick each player sends one frame. The figure reported
//! is wall time spent in `Engine::ingest` divided by players and ticks.
//!
//! Run with `cargo bench -p valkyr-core --bench tick`.

#![forbid(unsafe_code)]

use std::time::Instant;
use valkyr_core::event::{Bone, Frame, Shot, Spawn, World};
use valkyr_core::{Aabb, Engine, Event, Vec3};

/// Small deterministic generator (xorshift64*).
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn arena() -> World {
    let mut w = World {
        floor_y: Some(0.0),
        ..World::default()
    };
    let b = |x0: f64, z0: f64, x1: f64, z1: f64, h: f64| {
        Aabb::new(Vec3::new(x0, 0.0, z0), Vec3::new(x1, h, z1))
    };
    // Outer walls.
    w.colliders.push(b(-33.0, -33.0, 33.0, -32.0, 4.0));
    w.colliders.push(b(-33.0, 32.0, 33.0, 33.0, 4.0));
    w.colliders.push(b(-33.0, -32.0, -32.0, 32.0, 4.0));
    w.colliders.push(b(32.0, -32.0, 33.0, 32.0, 4.0));
    // Crates and pillars on a grid, between the running circles.
    for i in -2..=2 {
        for j in -2..=2 {
            if (i + j) % 2 == 0 {
                let (x, z) = (f64::from(i) * 12.0 + 5.0, f64::from(j) * 12.0 + 5.0);
                let h = if (i * j) % 3 == 0 { 1.0 } else { 2.5 };
                w.colliders.push(b(x - 1.0, z - 1.0, x + 1.0, z + 1.0, h));
            }
        }
    }
    // Foliage that blocks sight only.
    for k in 0..6 {
        let x = -24.0 + 9.0 * f64::from(k);
        w.occluders.push(b(x, -2.0, x + 1.5, 2.0, 2.2));
    }
    w
}

/// Runs `seconds` of play for `players` at `hz` and returns nanoseconds per
/// player per tick spent in the engine (the first tenth is warm up).
fn run(players: u64, hz: u64, seconds: u64, seed: u64) -> f64 {
    let mut engine = Engine::default();
    engine.set_world(arena());
    let mut g = Gen(seed | 1);
    let dt = 1000 / hz;
    let ticks = seconds * 1000 / dt;
    let radius: Vec<f64> = (0..players).map(|i| 6.0 + (i % 5) as f64 * 4.5).collect();
    let phase: Vec<f64> = (0..players)
        .map(|_| g.unit() * std::f64::consts::TAU)
        .collect();
    let speed = 5.5;
    let pos = |i: usize, t: f64| {
        let a = phase[i] + speed / radius[i] * t / 1000.0;
        Vec3::new(radius[i] * a.cos(), 0.0, radius[i] * a.sin())
    };
    for i in 0..players {
        engine.ingest(&Event::Spawn(Spawn {
            player: i + 1,
            server_time_ms: 0,
            position: pos(i as usize, 0.0),
            team: 1 + (i % 2) as u32,
        }));
    }
    let mut spent = 0u128;
    let mut measured = 0u64;
    let warm = ticks / 10;
    for k in 1..=ticks {
        let t = k * dt;
        let mut events = Vec::with_capacity(players as usize + 2);
        for i in 0..players as usize {
            let p = pos(i, t as f64);
            let ahead = pos(i, t as f64 + 200.0);
            let yaw = (ahead.x - p.x).atan2(ahead.z - p.z).to_degrees();
            events.push(Event::Frame(Frame {
                player: i as u64 + 1,
                seq: k,
                client_time_ms: t,
                server_time_ms: t,
                position: p,
                yaw,
                pitch: 0.0,
                on_ground: true,
                jump: false,
            }));
            if g.unit() < dt as f64 / 2000.0 {
                // An enemy: players alternate teams by id.
                let enemy = (i as u64 + 1 + 2 * (g.next() % (players / 2).max(1))) % players + 1;
                let hit = g.unit() < 0.5;
                events.push(Event::Shot(Shot {
                    player: i as u64 + 1,
                    server_time_ms: t + 1,
                    client_time_ms: t + 1,
                    weapon: 1,
                    yaw,
                    pitch: 0.0,
                    target: if hit { Some(enemy) } else { None },
                    bone: if hit { Some(Bone::Body) } else { None },
                    latency_ms: 40,
                }));
            }
        }
        let t0 = Instant::now();
        for e in &events {
            std::hint::black_box(engine.ingest(e));
        }
        if k > warm {
            spent += t0.elapsed().as_nanos();
            measured += 1;
        }
    }
    spent as f64 / (measured.max(1) * players) as f64
}

fn main() {
    println!(
        "valkyr-core tick benchmark: ns per player per tick (best of 3 runs of 30 s game time)"
    );
    println!("{:>8} {:>6} {:>14}", "players", "hz", "ns/player/tick");
    for hz in [32u64, 64] {
        for players in [10u64, 32, 64] {
            let best = (0..3)
                .map(|r| run(players, hz, 30, 0x5EED + r))
                .fold(f64::INFINITY, f64::min);
            println!("{:>8} {:>6} {:>14.0}", players, hz, best);
        }
    }
}
