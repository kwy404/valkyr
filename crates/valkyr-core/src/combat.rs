//! Combat checks: fire rate, cooldowns and server side hit validation with
//! latency rewind against hitbox history, range, shots through walls and
//! silent aim (shot direction that disagrees with the view).

use crate::event::{AbilityUse, Frame, PlayerId, Shot, World};
use crate::flag::{severity_from_ratio, Category, Evidence, Flag};
use crate::math::{aim_error, direction, Aabb, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// A weapon the game declares.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeaponSpec {
    /// Weapon id used in `Shot::weapon`.
    pub id: u32,
    /// Shortest legitimate time between two shots in ms.
    pub min_interval_ms: u64,
    /// Longest range at which the weapon can hit, in meters.
    pub max_range: f64,
    /// Whether holding the trigger fires repeatedly (no timing entropy check).
    #[serde(default)]
    pub automatic: bool,
}

/// An ability with a cooldown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AbilitySpec {
    /// Ability id used in `AbilityUse::ability`.
    pub id: u32,
    /// Cooldown in ms.
    pub cooldown_ms: u64,
}

/// Combat thresholds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatConfig {
    /// Master switch.
    pub enabled: bool,
    /// Declared weapons. Shots with unknown ids use the first entry.
    pub weapons: Vec<WeaponSpec>,
    /// Declared abilities.
    pub abilities: Vec<AbilitySpec>,
    /// Shots may come this much earlier than the weapon allows (timer
    /// rounding) without counting as a violation, in ms.
    pub fire_rate_tolerance_ms: u64,
    /// Violations within the last 10 shots that fire `combat.fire_rate`.
    pub fire_rate_violations: usize,
    /// Cooldown slack in ms.
    pub cooldown_tolerance_ms: u64,
    /// Longest latency the server rewinds for, in ms.
    pub max_rewind_ms: u64,
    /// Client side interpolation delay added to the rewind, in ms.
    pub interp_delay_ms: u64,
    /// Hit validation also accepts the target position this many ms before
    /// and after the rewind time.
    pub rewind_slack_ms: u64,
    /// Half width of a player hitbox in meters.
    pub hitbox_half_width: f64,
    /// Height of a player hitbox in meters.
    pub hitbox_height: f64,
    /// Padding added to the hitbox during validation, in meters.
    pub hitbox_padding: f64,
    /// Eye height above the feet in meters.
    pub eye_height: f64,
    /// Largest angle between the shot direction and the latest view, in deg.
    pub silent_aim_deg: f64,
    /// Invalid hits among the last 10 claimed hits that fire
    /// `combat.hit_invalid`.
    pub invalid_hits: usize,
}

impl Default for CombatConfig {
    fn default() -> Self {
        CombatConfig {
            enabled: true,
            weapons: vec![WeaponSpec {
                id: 0,
                min_interval_ms: 100,
                max_range: 150.0,
                automatic: true,
            }],
            abilities: Vec::new(),
            fire_rate_tolerance_ms: 8,
            fire_rate_violations: 3,
            cooldown_tolerance_ms: 50,
            max_rewind_ms: 400,
            interp_delay_ms: 50,
            rewind_slack_ms: 60,
            hitbox_half_width: 0.35,
            hitbox_height: 1.85,
            hitbox_padding: 0.2,
            eye_height: 1.6,
            silent_aim_deg: 8.0,
            invalid_hits: 3,
        }
    }
}

impl CombatConfig {
    /// The weapon spec for an id.
    pub fn weapon(&self, id: u32) -> Option<&WeaponSpec> {
        self.weapons
            .iter()
            .find(|w| w.id == id)
            .or_else(|| self.weapons.first())
    }
    /// Hitbox of a player standing at `feet`.
    pub fn hitbox(&self, feet: Vec3) -> Aabb {
        let hw = self.hitbox_half_width;
        Aabb::new(
            feet.add(Vec3::new(-hw, 0.0, -hw)),
            feet.add(Vec3::new(hw, self.hitbox_height, hw)),
        )
    }
}

/// Position history of one player, used to rewind hitboxes.
#[derive(Clone, Debug, Default)]
pub struct PositionHistory {
    samples: VecDeque<(u64, Vec3)>,
}

