//! Information advantage analysis (wallhack, radar, ESP).
//!
//! The question is always: does this player behave as if they knew where
//! enemies are while the game gave them no way to know? Each frame the engine
//! tells this module, per enemy, whether the player had line of sight,
//! recently saw it, or recently heard it. Only enemies the player could not
//! know about count as hidden. Behavior toward hidden enemies is compared to
//! behavior toward phantom points (the same enemy rotated to a random bearing
//! around the player), so map knowledge and common angles cancel out.
//!
//! No single event produces a verdict: the score needs minimum exposure, and
//! the evidence lists every component with its weight.

use crate::event::PlayerId;
use crate::flag::{Category, Evidence, Flag};
use crate::math::{aim_error, angle_between, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Information advantage thresholds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InfoConfig {
    /// Master switch.
    pub enabled: bool,
    /// Enemies further than this (meters) are ignored.
    pub max_distance: f64,
    /// The crosshair within this angle (deg) of a hidden point is tracking it.
    pub track_deg: f64,
    /// An enemy seen within this window (ms) is still known.
    pub memory_ms: u64,
    /// An enemy heard within this window (ms) is still known.
    pub audio_memory_ms: u64,
    /// Crosshair error (deg) at the moment an unknown enemy appears that
    /// counts as a pre aim.
    pub preaim_deg: f64,
    /// Frames with hidden enemies needed before scoring.
    pub min_hidden_frames: u32,
    /// Appearances needed before scoring.
    pub min_appearances: u32,
    /// Weighted score that fires `info.wallhack`.
    pub score_threshold: f64,
    /// Weight of hidden tracking.
    pub w_track: f64,
    /// Weight of pre aiming.
    pub w_preaim: f64,
    /// Weight of pathing toward hidden enemies.
    pub w_path: f64,
    /// Weight of the visible versus hidden error correlation.
    pub w_corr: f64,
    /// Crosshair within this angle (deg) of a decoy is tracking it.
    pub decoy_deg: f64,
    /// Consecutive frames on a decoy that make one episode.
    pub decoy_frames: u32,
    /// Episodes that fire `info.decoy`.
    pub decoy_episodes: u32,
}

impl Default for InfoConfig {
    fn default() -> Self {
        InfoConfig {
            enabled: true,
            max_distance: 60.0,
            track_deg: 10.0,
            memory_ms: 2500,
            audio_memory_ms: 1500,
            preaim_deg: 4.0,
            min_hidden_frames: 600,
            min_appearances: 6,
            score_threshold: 0.75,
            w_track: 1.0,
            w_preaim: 1.0,
            w_path: 0.6,
            w_corr: 0.8,
            decoy_deg: 4.0,
            decoy_frames: 8,
            decoy_episodes: 2,
        }
    }
}

/// One enemy as seen from the player this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct EnemyView {
    /// Enemy id.
    pub id: PlayerId,
    /// Center of the enemy's body.
    pub center: Vec3,
    /// Line of sight right now.
    pub los: bool,
}

/// Per player information state.
#[derive(Clone, Debug, Default)]
pub struct InfoState {
    los_prev: BTreeMap<PlayerId, bool>,
    last_seen: BTreeMap<PlayerId, u64>,
    last_heard: BTreeMap<PlayerId, u64>,
    hidden_frames: u32,
    on_hidden: u32,
    on_phantom: u32,
    path_n: u32,
    path_enemy: f64,
    path_phantom: f64,
    err_hidden: (f64, u32),
    err_visible: (f64, u32),
    appearances: u32,
    preaims: u32,
    decoy_run: BTreeMap<u64, u32>,
    decoy_episodes: u32,
    frames: u32,
    flagged_wallhack: bool,
}

impl InfoState {
    /// Records that the player heard `source` at time `t`.
    pub fn heard(&mut self, source: PlayerId, t: u64) {
        self.last_heard.insert(source, t);
    }

