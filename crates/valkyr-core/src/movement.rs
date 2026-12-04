//! Movement physics checks: speed, flight, jump height, noclip, teleport,
//! ground spoofing, scripted bunny hops and impossible view angles.

use crate::event::{Frame, World};
use crate::flag::{severity_from_ratio, Category, Evidence, Flag};
use crate::math::{wrap_deg, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Movement thresholds. Defaults fit a typical shooter with 7 m/s running.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MovementConfig {
    /// Master switch.
    pub enabled: bool,
    /// Fastest legitimate horizontal speed in m/s.
    pub max_speed: f64,
    /// Fraction above `max_speed` tolerated (jitter, float error).
    pub speed_tolerance: f64,
    /// Length of the sliding window used for speed, in ms.
    pub speed_window_ms: u64,
    /// The window is measured on the client clock (exact even when packets
    /// arrive in bursts after a lag spike). It may exceed the server span
    /// by at most this much; a client clock that runs fast for longer is
    /// caught by `network.timescale`.
    pub latency_allowance_ms: u64,
    /// Speed is only judged once the window covers at least this span.
    pub min_window_ms: u64,
    /// Violation level at which `movement.speed` fires.
    pub speed_buffer: f64,
    /// Gravity in m/s^2.
    pub gravity: f64,
    /// Highest legitimate jump in meters.
    pub max_jump_height: f64,
    /// Extra height tolerated above `max_jump_height`.
    pub height_tolerance: f64,
    /// Time after the expected apex before hovering counts, in ms.
    pub hover_grace_ms: u64,
    /// Airborne time without descending that fires `movement.fly`, in ms.
    pub hover_limit_ms: u64,
    /// A single step longer than this (meters) without a spawn is a teleport.
    pub teleport_distance: f64,
    /// Colliders are shrunk by this skin before noclip tests.
    pub collider_skin: f64,
    /// Noclip is tested on a segment this far above the feet, so stepping
    /// onto low ledges is not a violation.
    pub noclip_probe_height: f64,
    /// Feet within this distance above a surface count as supported.
    pub ground_tolerance: f64,
    /// Consecutive unsupported frames claiming ground that fire
    /// `movement.ground_spoof`.
    pub ground_spoof_frames: u32,
    /// Hops needed before bunny hop timing is judged.
    pub bhop_min_hops: u32,
    /// Share of frame perfect, spam free jumps that fires `movement.bhop`.
    pub bhop_perfect_ratio: f64,
    /// Highest legitimate absolute pitch in degrees.
    pub max_pitch: f64,
    /// Total rotation in degrees within `spin_window_ms` that fires
    /// `view.spin`.
    pub spin_degrees: f64,
    /// Window for spin detection in ms.
    pub spin_window_ms: u64,
}

impl Default for MovementConfig {
    fn default() -> Self {
        MovementConfig {
            enabled: true,
            max_speed: 7.0,
            speed_tolerance: 0.1,
            speed_window_ms: 1000,
            latency_allowance_ms: 1000,
            min_window_ms: 500,
            speed_buffer: 3.0,
            gravity: 20.0,
            max_jump_height: 1.3,
            height_tolerance: 0.25,
            hover_grace_ms: 250,
            hover_limit_ms: 450,
            teleport_distance: 10.0,
            collider_skin: 0.05,
            noclip_probe_height: 0.6,
            ground_tolerance: 0.15,
            ground_spoof_frames: 20,
            bhop_min_hops: 8,
            bhop_perfect_ratio: 0.9,
            max_pitch: 90.0,
            spin_degrees: 1800.0,
            spin_window_ms: 600,
        }
    }
}

#[derive(Clone, Debug)]
struct Step {
    server_ms: u64,
    client_ms: u64,
    dist: f64,
}

/// A landing whose jump timing is still being observed.
#[derive(Clone, Debug)]
struct PendingHop {
    spam_before: bool,
    frames_since: u32,
    first_press: Option<u32>,
}

/// Per player movement state.
#[derive(Clone, Debug, Default)]
pub struct MovementState {
    last: Option<Frame>,
    steps: VecDeque<Step>,
    path: f64,
    speed_level: f64,
    airborne: bool,
    takeoff_ms: u64,
    takeoff_client_ms: u64,
    takeoff_y: f64,
    apex_y: f64,
    jump_flagged: bool,
    hover_ms: u64,
    spoof_frames: u32,
    jump_history: VecDeque<bool>,
    jump_down_frames: VecDeque<bool>,
    pending_hop: Option<PendingHop>,
    yaw_steps: VecDeque<(u64, f64)>,
}

impl MovementState {
    /// Forgets history after a spawn or authorized teleport.
    pub fn reset(&mut self, position: Vec3, server_ms: u64) {
        self.steps.clear();
        self.path = 0.0;
        self.speed_level = 0.0;
        self.airborne = false;
        self.hover_ms = 0;
        self.spoof_frames = 0;
        self.takeoff_y = position.y;
        self.takeoff_ms = server_ms;
        if let Some(last) = self.last.as_mut() {
            last.position = position;
            last.server_time_ms = server_ms;
        }
    }

    /// Last accepted frame.
    pub fn last(&self) -> Option<&Frame> {
        self.last.as_ref()
    }
}

/// Height of the highest supporting surface under `p`, if any.
fn support_height(world: &World, p: Vec3, tol: f64) -> Option<f64> {
    let mut best = world.floor_y.filter(|f| p.y >= f - tol);
    for c in &world.colliders {
        let inside_xz = p.x >= c.min.x && p.x <= c.max.x && p.z >= c.min.z && p.z <= c.max.z;
        if inside_xz && p.y >= c.max.y - tol {
            best = Some(best.map_or(c.max.y, |b: f64| b.max(c.max.y)));
        }
    }
    best
}

/// Runs every movement and view rule for one frame.
pub fn check(
    cfg: &MovementConfig,
    world: &World,
    st: &mut MovementState,
    f: &Frame,
    out: &mut Vec<Flag>,
) {
    if !cfg.enabled {
        st.last = Some(f.clone());
        return;
    }
    let p = f.player;
    let t = f.server_time_ms;
    // View angles first: they do not depend on history.
    if !f.pitch.is_finite() || f.pitch.abs() > cfg.max_pitch + 0.01 {
        out.push(Flag::new(
            "view.pitch",
            Category::View,
            p,
            t,
            1.0,
            format!(
                "pitch {:.1} deg is outside the reachable range of +-{:.0} deg",
                f.pitch, cfg.max_pitch
            ),
            vec![Evidence::new(
                "abs_pitch",
                f.pitch.abs(),
                cfg.max_pitch,
                "deg",
            )],
        ));
    }
    if !f.position.is_finite() || !f.yaw.is_finite() {
        out.push(Flag::new(
            "movement.invalid",
            Category::Movement,
            p,
            t,
            1.0,
            "non finite position or yaw".into(),
            vec![],
        ));
        return;
    }
    let Some(prev) = st.last.clone() else {
        st.takeoff_y = f.position.y;
        st.last = Some(f.clone());
        return;
    };
    if f.server_time_ms < prev.server_time_ms {
        // Out of order delivery is handled by the network checks.
        return;
    }

    // Spin bots: huge sustained rotation.
    let dyaw = wrap_deg(f.yaw - prev.yaw).abs();
    st.yaw_steps.push_back((t, dyaw));
    while st
        .yaw_steps
        .front()
        .is_some_and(|(ts, _)| t.saturating_sub(*ts) > cfg.spin_window_ms)
    {
        st.yaw_steps.pop_front();
    }
    let spun: f64 = st.yaw_steps.iter().map(|(_, d)| d).sum();
    if spun > cfg.spin_degrees {
        out.push(Flag::new(
            "view.spin",
            Category::View,
            p,
            t,
            severity_from_ratio(spun / cfg.spin_degrees, 2.0),
            format!(
                "rotated {:.0} deg in {} ms, no hand on a mouse does that",
                spun, cfg.spin_window_ms
            ),
            vec![Evidence::new("rotation", spun, cfg.spin_degrees, "deg")],
        ));
        st.yaw_steps.clear();
    }

    let step = f.position.sub(prev.position);
    let hdist = step.horizontal_length();
    let dist = step.length();

    // Teleport: one step far beyond anything a tick allows.
    if dist > cfg.teleport_distance {
        let dt = f.client_time_ms.saturating_sub(prev.client_time_ms).max(1);
        out.push(Flag::new(
            "movement.teleport",
            Category::Movement,
            p,
            t,
            severity_from_ratio(dist / cfg.teleport_distance, 3.0),
            format!(
                "moved {:.1} m in one update ({} ms) without a server teleport",
                dist, dt
            ),
            vec![
                Evidence::new("step", dist, cfg.teleport_distance, "m"),
                Evidence::info("client_dt", dt as f64, "ms"),
            ],
        ));
        st.reset(f.position, t);
        st.last = Some(f.clone());
        return;
    }

    // Noclip: the step passes through solid geometry.
    let probe = Vec3::new(0.0, cfg.noclip_probe_height, 0.0);
    for c in &world.colliders {
        let solid = c.inflate(-cfg.collider_skin);
        let (a, b) = (prev.position.add(probe), f.position.add(probe));
        if solid.segment_hit(a, b).is_some() || solid.contains(b) {
            out.push(Flag::new(
                "movement.noclip",
                Category::Movement,
                p,
                t,
                1.0,
                format!(
                    "path from ({:.1}, {:.1}, {:.1}) to ({:.1}, {:.1}, {:.1}) crosses a solid collider",
                    prev.position.x, prev.position.y, prev.position.z, f.position.x, f.position.y, f.position.z
                ),
                vec![Evidence::info("step", dist, "m")],
            ));
            break;
        }
    }

    // Speed over a sliding window with lag compensated time span.
    st.steps.push_back(Step {
        server_ms: t,
        client_ms: f.client_time_ms,
        dist: hdist,
    });
    st.path += hdist;
    while st.steps.len() > 1
        && f.client_time_ms.saturating_sub(st.steps[0].client_ms) > cfg.speed_window_ms
    {
        let s = st.steps.pop_front().expect("non empty");
        st.path -= s.dist;
    }
    if let Some(first) = st.steps.front() {
        let base_server = first.server_ms;
        let base_client = first.client_ms;
        // Distance of the first step was covered before it; use the previous
        // sample time as the window start.
        let server_span = t.saturating_sub(base_server) as f64;
        let client_span = f.client_time_ms.saturating_sub(base_client) as f64;
        let path = st.path - first.dist;
        let span = client_span.min(server_span + cfg.latency_allowance_ms as f64);
        if span >= cfg.min_window_ms as f64 {
            let allowed = cfg.max_speed * (1.0 + cfg.speed_tolerance) * span / 1000.0;
            let ratio = path / allowed.max(1e-9);
            if ratio > 1.0 {
                st.speed_level += (ratio - 1.0) * 10.0;
            } else {
                st.speed_level = (st.speed_level - 0.5).max(0.0);
            }
            if st.speed_level >= cfg.speed_buffer {
                let speed = path / (span / 1000.0);
                out.push(Flag::new(
                    "movement.speed",
                    Category::Movement,
                    p,
                    t,
                    severity_from_ratio(ratio, 1.6),
                    format!(
                        "averaged {:.2} m/s over {:.0} ms, limit {:.2} m/s with tolerance",
                        speed,
                        span,
                        cfg.max_speed * (1.0 + cfg.speed_tolerance)
                    ),
                    vec![
                        Evidence::new(
                            "speed",
                            speed,
                            cfg.max_speed * (1.0 + cfg.speed_tolerance),
                            "m/s",
                        ),
                        Evidence::info("window", span, "ms"),
                    ],
                ));
                st.speed_level = 0.0;
            }
        }
    }

    // Ground: verified against geometry when the game declared any.
    let support = support_height(world, f.position, cfg.ground_tolerance);
    let grounded = if world.has_geometry() {
        support.is_some_and(|h| f.position.y - h <= cfg.ground_tolerance)
    } else {
        f.on_ground
    };
    if world.has_geometry() && f.on_ground && !grounded {
        st.spoof_frames += 1;
        if st.spoof_frames == cfg.ground_spoof_frames {
            let height = support.map_or(f64::NAN, |h| f.position.y - h);
            out.push(Flag::new(
                "movement.ground_spoof",
                Category::Movement,
                p,
                t,
                0.6,
                format!(
                    "claimed to stand on ground for {} frames with no surface below",
                    st.spoof_frames
                ),
                vec![
                    Evidence::new(
                        "frames",
                        st.spoof_frames as f64,
                        cfg.ground_spoof_frames as f64,
                        "frames",
                    ),
                    Evidence::info("height_above_support", height, "m"),
                ],
            ));
        }
    } else {
        st.spoof_frames = 0;
    }

    if !grounded {
        if !st.airborne {
            st.airborne = true;
            st.takeoff_ms = prev.server_time_ms;
            st.takeoff_client_ms = prev.client_time_ms;
            st.takeoff_y = prev.position.y;
            st.apex_y = prev.position.y;
            st.jump_flagged = false;
            st.hover_ms = 0;
        }
        st.apex_y = st.apex_y.max(f.position.y);
        let rise = st.apex_y - st.takeoff_y;
        let limit = cfg.max_jump_height + cfg.height_tolerance;
        if rise > limit && !st.jump_flagged {
            st.jump_flagged = true;
            out.push(Flag::new(
                "movement.jump",
                Category::Movement,
                p,
                t,
                severity_from_ratio(rise / limit, 3.0),
                format!(
                    "rose {:.2} m above takeoff, the highest legal jump is {:.2} m",
                    rise, cfg.max_jump_height
                ),
                vec![Evidence::new("rise", rise, limit, "m")],
            ));
        }
        // Air time runs on the client clock: after a lag spike the frames of
        // a normal jump arrive in a burst, and server time between them says
        // nothing about how long the player stayed up. A client clock that
        // runs fast is caught by `network.timescale`, one that runs slow
        // inflates the speed measured by `movement.speed`.
        let t_up_ms = ((2.0 * cfg.max_jump_height / cfg.gravity).sqrt() * 1000.0) as u64;
        let elapsed = f.client_time_ms.saturating_sub(st.takeoff_client_ms);
        if elapsed > t_up_ms + cfg.hover_grace_ms {
            if f.position.y >= prev.position.y - 0.005 {
                st.hover_ms += f
                    .client_time_ms
                    .saturating_sub(prev.client_time_ms)
                    .min(250);
            } else {
                st.hover_ms = 0;
            }
            if st.hover_ms >= cfg.hover_limit_ms {
                out.push(Flag::new(
                    "movement.fly",
                    Category::Movement,
                    p,
                    t,
                    severity_from_ratio(st.hover_ms as f64 / cfg.hover_limit_ms as f64, 4.0),
                    format!(
                        "airborne for {} ms without falling for {} ms, gravity is {:.1} m/s^2",
                        elapsed, st.hover_ms, cfg.gravity
                    ),
                    vec![
                        Evidence::new("hover", st.hover_ms as f64, cfg.hover_limit_ms as f64, "ms"),
                        Evidence::info("airborne", elapsed as f64, "ms"),
                    ],
                ));
                st.hover_ms = 0;
            }
        }
    } else if st.airborne {
        // Landing. The recent jump presses are kept: presses in the frames
        // just before touching down (scroll wheel spam) are what tells a
        // human apart from a frame perfect script below.
        st.airborne = false;
    }

    // Bunny hop timing: a single jump press at touch down, with no presses
    // in the frames before it, every single time. Touch down is the landing
    // frame or the one after it: the landing frame is the first one within
    // the ground tolerance, which can be one frame before actual contact.
    // Only hop attempts count: landings with a press within three frames
    // before or after. A landing without any press is the player walking
    // on, not a hop.
    st.jump_down_frames.push_back(f.jump);
    if st.jump_down_frames.len() > 4 {
        st.jump_down_frames.pop_front();
    }
    let landed_now = grounded && prev_airborne_before(st, &prev, world, cfg);
    let mut judged = None;
    if let Some(h) = st.pending_hop.as_mut() {
        h.frames_since += 1;
        if f.jump && h.first_press.is_none() {
            h.first_press = Some(h.frames_since);
        }
        if h.frames_since >= 3 || landed_now {
            let h = st.pending_hop.take().expect("pending hop");
            if h.spam_before || h.first_press.is_some() {
                judged = Some(!h.spam_before && h.first_press.is_some_and(|k| k <= 1));
            }
        }
    }
    if let Some(perfect) = judged {
        st.jump_history.push_back(perfect);
        if st.jump_history.len() > 16 {
            st.jump_history.pop_front();
        }
        let hops = st.jump_history.len() as u32;
        if hops >= cfg.bhop_min_hops {
            let ratio = st.jump_history.iter().filter(|x| **x).count() as f64 / hops as f64;
            if ratio >= cfg.bhop_perfect_ratio {
                out.push(Flag::new(
                    "movement.bhop",
                    Category::Movement,
                    p,
                    t,
                    0.5 + 0.5 * ratio,
                    format!(
                        "{:.0}% of the last {} landings were followed by a single frame perfect jump",
                        ratio * 100.0,
                        hops
                    ),
                    vec![Evidence::new("perfect_ratio", ratio, cfg.bhop_perfect_ratio, "share")],
                ));
                st.jump_history.clear();
            }
        }
    }
    if landed_now {
        let spam_before = st.jump_down_frames.iter().rev().skip(1).any(|j| *j);
        st.pending_hop = Some(PendingHop {
            spam_before,
            frames_since: 0,
            first_press: f.jump.then_some(0),
        });
    }
    st.last = Some(f.clone());
}

fn prev_airborne_before(
    st: &MovementState,
    prev: &Frame,
    world: &World,
    cfg: &MovementConfig,
) -> bool {
    // `st.airborne` is already false after landing; check the previous frame.
    let _ = st;
    if world.has_geometry() {
        support_height(world, prev.position, cfg.ground_tolerance)
            .map_or(true, |h| prev.position.y - h > cfg.ground_tolerance)
    } else {
        !prev.on_ground
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Aabb;

    fn frame(seq: u64, t: u64, pos: Vec3, ground: bool) -> Frame {
        Frame {
            player: 1,
            seq,
            client_time_ms: t,
            server_time_ms: t + 40,
            position: pos,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: ground,
            jump: false,
        }
    }

    fn run(world: &World, frames: &[Frame]) -> Vec<Flag> {
        let cfg = MovementConfig::default();
        let mut st = MovementState::default();
        let mut out = Vec::new();
        for f in frames {
            check(&cfg, world, &mut st, f, &mut out);
        }
        out
    }

    #[test]
    fn honest_running_is_clean_and_speedhack_is_not() {
        let w = World {
            floor_y: Some(0.0),
            ..World::default()
        };
        let honest: Vec<Frame> = (0..200)
            .map(|i| frame(i, i * 50, Vec3::new(i as f64 * 0.35, 0.0, 0.0), true))
            .collect();
        assert!(run(&w, &honest).is_empty());
        let fast: Vec<Frame> = (0..200)
            .map(|i| frame(i, i * 50, Vec3::new(i as f64 * 0.5, 0.0, 0.0), true))
            .collect();
        let flags = run(&w, &fast);
        assert!(flags.iter().any(|f| f.rule == "movement.speed"));
    }

    #[test]
    fn lag_burst_is_tolerated() {
        let w = World {
            floor_y: Some(0.0),
            ..World::default()
        };
        let mut frames = Vec::new();
        for i in 0..200u64 {
            let mut f = frame(i, i * 50, Vec3::new(i as f64 * 0.34, 0.0, 0.0), true);
            // Frames 60..70 arrive together after a 500 ms spike.
            if (60..70).contains(&i) {
                f.server_time_ms = 70 * 50 + 40 + (i - 60);
            }
            frames.push(f);
        }
        let flags = run(&w, &frames);
        assert!(flags.is_empty(), "{:?}", flags);
    }

    #[test]
    fn teleport_noclip_fly_jump() {
        let wall = Aabb::new(Vec3::new(5.0, 0.0, -5.0), Vec3::new(6.0, 3.0, 5.0));
        let w = World {
            colliders: vec![wall],
            floor_y: Some(0.0),
            ..World::default()
        };
        let tp = vec![
            frame(0, 0, Vec3::ZERO, true),
            frame(1, 50, Vec3::new(0.0, 0.0, 30.0), true),
        ];
        assert_eq!(run(&w, &tp)[0].rule, "movement.teleport");
        let through: Vec<Frame> = (0..30)
            .map(|i| frame(i, i * 50, Vec3::new(i as f64 * 0.3, 0.0, 0.0), true))
            .collect();
        assert!(run(&w, &through)
            .iter()
            .any(|f| f.rule == "movement.noclip"));
        let fly: Vec<Frame> = (0..60)
            .map(|i| {
                frame(
                    i,
                    i * 50,
                    Vec3::new(-10.0, (i as f64 * 0.2).min(3.0), 0.0),
                    false,
                )
            })
            .collect();
        let flags = run(&w, &fly);
        assert!(flags.iter().any(|f| f.rule == "movement.fly"));
        assert!(flags.iter().any(|f| f.rule == "movement.jump"));
    }

    #[test]
    fn normal_jump_is_clean() {
        let w = World {
            floor_y: Some(0.0),
            ..World::default()
        };
        let g = 20.0;
        let v0 = (2.0 * g * 1.2f64).sqrt();
        let mut frames = Vec::new();
        for i in 0..40u64 {
            let tt = i as f64 * 0.05;
            let y = (v0 * tt - 0.5 * g * tt * tt).max(0.0);
            frames.push(frame(i, i * 50, Vec3::new(0.0, y, 0.0), y <= 0.0 && i > 0));
        }
        assert!(run(&w, &frames).is_empty(), "{:?}", run(&w, &frames));
    }

    /// Hops of 22 frames at 32 Hz. `presses(k)` says whether jump is held on
    /// frame `k` of a hop, where frame 0 is the landing frame.
    fn hops(presses: impl Fn(u64, u64) -> bool) -> Vec<Frame> {
        let g = 20.0;
        let v0 = (2.0 * g * 1.2f64).sqrt();
        let mut frames = Vec::new();
        let mut i = 0u64;
        for hop in 0..12u64 {
            for k in 0..22u64 {
                let tt = k as f64 / 32.0;
                let y = (v0 * tt - 0.5 * g * tt * tt).max(0.0);
                let t = i * 31;
                let mut f = frame(i, t, Vec3::new(i as f64 * 0.2, y, 0.0), y <= 0.0);
                f.jump = presses(hop, k);
                frames.push(f);
                i += 1;
            }
        }
        frames
    }

    #[test]
    fn scripted_bhop_is_flagged_and_scroll_wheel_is_not() {
        let w = World {
            floor_y: Some(0.0),
            ..World::default()
        };
        // A script presses jump exactly on the landing frame and nowhere else.
        let script = hops(|_, k| k == 0);
        assert!(run(&w, &script).iter().any(|f| f.rule == "movement.bhop"));
        // Scroll wheel: a burst of presses that starts a few frames early.
        let scroll = hops(|hop, k| {
            let start = 19 + hop % 2;
            k == 0 || (start..22).contains(&k)
        });
        let flags = run(&w, &scroll);
        assert!(
            !flags.iter().any(|f| f.rule == "movement.bhop"),
            "{:?}",
            flags
        );
    }

    #[test]
    fn pitch_and_spin() {
        let w = World::default();
        let mut f = frame(0, 0, Vec3::ZERO, true);
        f.pitch = 120.0;
        assert_eq!(run(&w, &[f])[0].rule, "view.pitch");
        let spin: Vec<Frame> = (0..20)
            .map(|i| {
                let mut f = frame(i, i * 16, Vec3::ZERO, true);
                f.yaw = wrap_deg(i as f64 * 170.0);
                f
            })
            .collect();
        assert!(run(&w, &spin).iter().any(|f| f.rule == "view.spin"));
    }
}
