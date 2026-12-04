//! Aim forensics: features extracted from the view angle stream and the
//! shots, deterministic rules (snaps, trigger timing, reaction time) and a
//! transparent model score that lists its top contributing features.

use crate::event::{Bone, Frame, PlayerId, Shot};
use crate::flag::{Category, Evidence, Flag};
use crate::math::{aim_error, angles_of, view_delta, wrap_deg, Vec3};
use crate::model::LogisticModel;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Aim thresholds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AimConfig {
    /// Master switch.
    pub enabled: bool,
    /// Angular speed (deg/s) that starts a movement segment.
    pub move_start_dps: f64,
    /// Angular speed (deg/s) below which a segment ends.
    pub move_end_dps: f64,
    /// A one frame rotation at least this large (deg) is a snap candidate.
    pub snap_min_deg: f64,
    /// Longest movement (ms) that still counts as a single frame snap.
    pub snap_max_ms: u64,
    /// A shot within this many ms after a snap completes it.
    pub snap_shot_window_ms: u64,
    /// Snaps followed by shots within `snap_window_ms` that fire `aim.snap`.
    pub snap_count: usize,
    /// Window for counting snaps, in ms.
    pub snap_window_ms: u64,
    /// Samples needed before trigger timing is judged.
    pub trigger_min_samples: usize,
    /// Median crosshair on target to shot delay (ms) that fires `aim.trigger`.
    pub trigger_median_ms: f64,
    /// Samples needed before reaction time is judged.
    pub reaction_min_samples: usize,
    /// Median time from first sight to a hit (ms) that fires `aim.reaction`.
    pub reaction_median_ms: f64,
    /// Model probability that fires `aim.model`.
    pub model_threshold: f64,
    /// Target acquisitions needed before the model is consulted.
    pub model_min_acquisitions: u32,
    /// Extra angular padding on the target radius, in degrees.
    pub target_padding_deg: f64,
    /// Height of the body box over its width. The crosshair is on target
    /// when it is over that box (head and legs included), not only inside
    /// the circle of the body width around the center.
    #[serde(default = "default_target_aspect")]
    pub target_aspect: f64,
    /// Half angle (deg) of the view cone. Reaction time is measured from the
    /// moment an enemy is both in line of sight and inside this cone, not
    /// from when it was visible behind the player's back.
    #[serde(default = "default_view_half_angle")]
    pub view_half_angle_deg: f64,
    /// Learned sequence model (`aim.seq`).
    #[serde(default)]
    pub seq: crate::seq::SeqConfig,
}

fn default_view_half_angle() -> f64 {
    55.0
}

fn default_target_aspect() -> f64 {
    2.6
}

impl Default for AimConfig {
    fn default() -> Self {
        AimConfig {
            enabled: true,
            move_start_dps: 40.0,
            move_end_dps: 15.0,
            snap_min_deg: 12.0,
            snap_max_ms: 40,
            snap_shot_window_ms: 200,
            snap_count: 3,
            snap_window_ms: 60_000,
            trigger_min_samples: 8,
            trigger_median_ms: 45.0,
            reaction_min_samples: 8,
            reaction_median_ms: 120.0,
            model_threshold: 0.97,
            model_min_acquisitions: 12,
            target_padding_deg: 0.5,
            target_aspect: default_target_aspect(),
            view_half_angle_deg: default_view_half_angle(),
            seq: crate::seq::SeqConfig::default(),
        }
    }
}

/// An enemy as seen from one player on one tick, computed by the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// Enemy id.
    pub id: PlayerId,
    /// Center of the enemy hitbox.
    pub center: Vec3,
    /// Line of sight from the player's eye.
    pub los: bool,
    /// Angular radius of the hitbox from the player's eye, in degrees.
    pub radius_deg: f64,
}

#[derive(Clone, Debug)]
struct Sample {
    t: u64,
    on_target: Option<PlayerId>,
}

#[derive(Clone, Debug)]
struct Segment {
    start_t: u64,
    start_err: BTreeMap<PlayerId, f64>,
    min_err: BTreeMap<PlayerId, f64>,
    speeds: Vec<f64>,
    jerks: Vec<f64>,
    amplitude: f64,
    reversals: u32,
    last_step: (f64, f64),
}

/// Bounded list of recent values with a median helper.
#[derive(Clone, Debug, Default)]
struct Recent {
    v: VecDeque<f64>,
}

