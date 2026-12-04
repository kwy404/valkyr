//! Learned sequence aim model.
//!
//! The rule based aim checks and the logistic aim model look at summary
//! statistics. This module looks at the raw shape of the view movement
//! around each engagement instead: every server tick becomes one row of
//! [`NUM_CHANNELS`] inputs (view angle rates, acceleration, the error to
//! the nearest visible enemy and its rate, visibility, shots), and a fixed
//! window of [`WINDOW_BEFORE`] ticks before and [`WINDOW_AFTER`] ticks after
//! each shot or target acquisition is scored by a small 1D temporal
//! convolution network.
//!
//! Everything is plain Rust: the network is a list of layers stored in a
//! versioned JSON file ([`SeqModel`]) with its input normalization,
//! calibration, aggregation settings and training metadata. Inference is
//! deterministic and reuses scratch buffers ([`SeqScratch`]).
//!
//! A single window never decides anything. Window scores are calibrated
//! (Platt scaling fit on held out data), clipped, and aggregated per player
//! and match (mean of the highest scoring share of windows); the `aim.seq`
//! rule needs a minimum number of windows before it can fire, and its
//! evidence lists the top windows and the input channels that contributed
//! most (occlusion: how much the score drops when a channel is replaced by
//! its training mean).

use crate::aim::{over_body, AimConfig, Target};
use crate::event::{Frame, PlayerId, Shot};
use crate::flag::{Category, Evidence, Flag};
use crate::math::{aim_error, angles_of, view_delta, wrap_deg, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Model file format id.
pub const FORMAT: &str = "valkyr-seq-v1";
/// Ticks in a window up to and including the anchor tick.
pub const WINDOW_BEFORE: usize = 64;
/// Ticks in a window after the anchor tick.
pub const WINDOW_AFTER: usize = 16;
/// Total ticks per window.
pub const WINDOW_LEN: usize = WINDOW_BEFORE + WINDOW_AFTER;
/// Inputs per tick.
pub const NUM_CHANNELS: usize = 15;

/// Names of the per tick inputs, in row order.
///
/// * `yaw_rate`, `pitch_rate`: signed log of the view angle rate (deg/s).
/// * `speed`: log of the angular speed (deg/s).
/// * `accel`: signed log of the change of angular speed (deg/s2).
/// * `offgrid`: distance of the yaw step from the player's mouse grid
///   (0 to 0.5, 0 when the game shares no mouse step).
/// * `err_yaw`, `err_pitch`: signed log of the angle from the view to the
///   nearest visible enemy, per axis (deg).
/// * `err`: log of the total angle to that enemy (deg; 60 when none).
/// * `err_rate`: signed log of the change of that angle (deg/s).
/// * `err_norm`: log of the angle in units of the enemy's angular radius.
/// * `visible`: an enemy is in line of sight and inside the view cone.
/// * `on_target`: the view is over an enemy body.
/// * `since_appear`: seconds since the nearest enemy came into view (max 2).
/// * `shot`, `hit`: a shot (claimed hit) was fired on this tick.
pub const CHANNELS: [&str; NUM_CHANNELS] = [
    "yaw_rate",
    "pitch_rate",
    "speed",
    "accel",
    "offgrid",
    "err_yaw",
    "err_pitch",
    "err",
    "err_rate",
    "err_norm",
    "visible",
    "on_target",
    "since_appear",
    "shot",
    "hit",
];

/// Error used when no enemy is visible, in degrees.
const NO_TARGET_ERR: f64 = 60.0;

fn slog(x: f64) -> f64 {
    if x.is_finite() {
        x.signum() * x.abs().ln_1p()
    } else {
        0.0
    }
}

/// Settings of the sequence model rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeqConfig {
    /// Master switch (window scoring and the `aim.seq` rule).
    pub enabled: bool,
    /// Ticks between two window anchors of one player.
    pub min_gap_ticks: usize,
    /// Ticks of history a window needs (the rest is padded).
    pub min_valid_ticks: usize,
    /// Windows needed before the rule is evaluated. 0 uses the model's
    /// value. Values below 2 are raised to 2: one window never fires.
    pub min_windows: usize,
    /// Re-evaluate the aggregate every this many new windows.
    pub check_every: usize,
    /// Aggregate calibrated logit that fires the rule. `None` uses the
    /// threshold stored in the model.
    pub threshold: Option<f64>,
    /// Windows listed as evidence.
    pub evidence_windows: usize,
    /// Input channels listed as evidence.
    pub evidence_channels: usize,
}

impl Default for SeqConfig {
    fn default() -> Self {
        SeqConfig {
            enabled: true,
            min_gap_ticks: 16,
            min_valid_ticks: 32,
            min_windows: 0,
            check_every: 4,
            threshold: None,
            evidence_windows: 3,
            evidence_channels: 4,
        }
    }
}

/// What started a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorKind {
    /// A shot.
    Shot,
    /// The view arrived on an enemy body.
    Acquisition,
}

/// One window of per tick inputs around an anchor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeqWindow {
    /// Player.
    pub player: PlayerId,
    /// Server time of the anchor tick.
    pub anchor_ms: u64,
    /// What started the window.
    pub kind: AnchorKind,
    /// Rows before this index had no history (after a spawn); they are
    /// zero here and replaced by the training mean when scored.
    pub valid_from: usize,
    /// `WINDOW_LEN` rows of `NUM_CHANNELS` raw inputs, time major.
    pub data: Vec<f32>,
}