impl PositionHistory {
    /// Adds a sample, keeping `keep_ms` of history.
    pub fn push(&mut self, t: u64, p: Vec3, keep_ms: u64) {
        if self.samples.back().is_some_and(|(lt, _)| *lt > t) {
            return;
        }
        self.samples.push_back((t, p));
        while self
            .samples
            .front()
            .is_some_and(|(ft, _)| t.saturating_sub(*ft) > keep_ms)
        {
            self.samples.pop_front();
        }
    }
    /// Forgets everything (spawn).
    pub fn clear(&mut self) {
        self.samples.clear();
    }
    /// Interpolated position at time `t`, clamped to the stored range.
    pub fn at(&self, t: u64) -> Option<Vec3> {
        let first = self.samples.front()?;
        if t <= first.0 {
            return Some(first.1);
        }
        for w in self.samples.iter().zip(self.samples.iter().skip(1)) {
            let ((t0, p0), (t1, p1)) = w;
            if t >= *t0 && t <= *t1 {
                let span = (t1 - t0).max(1) as f64;
                return Some(p0.lerp(*p1, (t - t0) as f64 / span));
            }
        }
        self.samples.back().map(|s| s.1)
    }
    /// Latest sample.
    pub fn latest(&self) -> Option<(u64, Vec3)> {
        self.samples.back().copied()
    }
}

/// Per player combat state.
#[derive(Clone, Debug, Default)]
pub struct CombatState {
    last_shot: BTreeMap<u32, (u64, u64)>,
    rate_violations: VecDeque<bool>,
    server_shots: VecDeque<u64>,
    last_ability: BTreeMap<u32, u64>,
    hit_checks: VecDeque<bool>,
}

/// Result of validating one shot, reused by the aim detector.
#[derive(Clone, Debug, Default)]
pub struct ShotCheck {
    /// The claimed hit was confirmed by rewound hitboxes.
    pub hit_valid: Option<bool>,
}