impl Recent {
    fn push(&mut self, x: f64, cap: usize) {
        self.v.push_back(x);
        if self.v.len() > cap {
            self.v.pop_front();
        }
    }
    fn len(&self) -> usize {
        self.v.len()
    }
    fn quantile(&self, q: f64) -> Option<f64> {
        if self.v.is_empty() {
            return None;
        }
        let mut s: Vec<f64> = self.v.iter().copied().collect();
        s.sort_by(|a, b| a.total_cmp(b));
        Some(s[((s.len() - 1) as f64 * q).round() as usize])
    }
    fn mean(&self) -> Option<f64> {
        (!self.v.is_empty()).then(|| self.v.iter().sum::<f64>() / self.v.len() as f64)
    }
}

/// A one frame rotation waiting for the next frame to confirm that it was
/// isolated (no human acceleration before it, no deceleration after it).
#[derive(Clone, Debug)]
struct SnapCandidate {
    t: u64,
    deg: f64,
    hit_at: Option<u64>,
}

/// Per player aim state.
#[derive(Clone, Debug, Default)]
pub struct AimState {
    last_step_deg: f64,
    trigger_onset: Option<u64>,
    snap_candidate: Option<SnapCandidate>,
    hist: VecDeque<Sample>,
    last: Option<(u64, f64, f64)>,
    prev_speed: f64,
    prev_accel: f64,
    seg: Option<Segment>,
    visible_since: BTreeMap<PlayerId, u64>,
    last_los: BTreeMap<PlayerId, u64>,
    reacted: BTreeSet<PlayerId>,
    last_hit: Option<(u64, PlayerId)>,
    pending_spikes: VecDeque<u64>,
    snaps: VecDeque<u64>,
    snap_total: u32,
    spikes_total: u32,
    acquisitions: u32,
    overshoots: u32,
    ttt: Recent,
    fitts: VecDeque<(f64, f64)>,
    submoves: Recent,
    vel_cv: Recent,
    switch: Recent,
    reactions: Recent,
    triggers: Recent,
    flick_ms: f64,
    track_ms: f64,
    shots: u32,
    hits: u32,
    heads: u32,
    grid: (u32, u32),
    mouse_step: Option<f64>,
    model_checked_at: u32,
}

impl AimState {
    /// Sets the smallest yaw step the player's mouse settings produce.
    pub fn set_mouse_step(&mut self, step: Option<f64>) {
        self.mouse_step = step.filter(|s| *s > 0.0);
    }
    /// Forgets view history (spawn) but keeps the feature accumulators.
    pub fn reset_view(&mut self) {
        self.hist.clear();
        self.last = None;
        self.seg = None;
        self.prev_speed = 0.0;
        self.prev_accel = 0.0;
        self.last_step_deg = 0.0;
        self.snap_candidate = None;
        self.visible_since.clear();
        self.reacted.clear();
    }
    /// Number of target acquisitions observed.
    pub fn acquisitions(&self) -> u32 {
        self.acquisitions
    }

    /// Current aim features. Features without enough samples are omitted.
    pub fn features(&self) -> BTreeMap<String, f64> {
        let mut m = BTreeMap::new();
        let mut put = |k: &str, v: Option<f64>| {
            if let Some(v) = v.filter(|v| v.is_finite()) {
                m.insert(k.to_string(), v);
            }
        };
        let acq = self.acquisitions.max(1) as f64;
        if self.acquisitions >= 3 {
            put("snap_rate", Some(self.snap_total as f64 / acq));
            put("overshoot_ratio", Some(self.overshoots as f64 / acq));
        }
        if self.ttt.len() >= 3 {
            put("time_to_target_ms", self.ttt.quantile(0.5));
        }
        if self.reactions.len() >= 3 {
            put("reaction_ms", self.reactions.quantile(0.5));
        }
        if self.triggers.len() >= 3 {
            put("trigger_delay_ms", self.triggers.quantile(0.5));
        }
        if self.submoves.len() >= 3 {
            put("submovements", self.submoves.mean());
        }
        if self.vel_cv.len() >= 3 {
            put("vel_cv", self.vel_cv.mean());
        }
        if self.switch.len() >= 2 {
            put("switch_ms", self.switch.quantile(0.5));
        }
        if self.fitts.len() >= 6 {
            let (slope, r2) = fit(&self.fitts);
            put("fitts_slope", Some(slope));
            put("fitts_r2", Some(r2));
        }
        if self.hits >= 5 {
            put("headshot_ratio", Some(self.heads as f64 / self.hits as f64));
        }
        if self.shots >= 10 {
            put("accuracy", Some(self.hits as f64 / self.shots as f64));
        }
        if self.flick_ms + self.track_ms > 2000.0 {
            put(
                "flick_ratio",
                Some(self.flick_ms / (self.flick_ms + self.track_ms)),
            );
        }
        if self.grid.1 >= 30 {
            put(
                "offgrid_ratio",
                Some(self.grid.0 as f64 / self.grid.1 as f64),
            );
        }
        m
    }
}