/// Calibrated score of one window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowScore {
    /// Server time of the anchor tick.
    pub anchor_ms: u64,
    /// Calibrated log odds (clipped to the model's range).
    pub logit: f64,
    /// Calibrated probability.
    pub probability: f64,
}

/// Per player window tracker and score history.
#[derive(Clone, Debug, Default)]
pub struct SeqState {
    rows: VecDeque<[f32; NUM_CHANNELS]>,
    ticks: u64,
    last: Option<(u64, f64, f64)>,
    prev_speed: f64,
    prev_err: Option<(PlayerId, f64)>,
    appear: Option<(PlayerId, u64)>,
    was_on_target: bool,
    last_anchor: Option<u64>,
    pending: VecDeque<(u64, u64, AnchorKind)>,
    mouse_step: Option<f64>,
    scores: Vec<WindowScore>,
    top: Vec<(f64, SeqWindow)>,
    checked_at: usize,
    fired: u32,
}

impl SeqState {
    /// Smallest yaw step of the player's mouse settings, if known.
    pub fn set_mouse_step(&mut self, step: Option<f64>) {
        self.mouse_step = step.filter(|s| *s > 0.0);
    }
    /// Forgets the view history (spawn); scores of the match are kept.
    pub fn reset_view(&mut self) {
        self.rows.clear();
        self.ticks = 0;
        self.last = None;
        self.prev_speed = 0.0;
        self.prev_err = None;
        self.appear = None;
        self.was_on_target = false;
        self.last_anchor = None;
        self.pending.clear();
    }
    /// Window scores of the current match, in time order.
    pub fn scores(&self) -> &[WindowScore] {
        &self.scores
    }
    /// Times the rule fired this match.
    pub fn fired(&self) -> u32 {
        self.fired
    }

    fn anchor(&mut self, cfg: &SeqConfig, t: u64, kind: AnchorKind) {
        if self.ticks == 0 {
            return;
        }
        let tick = self.ticks - 1;
        if self
            .last_anchor
            .is_some_and(|a| tick < a + cfg.min_gap_ticks.max(1) as u64)
        {
            return;
        }
        if (tick + 1) < cfg.min_valid_ticks.min(WINDOW_BEFORE) as u64 {
            return;
        }
        self.last_anchor = Some(tick);
        self.pending.push_back((tick, t, kind));
    }

    /// Records the score of a finished window, keeping the best windows.
    pub fn record(&mut self, score: WindowScore, window: SeqWindow, keep: usize) {
        self.scores.push(score);
        if keep == 0 {
            return;
        }
        if self.top.len() < keep {
            self.top.push((score.logit, window));
        } else if let Some((i, _)) = self
            .top
            .iter()
            .enumerate()
            .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))
        {
            if score.logit > self.top[i].0 {
                self.top[i] = (score.logit, window);
            }
        }
    }
}