    /// Current information features, omitted until enough exposure.
    pub fn features(&self) -> BTreeMap<String, f64> {
        let mut m = BTreeMap::new();
        if self.hidden_frames >= 100 {
            m.insert(
                "hidden_track_ratio".into(),
                (self.on_hidden as f64 + 2.0) / (self.on_phantom as f64 + 2.0),
            );
        }
        if self.appearances >= 3 {
            m.insert(
                "preaim_ratio".into(),
                self.preaims as f64 / self.appearances as f64,
            );
        }
        if self.path_n >= 100 {
            m.insert(
                "hidden_path".into(),
                (self.path_enemy - self.path_phantom) / self.path_n as f64,
            );
        }
        if self.err_hidden.1 >= 100 && self.err_visible.1 >= 30 {
            let h = self.err_hidden.0 / self.err_hidden.1 as f64;
            let v = self.err_visible.0 / self.err_visible.1 as f64;
            m.insert("vis_corr".into(), h / v.max(0.5));
        }
        if self.decoy_episodes > 0 {
            m.insert("decoy_episodes".into(), self.decoy_episodes as f64);
        }
        m
    }
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// Deterministic pseudo random bearing offset in [90, 270] degrees.
fn phantom_offset(player: PlayerId, enemy: PlayerId, t: u64) -> f64 {
    let mut z = player.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ enemy.rotate_left(17) ^ (t / 2000);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    90.0 + (z % 18_000) as f64 / 100.0
}

/// Rotates `p` around the vertical axis through `pivot`.
fn rotate_around(p: Vec3, pivot: Vec3, deg: f64) -> Vec3 {
    let (s, c) = deg.to_radians().sin_cos();
    let d = p.sub(pivot);
    pivot.add(Vec3::new(d.x * c + d.z * s, d.y, -d.x * s + d.z * c))
}

/// Updates information state for one frame of `player`.
#[allow(clippy::too_many_arguments)]
pub fn on_frame(
    cfg: &InfoConfig,
    st: &mut InfoState,
    player: PlayerId,
    t: u64,
    eye: Vec3,
    yaw: f64,
    pitch: f64,
    velocity: Vec3,
    enemies: &[EnemyView],
    decoys: &[(u64, Vec3)],
    out: &mut Vec<Flag>,
) {
    if !cfg.enabled {
        return;
    }
    st.frames += 1;
    let moving = velocity.horizontal_length() > 1.0;
    let hv = Vec3::new(velocity.x, 0.0, velocity.z);
    let mut nearest_hidden: Option<(f64, Vec3, Vec3)> = None;
    let mut any_hidden = false;
    for e in enemies {
        let dist = eye.distance(e.center);
        if dist > cfg.max_distance {
            st.los_prev.insert(e.id, e.los);
            continue;
        }
        let heard = st
            .last_heard
            .get(&e.id)
            .is_some_and(|h| t.saturating_sub(*h) <= cfg.audio_memory_ms);
        let seen = st
            .last_seen
            .get(&e.id)
            .is_some_and(|s| t.saturating_sub(*s) <= cfg.memory_ms);
        let err = aim_error(eye, yaw, pitch, e.center);
        if e.los {
            st.err_visible.0 += err;
            st.err_visible.1 += 1;
            let was = st.los_prev.get(&e.id).copied().unwrap_or(false);
            if !was && !heard && !seen {
                st.appearances += 1;
                if err <= cfg.preaim_deg {
                    st.preaims += 1;
                }
            }
            st.last_seen.insert(e.id, t);
        } else if !heard && !seen {
            any_hidden = true;
            let phantom = rotate_around(e.center, eye, phantom_offset(player, e.id, t));
            let perr = aim_error(eye, yaw, pitch, phantom);
            if err <= cfg.track_deg {
                st.on_hidden += 1;
            }
            if perr <= cfg.track_deg {
                st.on_phantom += 1;
            }
            st.err_hidden.0 += err;
            st.err_hidden.1 += 1;
            if nearest_hidden.map_or(true, |n| dist < n.0) {
                nearest_hidden = Some((dist, e.center, phantom));
            }
        }
        st.los_prev.insert(e.id, e.los);
    }
    if any_hidden {
        st.hidden_frames += 1;
    }
    if let (true, Some((_, enemy, phantom))) = (moving, nearest_hidden) {
        let to_e = enemy.sub(eye);
        let to_p = phantom.sub(eye);
        st.path_enemy += angle_between(hv, Vec3::new(to_e.x, 0.0, to_e.z))
            .to_radians()
            .cos();
        st.path_phantom += angle_between(hv, Vec3::new(to_p.x, 0.0, to_p.z))
            .to_radians()
            .cos();
        st.path_n += 1;
    }

    // Honeypots: decoys are never rendered by an honest client.
    for (id, center) in decoys {
        let run = st.decoy_run.entry(*id).or_insert(0);
        if aim_error(eye, yaw, pitch, *center) <= cfg.decoy_deg
            && eye.distance(*center) <= cfg.max_distance
        {
            *run += 1;
            if *run == cfg.decoy_frames {
                st.decoy_episodes += 1;
                if st.decoy_episodes >= cfg.decoy_episodes {
                    out.push(Flag::new(
                        "info.decoy",
                        Category::Information,
                        player,
                        t,
                        0.9,
                        format!(
                            "tracked a decoy that honest clients never render, {} separate times",
                            st.decoy_episodes
                        ),
                        vec![
                            Evidence::new(
                                "episodes",
                                st.decoy_episodes as f64,
                                cfg.decoy_episodes as f64,
                                "count",
                            ),
                            Evidence::info("decoy_id", *id as f64, "id"),
                        ],
                    ));
                    st.decoy_episodes = 0;
                }
            }
        } else {
            *run = 0;
        }
    }

    if st.frames % 50 == 0 && !st.flagged_wallhack {
        if let Some(flag) = score(cfg, st, player, t) {
            st.flagged_wallhack = true;
            out.push(flag);
        }
    }
}

/// Computes the weighted information score; returns a flag when it passes
/// the threshold with enough exposure.
pub fn score(cfg: &InfoConfig, st: &InfoState, player: PlayerId, t: u64) -> Option<Flag> {
    if st.hidden_frames < cfg.min_hidden_frames || st.appearances < cfg.min_appearances {
        return None;
    }
    let f = st.features();
    let mut parts: Vec<(&str, f64, f64, f64)> = Vec::new();
    if let Some(v) = f.get("hidden_track_ratio") {
        parts.push((
            "hidden_track_ratio",
            *v,
            sigmoid((v - 2.5) / 0.5),
            cfg.w_track,
        ));
    }
    if let Some(v) = f.get("preaim_ratio") {
        parts.push(("preaim_ratio", *v, sigmoid((v - 0.45) / 0.08), cfg.w_preaim));
    }
    if let Some(v) = f.get("hidden_path") {
        parts.push(("hidden_path", *v, sigmoid((v - 0.3) / 0.08), cfg.w_path));
    }
    if let Some(v) = f.get("vis_corr") {
        parts.push(("vis_corr", *v, sigmoid((2.0 - v) / 0.3), cfg.w_corr));
    }
    let wsum: f64 = parts.iter().map(|p| p.3).sum();
    if parts.len() < 2 || wsum <= 0.0 {
        return None;
    }
    let total = parts.iter().map(|p| p.2 * p.3).sum::<f64>() / wsum;
    if total < cfg.score_threshold {
        return None;
    }
    let mut ev = vec![Evidence::new("score", total, cfg.score_threshold, "score")];
    for (name, v, c, w) in &parts {
        ev.push(Evidence::info(
            &format!("{} (component {:.2}, weight {:.1})", name, c, w),
            *v,
            "feature",
        ));
    }
    ev.push(Evidence::info(
        "hidden_frames",
        st.hidden_frames as f64,
        "frames",
    ));
    ev.push(Evidence::info(
        "appearances",
        st.appearances as f64,
        "count",
    ));
    Some(Flag::new(
        "info.wallhack",
        Category::Information,
        player,
        t,
        total,
        format!(
            "behaves as if it knows where hidden enemies are: score {:.2} over {} hidden frames and {} appearances",
            total, st.hidden_frames, st.appearances
        ),
        ev,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::angles_of;

    fn run(track: bool) -> (InfoState, Vec<Flag>) {
        let cfg = InfoConfig::default();
        let mut st = InfoState::default();
        let mut out = vec![];
        let eye = Vec3::new(0.0, 1.6, 0.0);
        for i in 0..2000u64 {
            let t = i * 31;
            let ang = (i as f64 * 0.7) % 360.0;
            let enemy = Vec3::new(
                20.0 * ang.to_radians().sin(),
                1.0,
                20.0 * ang.to_radians().cos(),
            );
            let visible = i % 200 > 190;
            let (yaw, pitch) = if track {
                angles_of(enemy.sub(eye))
            } else {
                ((i as f64 * 3.1) % 360.0, 0.0)
            };
            on_frame(
                &cfg,
                &mut st,
                1,
                t,
                eye,
                yaw,
                pitch,
                Vec3::ZERO,
                &[EnemyView {
                    id: 2,
                    center: enemy,
                    los: visible,
                }],
                &[],
                &mut out,
            );
        }
        (st, out)
    }

    #[test]
    fn tracker_is_flagged_and_random_looker_is_not() {
        let (_, out) = run(true);
        assert!(out.iter().any(|f| f.rule == "info.wallhack"), "{:?}", out);
        let (st, out) = run(false);
        assert!(out.is_empty(), "{:?} {:?}", out, st.features());
    }

    #[test]
    fn decoy_episodes() {
        let cfg = InfoConfig::default();
        let mut st = InfoState::default();
        let mut out = vec![];
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let decoy = Vec3::new(0.0, 1.0, 20.0);
        let (yaw, pitch) = angles_of(decoy.sub(eye));
        for i in 0..40u64 {
            let y = if (i / 10) % 2 == 0 { yaw } else { yaw + 90.0 };
            on_frame(
                &cfg,
                &mut st,
                1,
                i * 31,
                eye,
                y,
                pitch,
                Vec3::ZERO,
                &[],
                &[(5, decoy)],
                &mut out,
            );
        }
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "info.decoy");
    }
}