/// Least squares slope and r squared of y on x.
fn fit(points: &VecDeque<(f64, f64)>) -> (f64, f64) {
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let syy: f64 = points.iter().map(|p| (p.1 - my).powi(2)).sum();
    if sxx < 1e-9 || syy < 1e-9 {
        return (0.0, 0.0);
    }
    let slope = sxy / sxx;
    (slope, (sxy * sxy) / (sxx * syy))
}

/// True when the view points at the target's body box: within the angular
/// half width sideways and within the half height vertically.
pub(crate) fn over_body(cfg: &AimConfig, eye: Vec3, yaw: f64, pitch: f64, tg: &Target) -> bool {
    let (ty, tp) = angles_of(tg.center.sub(eye));
    let side = wrap_deg(ty - yaw).abs() * tp.to_radians().cos().abs();
    let up = (tp - pitch).abs();
    let pad = cfg.target_padding_deg;
    side <= tg.radius_deg + pad && up <= tg.radius_deg * cfg.target_aspect.max(1.0) + pad
}

/// Updates aim state for one frame.
pub fn on_frame(cfg: &AimConfig, st: &mut AimState, f: &Frame, eye: Vec3, targets: &[Target]) {
    if !cfg.enabled {
        return;
    }
    let t = f.server_time_ms;
    let err_of = |tg: &Target| aim_error(eye, f.yaw, f.pitch, tg.center);
    let on_target = targets
        .iter()
        .filter(|tg| tg.los && over_body(cfg, eye, f.yaw, f.pitch, tg))
        .min_by(|a, b| err_of(a).total_cmp(&err_of(b)))
        .map(|tg| tg.id);

    // Visibility bookkeeping for reaction times: on screen and unblocked.
    for tg in targets {
        let (ty, _) = angles_of(tg.center.sub(eye));
        let in_view = wrap_deg(ty - f.yaw).abs() <= cfg.view_half_angle_deg;
        if tg.los && in_view {
            st.visible_since.entry(tg.id).or_insert(t);
            st.last_los.insert(tg.id, t);
        } else if none_or_old(st.last_los.get(&tg.id), t, 500) {
            st.visible_since.remove(&tg.id);
            st.reacted.remove(&tg.id);
        }
    }

    st.hist.push_back(Sample { t, on_target });
    while st
        .hist
        .front()
        .is_some_and(|s| t.saturating_sub(s.t) > 2000)
    {
        st.hist.pop_front();
    }

    let Some((lt, ly, lp)) = st.last else {
        st.last = Some((t, f.yaw, f.pitch));
        return;
    };
    st.last = Some((t, f.yaw, f.pitch));
    let dt = t.saturating_sub(lt);
    if dt == 0 {
        return;
    }
    let dts = dt as f64 / 1000.0;
    let dyaw = wrap_deg(f.yaw - ly);
    let dpitch = f.pitch - lp;
    let delta = view_delta(ly, lp, f.yaw, f.pitch);
    let speed = delta / dts;
    let accel = (speed - st.prev_speed) / dts;
    let jerk = (accel - st.prev_accel) / dts;
    st.prev_speed = speed;
    st.prev_accel = accel;

    // Snaps: a rotation of at least `snap_min_deg` inside one short frame
    // that is at least four times the rotation of the frame before and of
    // the frame after. Human flicks, even very fast ones, ramp up and down
    // over several frames; a cheat that writes the view jumps in one.
    if let Some(c) = st.snap_candidate.take() {
        if delta <= c.deg * 0.25 {
            st.spikes_total += 1;
            match c.hit_at {
                Some(ht) => record_snap(cfg, st, ht),
                None => {
                    st.pending_spikes.push_back(c.t);
                    if st.pending_spikes.len() > 8 {
                        st.pending_spikes.pop_front();
                    }
                }
            }
        }
    }
    if dt <= cfg.snap_max_ms.max(1) && delta >= cfg.snap_min_deg && delta >= 4.0 * st.last_step_deg
    {
        st.snap_candidate = Some(SnapCandidate {
            t,
            deg: delta,
            hit_at: None,
        });
    }
    st.last_step_deg = delta;

    if let Some(step) = st.mouse_step {
        if dyaw.abs() > 1e-9 {
            let k = dyaw / step;
            st.grid.1 += 1;
            if (k - k.round()).abs() > 0.1 {
                st.grid.0 += 1;
            }
        }
    }

    let nearest = targets
        .iter()
        .filter(|tg| tg.los)
        .map(|tg| (err_of(tg), tg.radius_deg))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if speed > 150.0 {
        st.flick_ms += dt as f64;
    } else if speed > 5.0 && nearest.is_some_and(|(e, r)| e < r * 2.0 + 1.0) {
        st.track_ms += dt as f64;
    }

    match st.seg.as_mut() {
        None if speed >= cfg.move_start_dps => {
            // Errors at the previous orientation are the starting errors.
            let start: BTreeMap<PlayerId, f64> = targets
                .iter()
                .filter(|tg| tg.los)
                .map(|tg| (tg.id, aim_error(eye, ly, lp, tg.center)))
                .collect();
            let mut seg = Segment {
                start_t: lt,
                min_err: start.clone(),
                start_err: start,
                speeds: vec![speed],
                jerks: vec![jerk],
                amplitude: delta,
                reversals: 0,
                last_step: (dyaw, dpitch),
            };
            for tg in targets.iter().filter(|tg| tg.los) {
                let e = err_of(tg);
                seg.min_err
                    .entry(tg.id)
                    .and_modify(|m| *m = m.min(e))
                    .or_insert(e);
            }
            st.seg = Some(seg);
        }
        None => {}
        Some(seg) if speed >= cfg.move_end_dps => {
            seg.speeds.push(speed);
            seg.jerks.push(jerk);
            seg.amplitude += delta;
            if seg.last_step.0 * dyaw + seg.last_step.1 * dpitch < 0.0 {
                seg.reversals += 1;
            }
            seg.last_step = (dyaw, dpitch);
            for tg in targets.iter().filter(|tg| tg.los) {
                let e = err_of(tg);
                seg.min_err
                    .entry(tg.id)
                    .and_modify(|m| *m = m.min(e))
                    .or_insert(e);
            }
        }
        Some(_) => {
            let seg = st.seg.take().expect("segment");
            finish_segment(cfg, st, seg, lt, f, eye, targets);
        }
    }
}