/// Updates the tracker for one frame and appends finished windows to `out`.
pub fn on_frame(
    aim: &AimConfig,
    cfg: &SeqConfig,
    st: &mut SeqState,
    f: &Frame,
    eye: Vec3,
    targets: &[Target],
    out: &mut Vec<SeqWindow>,
) {
    let t = f.server_time_ms;
    let mut row = [0f32; NUM_CHANNELS];
    let (dts, dyaw, dpitch, speed) = match st.last {
        Some((lt, ly, lp)) if t > lt => {
            let dts = (t - lt).min(250) as f64 / 1000.0;
            let dyaw = wrap_deg(f.yaw - ly);
            let dpitch = f.pitch - lp;
            (dts, dyaw, dpitch, view_delta(ly, lp, f.yaw, f.pitch) / dts)
        }
        Some(_) => return,
        None => (0.03125, 0.0, 0.0, 0.0),
    };
    st.last = Some((t, f.yaw, f.pitch));
    row[0] = slog(dyaw / dts) as f32;
    row[1] = slog(dpitch / dts) as f32;
    row[2] = speed.ln_1p() as f32;
    row[3] = slog((speed - st.prev_speed) / dts) as f32;
    st.prev_speed = speed;
    if let Some(step) = st.mouse_step {
        if dyaw.abs() > 1e-9 {
            let k = dyaw / step;
            row[4] = (k - k.round()).abs() as f32;
        }
    }
    // Nearest enemy in line of sight, by angle from the view.
    let nearest = targets
        .iter()
        .filter(|tg| tg.los)
        .map(|tg| (tg, aim_error(eye, f.yaw, f.pitch, tg.center)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match nearest {
        Some((tg, err)) => {
            let (ty, tp) = angles_of(tg.center.sub(eye));
            row[5] = slog(wrap_deg(ty - f.yaw)) as f32;
            row[6] = slog(tp - f.pitch) as f32;
            row[7] = err.min(180.0).ln_1p() as f32;
            if let Some((pid, perr)) = st.prev_err {
                if pid == tg.id {
                    row[8] = slog((err - perr) / dts) as f32;
                }
            }
            row[9] = (err / tg.radius_deg.max(0.05)).ln_1p() as f32;
            let in_view = wrap_deg(ty - f.yaw).abs() <= aim.view_half_angle_deg;
            row[10] = f32::from(u8::from(in_view));
            if in_view {
                let since = match st.appear {
                    Some((id, s)) if id == tg.id => s,
                    _ => t,
                };
                st.appear = Some((tg.id, since));
                row[12] = (t.saturating_sub(since) as f64 / 1000.0).min(2.0) as f32;
            } else {
                st.appear = None;
            }
            st.prev_err = Some((tg.id, err));
        }
        None => {
            row[7] = NO_TARGET_ERR.ln_1p() as f32;
            st.prev_err = None;
            st.appear = None;
        }
    }
    let on_target = targets
        .iter()
        .any(|tg| tg.los && over_body(aim, eye, f.yaw, f.pitch, tg));
    row[11] = f32::from(u8::from(on_target));
    st.rows.push_back(row);
    if st.rows.len() > WINDOW_LEN {
        st.rows.pop_front();
    }
    st.ticks += 1;
    if on_target && !st.was_on_target {
        st.anchor(cfg, t, AnchorKind::Acquisition);
    }
    st.was_on_target = on_target;
    // Finished windows: the anchor row plus WINDOW_AFTER rows are in.
    while let Some(&(tick, at, kind)) = st.pending.front() {
        if st.ticks < tick + 1 + WINDOW_AFTER as u64 {
            break;
        }
        st.pending.pop_front();
        let have = st.rows.len();
        let valid_from = WINDOW_LEN - have.min(WINDOW_LEN);
        let mut data = vec![0f32; WINDOW_LEN * NUM_CHANNELS];
        for (k, r) in st.rows.iter().enumerate() {
            let dst = (valid_from + k) * NUM_CHANNELS;
            data[dst..dst + NUM_CHANNELS].copy_from_slice(r);
        }
        out.push(SeqWindow {
            player: f.player,
            anchor_ms: at,
            kind,
            valid_from,
            data,
        });
    }
}

/// Marks a shot on the latest tick and anchors a window on it.
pub fn on_shot(cfg: &SeqConfig, st: &mut SeqState, s: &Shot, hit_valid: Option<bool>) {
    let hit = s.target.is_some() && hit_valid != Some(false);
    if let Some(r) = st.rows.back_mut() {
        r[13] = 1.0;
        if hit {
            r[14] = 1.0;
        }
    } else {
        return;
    }
    st.anchor(cfg, s.server_time_ms, AnchorKind::Shot);
}

/// Window length declared by a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSpec {
    /// Ticks up to and including the anchor.
    pub before: usize,
    /// Ticks after the anchor.
    pub after: usize,
}

/// Per channel input normalization: `(raw - mean) / std`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Normalization {
    /// Mean per channel.
    pub mean: Vec<f32>,
    /// Standard deviation per channel.
    pub std: Vec<f32>,
}

/// One network layer. Activations are `channels x time`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Layer {
    /// 1D convolution over time with zero padding that keeps the length.
    /// Weights are `[output][input][kernel]`.
    Conv1d {
        /// Input channels.
        input: usize,
        /// Output channels.
        output: usize,
        /// Kernel width in ticks.
        kernel: usize,
        /// Spacing of the kernel taps.
        dilation: usize,
        /// Weights.
        weights: Vec<f32>,
        /// Bias per output channel.
        bias: Vec<f32>,
    },
    /// `max(0, x)`.
    Relu,
    /// Average over non overlapping groups of `size` ticks.
    AvgPool {
        /// Group size.
        size: usize,
    },
    /// Mean and maximum over time per channel (`2 x channels` outputs).
    GlobalAvgMax,
    /// Fully connected layer on a vector, weights `[output][input]`.
    Dense {
        /// Inputs.
        input: usize,
        /// Outputs.
        output: usize,
        /// Weights.
        weights: Vec<f32>,
        /// Bias per output.
        bias: Vec<f32>,
    },
}

impl Layer {
    /// Output shape `(channels, time)` for an input shape, or an error.
    pub fn output_shape(&self, c: usize, t: usize) -> Result<(usize, usize), String> {
        match self {
            Layer::Conv1d {
                input,
                output,
                kernel,
                dilation,
                weights,
                bias,
            } => {
                if *input != c || t < 2 {
                    return Err(format!("conv1d expects {} channels, got {}", input, c));
                }
                if *kernel == 0 || *dilation == 0 || (*kernel - 1) * *dilation >= t {
                    return Err("conv1d kernel does not fit".into());
                }
                if weights.len() != output * input * kernel || bias.len() != *output {
                    return Err("conv1d weight count mismatch".into());
                }
                Ok((*output, t))
            }
            Layer::Relu => Ok((c, t)),
            Layer::AvgPool { size } => {
                if *size == 0 || t / size == 0 {
                    return Err("avg_pool size does not fit".into());
                }
                Ok((c, t / size))
            }
            Layer::GlobalAvgMax => Ok((2 * c, 1)),
            Layer::Dense {
                input,
                output,
                weights,
                bias,
            } => {
                if t != 1 || *input != c {
                    return Err(format!(
                        "dense expects a vector of {}, got {}x{}",
                        input, c, t
                    ));
                }
                if weights.len() != output * input || bias.len() != *output {
                    return Err("dense weight count mismatch".into());
                }
                Ok((*output, 1))
            }
        }
    }