/// Validates one shot.
#[allow(clippy::too_many_arguments)]
pub fn check_shot(
    cfg: &CombatConfig,
    world: &World,
    st: &mut CombatState,
    s: &Shot,
    shooter_frame: Option<&Frame>,
    histories: &BTreeMap<PlayerId, PositionHistory>,
    out: &mut Vec<Flag>,
) -> ShotCheck {
    let mut result = ShotCheck::default();
    if !cfg.enabled {
        return result;
    }
    let p = s.player;
    let t = s.server_time_ms;
    let Some(w) = cfg.weapon(s.weapon) else {
        return result;
    };

    // Fire rate on the precise client clock, cross checked on the server
    // clock so a client cannot space timestamps it never respected.
    let mut violation = false;
    if let Some((lc, _ls)) = st.last_shot.get(&s.weapon) {
        let dc = s.client_time_ms.saturating_sub(*lc);
        if dc + cfg.fire_rate_tolerance_ms < w.min_interval_ms {
            violation = true;
        }
    }
    st.server_shots.push_back(t);
    while st
        .server_shots
        .front()
        .is_some_and(|x| t.saturating_sub(*x) > 1000)
    {
        st.server_shots.pop_front();
    }
    let max_per_second = 1000.0 / w.min_interval_ms.max(1) as f64 + 3.0;
    if st.server_shots.len() as f64 > max_per_second {
        violation = true;
    }
    st.last_shot.insert(s.weapon, (s.client_time_ms, t));
    st.rate_violations.push_back(violation);
    if st.rate_violations.len() > 10 {
        st.rate_violations.pop_front();
    }
    let v = st.rate_violations.iter().filter(|x| **x).count();
    if v >= cfg.fire_rate_violations {
        out.push(Flag::new(
            "combat.fire_rate",
            Category::Combat,
            p,
            t,
            severity_from_ratio(v as f64 / cfg.fire_rate_violations as f64, 3.0),
            format!(
                "{} of the last 10 shots came faster than the weapon allows ({} ms between shots)",
                v, w.min_interval_ms
            ),
            vec![
                Evidence::new(
                    "violations",
                    v as f64,
                    cfg.fire_rate_violations as f64,
                    "shots",
                ),
                Evidence::info("shots_last_second", st.server_shots.len() as f64, "shots"),
            ],
        ));
        st.rate_violations.clear();
    }

    let Some(sf) = shooter_frame else {
        return result;
    };
    let eye = sf.position.add(Vec3::new(0.0, cfg.eye_height, 0.0));
    let shot_dir = direction(s.yaw, s.pitch);

    // Silent aim: bullets leave in a direction the player is not looking.
    if t.saturating_sub(sf.server_time_ms) <= 100 {
        let view = direction(sf.yaw, sf.pitch);
        let ang = crate::math::angle_between(view, shot_dir);
        if ang > cfg.silent_aim_deg {
            out.push(Flag::new(
                "combat.silent_aim",
                Category::Combat,
                p,
                t,
                severity_from_ratio(ang / cfg.silent_aim_deg, 6.0),
                format!(
                    "shot left {:.1} deg away from where the player was looking",
                    ang
                ),
                vec![Evidence::new(
                    "view_vs_shot",
                    ang,
                    cfg.silent_aim_deg,
                    "deg",
                )],
            ));
        }
    }

    let Some(target) = s.target else {
        return result;
    };
    let Some(hist) = histories.get(&target) else {
        return result;
    };
    let rewind =
        (s.latency_ms as u64 + cfg.interp_delay_ms).min(cfg.max_rewind_ms + cfg.interp_delay_ms);
    let tr = t.saturating_sub(rewind);
    let mut best_err = f64::MAX;
    let mut best_dist = 0.0;
    let mut valid = false;
    let mut blocked = false;
    for dt in [
        0i64,
        -(cfg.rewind_slack_ms as i64),
        cfg.rewind_slack_ms as i64,
    ] {
        let ts = (tr as i64 + dt).max(0) as u64;
        let Some(feet) = hist.at(ts) else { continue };
        let hb = cfg.hitbox(feet).inflate(cfg.hitbox_padding);
        let center = hb.center();
        let err = aim_error(eye, s.yaw, s.pitch, center);
        if err < best_err {
            best_err = err;
            best_dist = eye.distance(center);
        }
        if let Some(d) = hb.ray_hit(eye, shot_dir, w.max_range * 1.5) {
            valid = true;
            best_dist = d;
            // The padding that tolerates lag also pokes into walls a player
            // stands next to, so the occlusion test gets the same benefit of
            // the doubt: the shot is blocked only if the entry point on the
            // padded box, the entry point on the real box and the point of
            // the ray closest to the body center are all hidden.
            let mut points = vec![eye.add(shot_dir.scale(d))];
            if let Some(d2) = cfg.hitbox(feet).ray_hit(eye, shot_dir, w.max_range * 1.5) {
                points.push(eye.add(shot_dir.scale(d2)));
            }
            let along = center.sub(eye).dot(shot_dir);
            if along > d {
                points.push(eye.add(shot_dir.scale(along)));
            }
            blocked = !points.iter().any(|p| world.line_of_sight(eye, *p));
            if !blocked {
                break;
            }
        }
    }
    if valid && best_dist > w.max_range {
        out.push(Flag::new(
            "combat.range",
            Category::Combat,
            p,
            t,
            severity_from_ratio(best_dist / w.max_range, 2.0),
            format!(
                "hit at {:.1} m, weapon range is {:.0} m",
                best_dist, w.max_range
            ),
            vec![Evidence::new("distance", best_dist, w.max_range, "m")],
        ));
    }
    if valid && blocked {
        out.push(Flag::new(
            "combat.through_wall",
            Category::Combat,
            p,
            t,
            0.7,
            format!("the shot hit player {} through solid geometry", target),
            vec![Evidence::info("distance", best_dist, "m")],
        ));
    }
    st.hit_checks.push_back(valid);
    if st.hit_checks.len() > 10 {
        st.hit_checks.pop_front();
    }
    let invalid = st.hit_checks.iter().filter(|x| !**x).count();
    if !valid && invalid >= cfg.invalid_hits {
        out.push(Flag::new(
            "combat.hit_invalid",
            Category::Combat,
            p,
            t,
            severity_from_ratio(best_err / 5.0, 10.0),
            format!(
                "claimed a hit on player {} but the rewound hitbox ({} ms back) was {:.1} deg off the shot; {} of the last 10 claimed hits failed",
                target, rewind, best_err, invalid
            ),
            vec![
                Evidence::new("invalid_hits", invalid as f64, cfg.invalid_hits as f64, "hits"),
                Evidence::info("angular_miss", best_err, "deg"),
                Evidence::info("rewind", rewind as f64, "ms"),
            ],
        ));
        st.hit_checks.clear();
    }
    result.hit_valid = Some(valid);
    result
}