fn finish_segment(
    cfg: &AimConfig,
    st: &mut AimState,
    seg: Segment,
    end_t: u64,
    f: &Frame,
    eye: Vec3,
    targets: &[Target],
) {
    let duration = end_t.saturating_sub(seg.start_t).max(1);
    let n = seg.speeds.len() as f64;
    if seg.speeds.len() >= 3 {
        let mean = seg.speeds.iter().sum::<f64>() / n;
        let var = seg.speeds.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / n;
        st.vel_cv.push(var.sqrt() / mean.max(1e-9), 64);
        let peak = seg.speeds.iter().cloned().fold(0.0, f64::max);
        let mut peaks = 0;
        for i in 0..seg.speeds.len() {
            let l = if i == 0 { 0.0 } else { seg.speeds[i - 1] };
            let r = seg.speeds.get(i + 1).copied().unwrap_or(0.0);
            if seg.speeds[i] >= l && seg.speeds[i] > r && seg.speeds[i] > 0.3 * peak {
                peaks += 1;
            }
        }
        st.submoves.push(peaks as f64, 64);
    }
    // Which target did this movement end on?
    let best = targets
        .iter()
        .filter(|tg| tg.los)
        .map(|tg| (tg, aim_error(eye, f.yaw, f.pitch, tg.center)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((tg, final_err)) = best else { return };
    let Some(start_err) = seg.start_err.get(&tg.id).copied() else {
        return;
    };
    let w = tg.radius_deg + cfg.target_padding_deg;
    if final_err > w * 2.5 || start_err < w * 2.0 + 3.0 {
        return;
    }
    st.acquisitions += 1;
    let min_err = seg.min_err.get(&tg.id).copied().unwrap_or(final_err);
    if seg.reversals > 0 || min_err < final_err - (w * 0.5).max(0.3) {
        st.overshoots += 1;
    }
    let id = (start_err / w + 1.0).log2();
    st.fitts.push_back((id, duration as f64));
    if st.fitts.len() > 64 {
        st.fitts.pop_front();
    }
    if let Some(since) = st.visible_since.get(&tg.id) {
        if *since <= seg.start_t {
            st.ttt.push(end_t.saturating_sub(*since) as f64, 64);
        }
    }
    if let Some((ht, hid)) = st.last_hit {
        if hid != tg.id && end_t.saturating_sub(ht) < 1500 {
            st.switch.push(end_t.saturating_sub(ht) as f64, 32);
        }
    }
}

fn record_snap(cfg: &AimConfig, st: &mut AimState, t: u64) {
    st.snap_total += 1;
    st.snaps.push_back(t);
    while st
        .snaps
        .front()
        .is_some_and(|x| t.saturating_sub(*x) > cfg.snap_window_ms)
    {
        st.snaps.pop_front();
    }
}

fn none_or_old(t: Option<&u64>, now: u64, age: u64) -> bool {
    t.map_or(true, |t| now.saturating_sub(*t) > age)
}

/// Updates aim state for one shot and runs the aim rules.
pub fn on_shot(
    cfg: &AimConfig,
    st: &mut AimState,
    s: &Shot,
    hit_valid: Option<bool>,
    model: &LogisticModel,
    out: &mut Vec<Flag>,
) {
    if !cfg.enabled {
        return;
    }
    let t = s.server_time_ms;
    let p = s.player;
    st.shots += 1;
    let hit = s.target.is_some() && hit_valid != Some(false);
    if hit {
        st.hits += 1;
        if s.bone == Some(Bone::Head) {
            st.heads += 1;
        }
    }

    // Snap: a one frame rotation immediately followed by this hit. The
    // rotation may still wait for its confirming frame.
    while st
        .pending_spikes
        .front()
        .is_some_and(|x| t.saturating_sub(*x) > cfg.snap_shot_window_ms)
    {
        st.pending_spikes.pop_front();
    }
    if hit {
        let window = cfg.snap_shot_window_ms;
        if let Some(c) = st
            .snap_candidate
            .as_mut()
            .filter(|c| c.hit_at.is_none() && t >= c.t && t - c.t <= window)
        {
            c.hit_at = Some(t);
        } else if st.pending_spikes.pop_front().is_some() {
            record_snap(cfg, st, t);
        }
    }
    while st
        .snaps
        .front()
        .is_some_and(|x| t.saturating_sub(*x) > cfg.snap_window_ms)
    {
        st.snaps.pop_front();
    }
    {
        if st.snaps.len() >= cfg.snap_count {
            out.push(Flag::new(
                "aim.snap",
                Category::Aim,
                p,
                t,
                (st.snaps.len() as f64 / (cfg.snap_count as f64 * 2.0)).clamp(0.5, 1.0),
                format!(
                    "{} hits within {} s came right after a rotation of {:.0}+ deg completed inside a single frame",
                    st.snaps.len(),
                    cfg.snap_window_ms / 1000,
                    cfg.snap_min_deg
                ),
                vec![
                    Evidence::new("snaps", st.snaps.len() as f64, cfg.snap_count as f64, "events"),
                    Evidence::info("snap_rate", st.snap_total as f64 / st.acquisitions.max(1) as f64, "share"),
                ],
            ));
            st.snaps.clear();
        }
    }

    if let (true, Some(target)) = (hit, s.target) {
        // Trigger timing: how long the crosshair rested on the target.
        let mut onset = None;
        let mut complete = false;
        for sample in st.hist.iter().rev() {
            if sample.t > t {
                continue;
            }
            if sample.on_target == Some(target) {
                onset = Some(sample.t);
            } else {
                complete = true;
                break;
            }
        }
        // Only the first shot after the crosshair arrives measures the
        // trigger delay; later shots of the same spray measure how long the
        // player kept shooting.
        if let (Some(on), true) = (onset, complete) {
            if st.trigger_onset == Some(on) {
                onset = None;
            }
        }
        if let (Some(on), true) = (onset, complete) {
            st.trigger_onset = Some(on);
            st.triggers.push(t.saturating_sub(on) as f64, 32);
            if st.triggers.len() >= cfg.trigger_min_samples {
                let med = st.triggers.quantile(0.5).unwrap_or(f64::MAX);
                if med < cfg.trigger_median_ms {
                    out.push(Flag::new(
                        "aim.trigger",
                        Category::Aim,
                        p,
                        t,
                        (1.0 - med / cfg.trigger_median_ms).clamp(0.4, 1.0),
                        format!(
                            "median delay between the crosshair reaching a target and the shot is {:.0} ms over {} hits",
                            med,
                            st.triggers.len()
                        ),
                        vec![Evidence::new("median_trigger_delay", med, cfg.trigger_median_ms, "ms")],
                    ));
                    st.triggers = Recent::default();
                }
            }
        }
        // Reaction: first sight to first hit.
        if !st.reacted.contains(&target) {
            if let Some(since) = st.visible_since.get(&target) {
                st.reacted.insert(target);
                st.reactions.push(t.saturating_sub(*since) as f64, 32);
                if st.reactions.len() >= cfg.reaction_min_samples {
                    let med = st.reactions.quantile(0.5).unwrap_or(f64::MAX);
                    if med < cfg.reaction_median_ms {
                        out.push(Flag::new(
                            "aim.reaction",
                            Category::Aim,
                            p,
                            t,
                            (1.0 - med / cfg.reaction_median_ms).clamp(0.4, 1.0),
                            format!(
                                "median time from an enemy appearing to hitting it is {:.0} ms over {} engagements",
                                med,
                                st.reactions.len()
                            ),
                            vec![Evidence::new("median_reaction", med, cfg.reaction_median_ms, "ms")],
                        ));
                        st.reactions = Recent::default();
                    }
                }
            }
        }
        st.last_hit = Some((t, target));
    }

    // Transparent model, consulted every few acquisitions.
    if st.acquisitions >= cfg.model_min_acquisitions && st.acquisitions >= st.model_checked_at + 4 {
        st.model_checked_at = st.acquisitions;
        let feats = st.features();
        let pred = model.predict_named(&feats);
        if pred.probability >= cfg.model_threshold {
            let mut ev: Vec<Evidence> = pred
                .top(4)
                .iter()
                .map(|c| {
                    Evidence::info(
                        &format!("{} (contribution {:+.2})", c.feature, c.contribution),
                        c.value,
                        "feature",
                    )
                })
                .collect();
            ev.insert(
                0,
                Evidence::new("probability", pred.probability, cfg.model_threshold, "p"),
            );
            let names: Vec<String> = pred.top(3).iter().map(|c| c.feature.clone()).collect();
            out.push(Flag::new(
                "aim.model",
                Category::Aim,
                p,
                t,
                pred.probability,
                format!(
                    "aim model {} v{} scores {:.3}; top factors: {}",
                    model.name,
                    model.version,
                    pred.probability,
                    names.join(", ")
                ),
                ev,
            ));
        }
    }
}

/// The aim model shipped with valkyr, trained by the simulation in
/// `examples/sim` on labeled honest and cheating bots.
pub fn default_model() -> LogisticModel {
    LogisticModel::from_json(include_str!("../models/aim.json"))
        .expect("bundled aim model is valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::angles_of;

    #[test]
    fn snap_and_trigger_are_seen() {
        let cfg = AimConfig::default();
        let model = default_model();
        let mut st = AimState::default();
        let mut out = vec![];
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let mut t = 0u64;
        for k in 0..6 {
            let enemy = Vec3::new(10.0 * if k % 2 == 0 { 1.0 } else { -1.0 }, 1.6, 15.0);
            let tg = [Target {
                id: 9,
                center: enemy,
                los: true,
                radius_deg: 1.5,
            }];
            let (ty, tp) = angles_of(enemy.sub(eye));
            // Idle looking away, then a one frame snap and an instant shot.
            for _ in 0..10 {
                t += 31;
                let fr = Frame {
                    player: 1,
                    seq: t,
                    client_time_ms: t,
                    server_time_ms: t,
                    position: Vec3::ZERO,
                    yaw: ty + 40.0,
                    pitch: tp,
                    on_ground: true,
                    jump: false,
                };
                on_frame(&cfg, &mut st, &fr, eye, &tg);
            }
            for _ in 0..3 {
                t += 31;
                let fr = Frame {
                    player: 1,
                    seq: t,
                    client_time_ms: t,
                    server_time_ms: t,
                    position: Vec3::ZERO,
                    yaw: ty,
                    pitch: tp,
                    on_ground: true,
                    jump: false,
                };
                on_frame(&cfg, &mut st, &fr, eye, &tg);
            }
            let s = Shot {
                player: 1,
                server_time_ms: t,
                client_time_ms: t,
                weapon: 0,
                yaw: ty,
                pitch: tp,
                target: Some(9),
                bone: Some(Bone::Head),
                latency_ms: 0,
            };
            on_shot(&cfg, &mut st, &s, Some(true), &model, &mut out);
        }
        assert!(out.iter().any(|f| f.rule == "aim.snap"), "{:?}", out);
        assert!(st.features().contains_key("snap_rate"));
    }
}