    /// Number of trainable parameters.
    pub fn parameters(&self) -> usize {
        match self {
            Layer::Conv1d { weights, bias, .. } | Layer::Dense { weights, bias, .. } => {
                weights.len() + bias.len()
            }
            _ => 0,
        }
    }

    /// Runs the layer: `x` is `c x t`, the result is written to `y`.
    pub fn forward(&self, x: &[f32], c: usize, t: usize, y: &mut Vec<f32>) {
        y.clear();
        match self {
            Layer::Conv1d {
                input,
                output,
                kernel,
                dilation,
                weights,
                bias,
            } => {
                y.resize(output * t, 0.0);
                let pad = dilation * (kernel - 1) / 2;
                for o in 0..*output {
                    let yo = &mut y[o * t..(o + 1) * t];
                    yo.iter_mut().for_each(|v| *v = bias[o]);
                    for i in 0..*input {
                        let xi = &x[i * t..(i + 1) * t];
                        for j in 0..*kernel {
                            let w = weights[(o * input + i) * kernel + j];
                            // y[s] += w * x[s + j*dil - pad] for valid s.
                            let off = (j * dilation) as isize - pad as isize;
                            let lo = (-off).max(0) as usize;
                            let hi = (t as isize - off).min(t as isize).max(0) as usize;
                            if lo >= hi {
                                continue;
                            }
                            let src =
                                &xi[(lo as isize + off) as usize..(hi as isize + off) as usize];
                            for (d, s) in yo[lo..hi].iter_mut().zip(src) {
                                *d += w * s;
                            }
                        }
                    }
                }
            }
            Layer::Relu => y.extend(x.iter().map(|v| v.max(0.0))),
            Layer::AvgPool { size } => {
                let to = t / size;
                let k = 1.0 / *size as f32;
                for ch in 0..c {
                    let xc = &x[ch * t..(ch + 1) * t];
                    for s in 0..to {
                        let sum: f32 = xc[s * size..(s + 1) * size].iter().sum();
                        y.push(sum * k);
                    }
                }
            }
            Layer::GlobalAvgMax => {
                let k = 1.0 / t as f32;
                for ch in 0..c {
                    let sum: f32 = x[ch * t..(ch + 1) * t].iter().sum();
                    y.push(sum * k);
                }
                for ch in 0..c {
                    let m = x[ch * t..(ch + 1) * t]
                        .iter()
                        .fold(f32::NEG_INFINITY, |a, b| a.max(*b));
                    y.push(m);
                }
            }
            Layer::Dense {
                input,
                output,
                weights,
                bias,
            } => {
                for o in 0..*output {
                    let w = &weights[o * input..(o + 1) * input];
                    let s: f32 = w.iter().zip(&x[..*input]).map(|(a, b)| a * b).sum();
                    y.push(s + bias[o]);
                }
            }
        }
    }
}

/// Platt scaling of the raw network output: `a * raw + b` is the
/// calibrated log odds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calibration {
    /// Method id (`platt`).
    pub method: String,
    /// Slope.
    pub a: f64,
    /// Intercept.
    pub b: f64,
}

impl Default for Calibration {
    fn default() -> Self {
        Calibration {
            method: "platt".into(),
            a: 1.0,
            b: 0.0,
        }
    }
}

/// How window scores become one per player and match score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AggregateSpec {
    /// Calibrated window log odds are clipped to `[-clip, clip]`.
    pub clip: f64,
    /// Share of the highest scoring windows that is averaged.
    pub top_fraction: f64,
    /// Windows needed before the aggregate is used.
    pub min_windows: usize,
    /// Aggregate log odds that fires `aim.seq`.
    pub threshold: f64,
    /// Platt scaling of the aggregate to a per match probability (fit with
    /// balanced classes, so its log odds read as a likelihood ratio).
    #[serde(default)]
    pub match_calibration: Calibration,
}

impl Default for AggregateSpec {
    fn default() -> Self {
        AggregateSpec {
            clip: 6.0,
            top_fraction: 0.5,
            min_windows: 12,
            threshold: 2.0,
            match_calibration: Calibration::default(),
        }
    }
}

impl AggregateSpec {
    /// Mean of the top share of clipped window log odds. `None` with fewer
    /// than `min_windows` windows (never fewer than 2).
    pub fn aggregate(&self, logits: &[f64], min_windows: usize) -> Option<f64> {
        let need = min_windows.max(2);
        if logits.len() < need {
            return None;
        }
        let mut v: Vec<f64> = logits
            .iter()
            .map(|l| l.clamp(-self.clip, self.clip))
            .collect();
        v.sort_by(|a, b| b.total_cmp(a));
        let k = ((v.len() as f64 * self.top_fraction.clamp(0.0, 1.0)).ceil() as usize)
            .clamp(1, v.len());
        Some(v[..k].iter().sum::<f64>() / k as f64)
    }