/// Validates an ability cooldown.
pub fn check_ability(
    cfg: &CombatConfig,
    st: &mut CombatState,
    a: &AbilityUse,
    out: &mut Vec<Flag>,
) {
    if !cfg.enabled {
        return;
    }
    let Some(spec) = cfg.abilities.iter().find(|x| x.id == a.ability) else {
        return;
    };
    if let Some(last) = st.last_ability.get(&a.ability) {
        let dt = a.server_time_ms.saturating_sub(*last);
        if dt + cfg.cooldown_tolerance_ms < spec.cooldown_ms {
            out.push(Flag::new(
                "combat.cooldown",
                Category::Combat,
                a.player,
                a.server_time_ms,
                severity_from_ratio(spec.cooldown_ms as f64 / dt.max(1) as f64, 4.0),
                format!(
                    "ability {} used again after {} ms, cooldown is {} ms",
                    a.ability, dt, spec.cooldown_ms
                ),
                vec![Evidence::new(
                    "interval",
                    dt as f64,
                    spec.cooldown_ms as f64,
                    "ms",
                )],
            ));
        }
    }
    st.last_ability.insert(a.ability, a.server_time_ms);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::angles_of;

    fn frame(t: u64, pos: Vec3, yaw: f64, pitch: f64) -> Frame {
        Frame {
            player: 1,
            seq: t,
            client_time_ms: t,
            server_time_ms: t,
            position: pos,
            yaw,
            pitch,
            on_ground: true,
            jump: false,
        }
    }

    #[test]
    fn rewind_validates_lagged_hit() {
        let cfg = CombatConfig::default();
        let mut hist = BTreeMap::new();
        let mut h = PositionHistory::default();
        // Target strafes along X at 6 m/s, 20 m in front of the shooter.
        for i in 0..40u64 {
            h.push(i * 50, Vec3::new(i as f64 * 0.3 - 6.0, 0.0, 20.0), 2000);
        }
        hist.insert(2, h);
        let eye = Vec3::new(0.0, 1.6, 0.0);
        // The shooter saw the target where it was 200 ms ago.
        let seen = hist[&2]
            .at(1500 - 200)
            .unwrap()
            .add(Vec3::new(0.0, 1.0, 0.0));
        let (yaw, pitch) = angles_of(seen.sub(eye));
        let f = frame(1500, Vec3::ZERO, yaw, pitch);
        let s = Shot {
            player: 1,
            server_time_ms: 1500,
            client_time_ms: 1500,
            weapon: 0,
            yaw,
            pitch,
            target: Some(2),
            bone: None,
            latency_ms: 150,
        };
        let mut st = CombatState::default();
        let mut out = vec![];
        let r = check_shot(
            &cfg,
            &World::default(),
            &mut st,
            &s,
            Some(&f),
            &hist,
            &mut out,
        );
        assert_eq!(r.hit_valid, Some(true));
        assert!(out.is_empty());
        // The same shot without the latency report cannot be validated.
        let mut bad = s.clone();
        bad.latency_ms = 0;
        bad.yaw += 25.0;
        for i in 0..3 {
            bad.client_time_ms = 2000 + i * 200;
            check_shot(
                &cfg,
                &World::default(),
                &mut st,
                &bad,
                Some(&frame(1500, Vec3::ZERO, bad.yaw, pitch)),
                &hist,
                &mut out,
            );
        }
        assert!(out.iter().any(|f| f.rule == "combat.hit_invalid"));
    }

    #[test]
    fn fire_rate_and_cooldown() {
        let cfg = CombatConfig {
            abilities: vec![AbilitySpec {
                id: 1,
                cooldown_ms: 5000,
            }],
            ..CombatConfig::default()
        };
        let mut st = CombatState::default();
        let mut out = vec![];
        for i in 0..10u64 {
            let s = Shot {
                player: 1,
                server_time_ms: i * 60,
                client_time_ms: i * 60,
                weapon: 0,
                yaw: 0.0,
                pitch: 0.0,
                target: None,
                bone: None,
                latency_ms: 0,
            };
            check_shot(
                &cfg,
                &World::default(),
                &mut st,
                &s,
                None,
                &BTreeMap::new(),
                &mut out,
            );
        }
        assert!(out.iter().any(|f| f.rule == "combat.fire_rate"));
        let a = |t| AbilityUse {
            player: 1,
            server_time_ms: t,
            ability: 1,
        };
        check_ability(&cfg, &mut st, &a(0), &mut out);
        check_ability(&cfg, &mut st, &a(1000), &mut out);
        assert!(out.iter().any(|f| f.rule == "combat.cooldown"));
    }
}