    /// Largest aggregate over the checkpoints the engine evaluates: after
    /// `min_windows` windows and then every `check_every` windows. This is
    /// the score that decides whether the rule fires in a match.
    pub fn max_over_checks(
        &self,
        logits: &[f64],
        min_windows: usize,
        check_every: usize,
    ) -> Option<f64> {
        let need = min_windows.max(2);
        let step = check_every.max(1);
        let mut best: Option<f64> = None;
        let mut n = need;
        while n <= logits.len() {
            if let Some(a) = self.aggregate(&logits[..n], need) {
                best = Some(best.map_or(a, |b: f64| b.max(a)));
            }
            n += step;
        }
        best
    }
}

/// Scratch buffers reused across windows.
#[derive(Clone, Debug, Default)]
pub struct SeqScratch {
    x: Vec<f32>,
    a: Vec<f32>,
    b: Vec<f32>,
}

/// A trained sequence model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeqModel {
    /// Format id, [`FORMAT`].
    pub format: String,
    /// Model name.
    pub name: String,
    /// Model version, bumped on every retrain that ships.
    pub version: u32,
    /// Input channel names, must equal [`CHANNELS`].
    pub channels: Vec<String>,
    /// Window length, must equal [`WINDOW_BEFORE`] and [`WINDOW_AFTER`].
    pub window: WindowSpec,
    /// Input normalization.
    pub norm: Normalization,
    /// Layers, applied in order; the last one outputs one value.
    pub layers: Vec<Layer>,
    /// Window calibration.
    pub calibration: Calibration,
    /// Per match aggregation.
    pub aggregate: AggregateSpec,
    /// Training facts: seeds, data counts, held out metrics.
    #[serde(default)]
    pub metadata: serde_json::Value,
}

impl SeqModel {
    /// Parses and validates a model.
    ///
    /// # Errors
    /// Returns a description of the parse or validation failure.
    pub fn from_json(s: &str) -> Result<SeqModel, String> {
        let m: SeqModel = serde_json::from_str(s).map_err(|e| e.to_string())?;
        m.validate()?;
        Ok(m)
    }

    /// Reads a model from a file.
    ///
    /// # Errors
    /// I/O, parse or validation failure.
    pub fn from_path(path: impl AsRef<std::path::Path>) -> Result<SeqModel, String> {
        let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        SeqModel::from_json(&s)
    }

    /// Serializes to pretty JSON.
    ///
    /// # Errors
    /// Only for non finite numbers.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Checks format, channels, window, shapes and finiteness.
    ///
    /// # Errors
    /// A description of the first problem found.
    pub fn validate(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("unknown format {:?}", self.format));
        }
        if self.channels.len() != NUM_CHANNELS
            || self.channels.iter().zip(CHANNELS).any(|(a, b)| a != b)
        {
            return Err("channel list does not match this version of valkyr".into());
        }
        if self.window.before != WINDOW_BEFORE || self.window.after != WINDOW_AFTER {
            return Err("window length does not match this version of valkyr".into());
        }
        if self.norm.mean.len() != NUM_CHANNELS || self.norm.std.len() != NUM_CHANNELS {
            return Err("normalization length mismatch".into());
        }
        if self.norm.std.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
            return Err("normalization std must be positive".into());
        }
        let (mut c, mut t) = (NUM_CHANNELS, WINDOW_LEN);
        for l in &self.layers {
            (c, t) = l.output_shape(c, t)?;
            let finite = match l {
                Layer::Conv1d { weights, bias, .. } | Layer::Dense { weights, bias, .. } => {
                    weights.iter().chain(bias).all(|v| v.is_finite())
                }
                _ => true,
            };
            if !finite {
                return Err("non finite weight".into());
            }
        }
        if (c, t) != (1, 1) {
            return Err(format!(
                "network must end in one value, ends in {}x{}",
                c, t
            ));
        }
        Ok(())
    }

    /// Number of trainable parameters.
    pub fn parameters(&self) -> usize {
        self.layers.iter().map(Layer::parameters).sum()
    }

    /// Normalizes a raw window into `x` (channel major, `NUM_CHANNELS x
    /// WINDOW_LEN`). Missing rows and the channel `drop`, if any, become 0
    /// (the training mean).
    pub fn normalize_into(&self, w: &SeqWindow, drop: Option<usize>, x: &mut Vec<f32>) {
        x.clear();
        x.resize(NUM_CHANNELS * WINDOW_LEN, 0.0);
        let from = w.valid_from.min(WINDOW_LEN);
        for ch in 0..NUM_CHANNELS {
            if drop == Some(ch) {
                continue;
            }
            let (m, s) = (self.norm.mean[ch], self.norm.std[ch]);
            let inv = 1.0 / s;
            for tt in from..WINDOW_LEN {
                let v = w.data.get(tt * NUM_CHANNELS + ch).copied().unwrap_or(m);
                x[ch * WINDOW_LEN + tt] = if v.is_finite() { (v - m) * inv } else { 0.0 };
            }
        }
    }

    /// Runs the layers on an already normalized input (`NUM_CHANNELS x
    /// WINDOW_LEN`, channel major) and returns the raw output.
    pub fn raw_normalized(&self, x: &[f32], scratch: &mut SeqScratch) -> f64 {
        scratch.x.clear();
        scratch.x.extend_from_slice(x);
        self.run(scratch)
    }

    fn run(&self, scratch: &mut SeqScratch) -> f64 {
        let SeqScratch { x, a, b } = scratch;
        let (mut c, mut t) = (NUM_CHANNELS, WINDOW_LEN);
        std::mem::swap(a, x);
        for l in &self.layers {
            l.forward(a, c, t, b);
            (c, t) = l.output_shape(c, t).unwrap_or((1, 1));
            std::mem::swap(a, b);
        }
        let out = a.first().copied().unwrap_or(0.0) as f64;
        std::mem::swap(a, x);
        out
    }

    /// Raw network output (uncalibrated log odds) for a window.
    pub fn raw(&self, w: &SeqWindow, scratch: &mut SeqScratch) -> f64 {
        self.normalize_into(w, None, &mut scratch.x);
        self.run(scratch)
    }

    /// Calibrated log odds of a raw output, clipped to the aggregate range.
    pub fn calibrate(&self, raw: f64) -> f64 {
        let c = self.aggregate.clip;
        (self.calibration.a * raw + self.calibration.b).clamp(-c, c)
    }

    /// Calibrated score of a window.
    pub fn score(&self, w: &SeqWindow, scratch: &mut SeqScratch) -> WindowScore {
        let logit = self.calibrate(self.raw(w, scratch));
        WindowScore {
            anchor_ms: w.anchor_ms,
            logit,
            probability: 1.0 / (1.0 + (-logit).exp()),
        }
    }

    /// Occlusion attribution: for every channel, how much the calibrated
    /// log odds drop when that channel is replaced by its training mean.
    /// Sorted by contribution, largest first.
    pub fn attribution(&self, w: &SeqWindow, scratch: &mut SeqScratch) -> Vec<(String, f64)> {
        let full = self.calibration.a * self.raw(w, scratch);
        let mut v: Vec<(String, f64)> = (0..NUM_CHANNELS)
            .map(|ch| {
                self.normalize_into(w, Some(ch), &mut scratch.x);
                let r = self.calibration.a * self.run(scratch);
                (CHANNELS[ch].to_string(), full - r)
            })
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    /// Per match probability for an aggregate (see
    /// [`AggregateSpec::match_calibration`]).
    pub fn match_probability(&self, aggregate: f64) -> f64 {
        let c = &self.aggregate.match_calibration;
        let z = c.a * aggregate + c.b;
        1.0 / (1.0 + (-z).exp())
    }
}

/// The sequence model shipped with valkyr (`models/aim-seq.json`), trained
/// by `tools/valkyr-train` on the simulation corpus. `None` if the bundled
/// file is not a valid model.
pub fn default_model() -> Option<SeqModel> {
    SeqModel::from_json(include_str!("../models/aim-seq.json")).ok()
}

/// Engine side state: the model, scratch buffers and optional capture.
#[derive(Clone, Debug, Default)]
pub(crate) struct EngineSeq {
    pub(crate) model: Option<SeqModel>,
    pub(crate) scratch: SeqScratch,
    pub(crate) capture: Option<Vec<SeqWindow>>,
    buf: Vec<SeqWindow>,
}

impl EngineSeq {
    pub(crate) fn new() -> Self {
        EngineSeq {
            model: default_model(),
            ..EngineSeq::default()
        }
    }
}

/// Engine hook for one frame: tracks windows, keeps captured ones and
/// scores finished ones.
#[allow(clippy::too_many_arguments)]
pub(crate) fn engine_frame(
    es: &mut EngineSeq,
    aim: &AimConfig,
    st: &mut SeqState,
    f: &Frame,
    eye: Vec3,
    targets: &[Target],
    out: &mut Vec<Flag>,
) {
    let scoring = aim.enabled && aim.seq.enabled && es.model.is_some();
    if !scoring && es.capture.is_none() {
        return;
    }
    let mut wins = std::mem::take(&mut es.buf);
    on_frame(aim, &aim.seq, st, f, eye, targets, &mut wins);
    for w in wins.drain(..) {
        if let Some(c) = es.capture.as_mut() {
            c.push(w.clone());
        }
        if let (true, Some(m)) = (scoring, es.model.as_ref()) {
            on_window(&aim.seq, st, m, w, &mut es.scratch, out);
        }
    }
    es.buf = wins;
}

/// Summary of a player's windows in one match.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeqSummary {
    /// Windows scored.
    pub windows: usize,
    /// Aggregate calibrated log odds at match end (`None` below the
    /// window minimum).
    pub aggregate: Option<f64>,
    /// Largest aggregate over the in match checkpoints.
    pub max_aggregate: Option<f64>,
    /// Per match probability of the end of match aggregate.
    pub probability: Option<f64>,
    /// Times `aim.seq` fired.
    pub fired: u32,
}

/// Effective minimum window count for a model and config.
pub fn min_windows(cfg: &SeqConfig, model: &SeqModel) -> usize {
    let m = if cfg.min_windows == 0 {
        model.aggregate.min_windows
    } else {
        cfg.min_windows
    };
    m.max(2)
}

/// End of match summary of a player.
pub fn summary(cfg: &SeqConfig, st: &SeqState, model: Option<&SeqModel>) -> SeqSummary {
    let Some(model) = model else {
        return SeqSummary::default();
    };
    let logits: Vec<f64> = st.scores.iter().map(|s| s.logit).collect();
    let need = min_windows(cfg, model);
    let agg = model.aggregate.aggregate(&logits, need);
    SeqSummary {
        windows: logits.len(),
        aggregate: agg,
        max_aggregate: model
            .aggregate
            .max_over_checks(&logits, need, cfg.check_every),
        probability: agg.map(|a| model.match_probability(a)),
        fired: st.fired,
    }
}

/// Scores one finished window, keeps it for evidence and runs the
/// `aim.seq` rule when a checkpoint is due.
pub fn on_window(
    cfg: &SeqConfig,
    st: &mut SeqState,
    model: &SeqModel,
    w: SeqWindow,
    scratch: &mut SeqScratch,
    out: &mut Vec<Flag>,
) {
    let score = model.score(&w, scratch);
    let (player, t) = (w.player, w.anchor_ms);
    st.record(score, w, cfg.evidence_windows.max(1));
    let n = st.scores.len();
    let need = min_windows(cfg, model);
    if n < need || !(n - need).is_multiple_of(cfg.check_every.max(1)) || n == st.checked_at {
        return;
    }
    st.checked_at = n;
    let logits: Vec<f64> = st.scores.iter().map(|s| s.logit).collect();
    let Some(agg) = model.aggregate.aggregate(&logits, need) else {
        return;
    };
    let threshold = cfg.threshold.unwrap_or(model.aggregate.threshold);
    if agg < threshold {
        return;
    }
    st.fired += 1;
    let p = model.match_probability(agg);
    let mut top: Vec<&(f64, SeqWindow)> = st.top.iter().collect();
    top.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut ev = vec![
        Evidence::new("aggregate_log_odds", agg, threshold, "logit"),
        Evidence::info("windows", n as f64, "count"),
        Evidence::info("match_probability", p, "p"),
    ];
    let mut channels: Vec<(String, f64)> = Vec::new();
    for (k, (l, w)) in top.iter().take(cfg.evidence_windows).enumerate() {
        ev.push(Evidence::info(
            &format!("window {} at {} ms", k + 1, w.anchor_ms),
            1.0 / (1.0 + (-l).exp()),
            "p",
        ));
        for (name, c) in model.attribution(w, scratch) {
            match channels.iter_mut().find(|x| x.0 == name) {
                Some(x) => x.1 += c,
                None => channels.push((name, c)),
            }
        }
    }
    let shown = top.len().min(cfg.evidence_windows).max(1) as f64;
    channels.iter_mut().for_each(|c| c.1 /= shown);
    channels.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let names: Vec<String> = channels
        .iter()
        .take(cfg.evidence_channels)
        .map(|c| c.0.clone())
        .collect();
    for (name, c) in channels.iter().take(cfg.evidence_channels) {
        ev.push(Evidence::info(&format!("channel {}", name), *c, "logit"));
    }
    out.push(Flag::new(
        "aim.seq",
        Category::Aim,
        player,
        t,
        (0.4 + (agg - threshold) / 4.0).clamp(0.4, 1.0),
        format!(
            "sequence model {} v{}: {} windows, aggregate log odds {:.2} (limit {:.2}); top signals: {}",
            model.name,
            model.version,
            n,
            agg,
            threshold,
            names.join(", ")
        ),
        ev,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny valid model: one dense output on the mean and max of the
    /// `err` channel (low error means cheat in this toy).
    fn toy() -> SeqModel {
        let mut w = vec![0f32; 2 * NUM_CHANNELS];
        w[7] = -2.0;
        SeqModel {
            format: FORMAT.into(),
            name: "toy".into(),
            version: 1,
            channels: CHANNELS.iter().map(|s| s.to_string()).collect(),
            window: WindowSpec {
                before: WINDOW_BEFORE,
                after: WINDOW_AFTER,
            },
            norm: Normalization {
                mean: vec![0.0; NUM_CHANNELS],
                std: vec![1.0; NUM_CHANNELS],
            },
            layers: vec![
                Layer::Conv1d {
                    input: NUM_CHANNELS,
                    output: NUM_CHANNELS,
                    kernel: 3,
                    dilation: 2,
                    weights: (0..NUM_CHANNELS * NUM_CHANNELS * 3)
                        .map(|i| {
                            let (o, r) = (i / (NUM_CHANNELS * 3), i % (NUM_CHANNELS * 3));
                            if r / 3 == o && r % 3 == 1 {
                                1.0
                            } else {
                                0.0
                            }
                        })
                        .collect(),
                    bias: vec![0.0; NUM_CHANNELS],
                },
                Layer::AvgPool { size: 2 },
                Layer::GlobalAvgMax,
                Layer::Dense {
                    input: 2 * NUM_CHANNELS,
                    output: 1,
                    weights: w,
                    bias: vec![3.0],
                },
            ],
            calibration: Calibration::default(),
            aggregate: AggregateSpec {
                min_windows: 4,
                threshold: 1.0,
                ..AggregateSpec::default()
            },
            metadata: serde_json::Value::Null,
        }
    }

    fn window(err: f32) -> SeqWindow {
        let mut data = vec![0f32; WINDOW_LEN * NUM_CHANNELS];
        for t in 0..WINDOW_LEN {
            data[t * NUM_CHANNELS + 7] = err;
        }
        SeqWindow {
            player: 1,
            anchor_ms: 0,
            kind: AnchorKind::Shot,
            valid_from: 0,
            data,
        }
    }

    #[test]
    fn toy_model_scores_and_round_trips() {
        let m = toy();
        m.validate().unwrap();
        let mut s = SeqScratch::default();
        // Identity conv on the center tap, pooling and mean keep the value.
        let r = m.raw(&window(1.0), &mut s);
        assert!((r - 1.0).abs() < 1e-5, "{}", r);
        assert!(m.raw(&window(0.0), &mut s) > m.raw(&window(2.0), &mut s));
        let back = SeqModel::from_json(&m.to_json().unwrap()).unwrap();
        assert_eq!(back.raw(&window(0.5), &mut s), m.raw(&window(0.5), &mut s));
        let a = m.attribution(&window(0.0), &mut s);
        assert_eq!(a.len(), NUM_CHANNELS);
        assert!(a.iter().all(|x| x.1.abs() < 1e-6));
        let a = m.attribution(&window(-1.0), &mut s);
        assert_eq!(a[0].0, "err");
        assert!(a[0].1 > 1.9);
        let mut bad = m.clone();
        bad.channels.pop();
        assert!(bad.validate().is_err());
        let mut bad = m.clone();
        bad.layers.pop();
        assert!(bad.validate().is_err());
        assert_eq!(
            m.parameters(),
            NUM_CHANNELS * NUM_CHANNELS * 3 + NUM_CHANNELS + 31
        );
    }

    #[test]
    fn aggregate_needs_several_windows() {
        let spec = AggregateSpec {
            top_fraction: 0.5,
            min_windows: 1,
            ..AggregateSpec::default()
        };
        assert_eq!(spec.aggregate(&[9.0], 1), None);
        assert_eq!(spec.aggregate(&[1.0, 3.0, -2.0, 0.0], 1), Some(2.0));
        assert_eq!(spec.aggregate(&[100.0, 100.0], 2), Some(6.0));
        let best = spec.max_over_checks(&[5.0, 5.0, -5.0, -5.0, -5.0, -5.0], 2, 2);
        assert_eq!(best, Some(5.0));
    }

    #[test]
    fn rule_fires_only_after_minimum_and_lists_evidence() {
        let m = toy();
        let cfg = SeqConfig::default();
        let mut st = SeqState::default();
        let mut s = SeqScratch::default();
        let mut out = Vec::new();
        for k in 0..3 {
            let mut w = window(-1.0);
            w.anchor_ms = k * 1000;
            on_window(&cfg, &mut st, &m, w, &mut s, &mut out);
        }
        assert!(out.is_empty());
        let mut w = window(-1.0);
        w.anchor_ms = 3000;
        on_window(&cfg, &mut st, &m, w, &mut s, &mut out);
        assert_eq!(out.len(), 1);
        let f = &out[0];
        assert_eq!(f.rule, "aim.seq");
        assert!(f.evidence.iter().any(|e| e.name == "channel err"));
        assert!(f.evidence.iter().any(|e| e.name.starts_with("window 1 at")));
        let sum = summary(&cfg, &st, Some(&m));
        assert_eq!(sum.windows, 4);
        assert_eq!(sum.fired, 1);
    }

    #[test]
    fn tracker_emits_windows_after_shots() {
        let aim = AimConfig::default();
        let cfg = SeqConfig::default();
        let mut st = SeqState::default();
        let mut out = Vec::new();
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let tg = [Target {
            id: 2,
            center: Vec3::new(0.0, 1.6, 10.0),
            los: true,
            radius_deg: 2.0,
        }];
        for k in 0..200u64 {
            let f = Frame {
                player: 1,
                seq: k,
                client_time_ms: k * 31,
                server_time_ms: k * 31,
                position: Vec3::ZERO,
                yaw: (k as f64 * 0.7).sin() * 20.0,
                pitch: 0.0,
                on_ground: true,
                jump: false,
            };
            on_frame(&aim, &cfg, &mut st, &f, eye, &tg, &mut out);
            if k % 10 == 5 {
                let s = Shot {
                    player: 1,
                    server_time_ms: k * 31,
                    client_time_ms: k * 31,
                    weapon: 0,
                    yaw: f.yaw,
                    pitch: 0.0,
                    target: Some(2),
                    bone: None,
                    latency_ms: 0,
                };
                on_shot(&cfg, &mut st, &s, Some(true));
            }
        }
        assert!(!out.is_empty());
        for w in &out {
            assert_eq!(w.data.len(), WINDOW_LEN * NUM_CHANNELS);
            assert!(w.data.iter().all(|v| v.is_finite()));
        }
        // Anchors respect the minimum gap.
        for p in out.windows(2) {
            assert!(p[1].anchor_ms - p[0].anchor_ms >= 16 * 31);
        }
        // The anchor row of a shot window carries the shot.
        let shot = out.iter().find(|w| w.kind == AnchorKind::Shot).unwrap();
        assert_eq!(shot.data[(WINDOW_BEFORE - 1) * NUM_CHANNELS + 13], 1.0);
    }
}
