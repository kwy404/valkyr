//! Network forensics: sequence numbers and replay protection, input rate,
//! clock drift (speed hacks), fake lag and lag switches, and shot timing
//! entropy (macros on semi automatic weapons).

use crate::event::{Frame, Shot};
use crate::flag::{severity_from_ratio, Category, Evidence, Flag};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Network thresholds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    /// Master switch.
    pub enabled: bool,
    /// Width of the anti replay window in packets (at most 64).
    pub replay_window: u64,
    /// Highest legitimate input rate in packets per second.
    pub max_rate_hz: f64,
    /// Window for the rate check in ms.
    pub rate_window_ms: u64,
    /// Window for clock drift estimation in ms.
    pub drift_window_ms: u64,
    /// Drift is only judged once the window spans this much server time.
    pub drift_min_span_ms: u64,
    /// Relative clock speed above which `network.timescale` fires
    /// (0.04 means the client clock runs 4 percent fast).
    pub drift_tolerance: f64,
    /// A delivery gap at least this long starts a lag episode, in ms.
    pub lag_gap_ms: u64,
    /// Packets arriving within this window after a gap count as a burst.
    pub burst_window_ms: u64,
    /// Packets needed in that window to call it a burst.
    pub burst_min_packets: u32,
    /// Hits within this many ms after a burst count as advantage.
    pub advantage_window_ms: u64,
    /// Bursts needed before fake lag is judged.
    pub fake_lag_min_bursts: u32,
    /// Share of bursts that end in an advantage that fires `network.fake_lag`.
    pub fake_lag_ratio: f64,
    /// Semi automatic shots needed before timing entropy is judged.
    pub macro_min_shots: usize,
    /// Entropy in bits (5 ms buckets) below which shot timing looks scripted.
    pub macro_entropy_bits: f64,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig {
            enabled: true,
            replay_window: 64,
            max_rate_hz: 90.0,
            rate_window_ms: 1000,
            drift_window_ms: 8000,
            drift_min_span_ms: 5000,
            drift_tolerance: 0.04,
            lag_gap_ms: 250,
            burst_window_ms: 40,
            burst_min_packets: 4,
            advantage_window_ms: 400,
            fake_lag_min_bursts: 4,
            fake_lag_ratio: 0.65,
            macro_min_shots: 16,
            macro_entropy_bits: 1.2,
        }
    }
}

#[derive(Clone, Debug)]
struct Burst {
    gap_start: u64,
    end: u64,
    advantaged: bool,
}

/// Per player network state.
#[derive(Clone, Debug, Default)]
pub struct NetworkState {
    highest: Option<u64>,
    bitmap: u64,
    arrivals: VecDeque<(u64, u64)>,
    last_client: u64,
    last_arrival: Option<u64>,
    gap_start: Option<u64>,
    burst_count: u32,
    burst_first: u64,
    bursts: VecDeque<Burst>,
    semi_shots: VecDeque<u64>,
}

/// Result of the sequence check for one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeqStatus {
    /// New packet, process it.
    Fresh,
    /// Already seen or too old: drop it.
    Replayed,
}

/// Runs the network rules for one frame. Returns whether the frame should be
/// processed by the other detectors.
pub fn check_frame(
    cfg: &NetworkConfig,
    st: &mut NetworkState,
    f: &Frame,
    out: &mut Vec<Flag>,
) -> SeqStatus {
    if !cfg.enabled {
        return SeqStatus::Fresh;
    }
    let p = f.player;
    let t = f.server_time_ms;
    let window = cfg.replay_window.clamp(1, 64);
    // Anti replay sliding window, as used by packet security protocols.
    match st.highest {
        None => {
            st.highest = Some(f.seq);
            st.bitmap = 1;
        }
        Some(h) if f.seq > h => {
            let shift = f.seq - h;
            st.bitmap = if shift >= 64 {
                1
            } else {
                (st.bitmap << shift) | 1
            };
            st.highest = Some(f.seq);
        }
        Some(h) => {
            let off = h - f.seq;
            let dup = off < window && st.bitmap & (1u64 << off) != 0;
            if off >= window || dup {
                out.push(Flag::new(
                    "network.replay",
                    Category::Network,
                    p,
                    t,
                    if dup { 0.8 } else { 0.6 },
                    if dup {
                        format!(
                            "input sequence {} was already received (replayed packet)",
                            f.seq
                        )
                    } else {
                        format!(
                            "input sequence {} is {} behind the newest, outside the replay window",
                            f.seq, off
                        )
                    },
                    vec![
                        Evidence::info("seq", f.seq as f64, "seq"),
                        Evidence::new("behind_newest", off as f64, window as f64, "packets"),
                    ],
                ));
                return SeqStatus::Replayed;
            }
            st.bitmap |= 1u64 << off;
        }
    }

    // Rate limit.
    st.arrivals.push_back((t, f.client_time_ms));
    let keep = cfg.drift_window_ms.max(cfg.rate_window_ms);
    while st
        .arrivals
        .front()
        .is_some_and(|(s, _)| t.saturating_sub(*s) > keep)
    {
        st.arrivals.pop_front();
    }
    let recent = st
        .arrivals
        .iter()
        .rev()
        .take_while(|(s, _)| t.saturating_sub(*s) < cfg.rate_window_ms)
        .count();
    let limit = cfg.max_rate_hz * cfg.rate_window_ms as f64 / 1000.0;
    if recent as f64 > limit * 1.5 && recent > 8 {
        out.push(Flag::new(
            "network.rate",
            Category::Network,
            p,
            t,
            severity_from_ratio(recent as f64 / limit, 4.0),
            format!(
                "{} inputs within {} ms, limit {:.0}",
                recent, cfg.rate_window_ms, limit
            ),
            vec![Evidence::new("inputs", recent as f64, limit, "packets")],
        ));
    }

    // Clock drift: the minimum one way offset (server minus client) only
    // moves when the clocks run at different speeds, network jitter only
    // adds delay on top of it.
    if f.client_time_ms < st.last_client && st.last_client - f.client_time_ms > 50 {
        out.push(Flag::new(
            "network.clock_regress",
            Category::Network,
            p,
            t,
            0.5,
            format!(
                "client clock went back {} ms",
                st.last_client - f.client_time_ms
            ),
            vec![Evidence::info(
                "regress",
                (st.last_client - f.client_time_ms) as f64,
                "ms",
            )],
        ));
    }
    st.last_client = st.last_client.max(f.client_time_ms);
    if let (Some(first), Some(last)) = (st.arrivals.front(), st.arrivals.back()) {
        let span = last.0.saturating_sub(first.0);
        if span >= cfg.drift_min_span_ms {
            let mid = first.0 + span / 2;
            let mut min_a = i128::MAX;
            let mut min_b = i128::MAX;
            for (s, c) in &st.arrivals {
                let d = *s as i128 - *c as i128;
                if *s < mid {
                    min_a = min_a.min(d);
                } else {
                    min_b = min_b.min(d);
                }
            }
            let rate = (min_a - min_b) as f64 / (span as f64 / 2.0);
            if rate > cfg.drift_tolerance {
                out.push(Flag::new(
                    "network.timescale",
                    Category::Network,
                    p,
                    t,
                    severity_from_ratio(rate / cfg.drift_tolerance, 8.0),
                    format!(
                        "client clock runs {:.1}% faster than the server clock over {:.1} s",
                        rate * 100.0,
                        span as f64 / 1000.0
                    ),
                    vec![
                        Evidence::new(
                            "clock_speed",
                            1.0 + rate,
                            1.0 + cfg.drift_tolerance,
                            "ratio",
                        ),
                        Evidence::info("span", span as f64, "ms"),
                    ],
                ));
                st.arrivals.clear();
            }
        }
    }

    // Lag episodes: a long delivery gap followed by a burst of packets.
    if let Some(prev) = st.last_arrival {
        let gap = t.saturating_sub(prev);
        if gap >= cfg.lag_gap_ms {
            st.gap_start = Some(prev);
            st.burst_count = 1;
            st.burst_first = t;
        } else if let Some(gs) = st.gap_start {
            if t.saturating_sub(st.burst_first) <= cfg.burst_window_ms {
                st.burst_count += 1;
                if st.burst_count == cfg.burst_min_packets {
                    st.bursts.push_back(Burst {
                        gap_start: gs,
                        end: t,
                        advantaged: false,
                    });
                    if st.bursts.len() > 20 {
                        st.bursts.pop_front();
                    }
                }
            } else {
                st.gap_start = None;
            }
        }
    }
    st.last_arrival = Some(t);
    SeqStatus::Fresh
}

/// Records a shot for fake lag correlation and macro timing.
pub fn check_shot(
    cfg: &NetworkConfig,
    st: &mut NetworkState,
    s: &Shot,
    semi_auto: bool,
    out: &mut Vec<Flag>,
) {
    if !cfg.enabled {
        return;
    }
    let t = s.server_time_ms;
    if s.target.is_some() {
        let mut changed = false;
        for b in st.bursts.iter_mut() {
            if !b.advantaged && t >= b.gap_start && t <= b.end + cfg.advantage_window_ms {
                b.advantaged = true;
                changed = true;
            }
        }
        let n = st.bursts.len() as u32;
        if changed && n >= cfg.fake_lag_min_bursts {
            let adv = st.bursts.iter().filter(|b| b.advantaged).count() as f64;
            let ratio = adv / n as f64;
            if ratio >= cfg.fake_lag_ratio {
                out.push(Flag::new(
                    "network.fake_lag",
                    Category::Network,
                    s.player,
                    t,
                    severity_from_ratio(ratio / cfg.fake_lag_ratio, 1.5),
                    format!(
                        "{} of {} lag bursts ended in a hit within {} ms, lag lines up with advantage",
                        adv as u32, n, cfg.advantage_window_ms
                    ),
                    vec![
                        Evidence::new("advantage_ratio", ratio, cfg.fake_lag_ratio, "share"),
                        Evidence::info("bursts", n as f64, "count"),
                    ],
                ));
                st.bursts.clear();
            }
        }
    }
    if semi_auto {
        st.semi_shots.push_back(s.client_time_ms);
        if st.semi_shots.len() > cfg.macro_min_shots + 1 {
            st.semi_shots.pop_front();
        }
        if st.semi_shots.len() > cfg.macro_min_shots {
            let intervals: Vec<u64> = st
                .semi_shots
                .iter()
                .zip(st.semi_shots.iter().skip(1))
                .map(|(a, b)| b.saturating_sub(*a))
                .collect();
            // Only judge rapid sequences, slow deliberate shots are not macros.
            let mean = intervals.iter().sum::<u64>() as f64 / intervals.len() as f64;
            if mean < 400.0 {
                let h = entropy_bits(&intervals, 5);
                if h < cfg.macro_entropy_bits {
                    out.push(Flag::new(
                        "network.macro",
                        Category::Network,
                        s.player,
                        t,
                        0.4 + 0.6 * (1.0 - h / cfg.macro_entropy_bits.max(1e-9)),
                        format!(
                            "last {} semi automatic shots were spaced with {:.2} bits of timing entropy, humans vary more",
                            intervals.len(),
                            h
                        ),
                        vec![
                            Evidence::new("entropy", h, cfg.macro_entropy_bits, "bits"),
                            Evidence::info("mean_interval", mean, "ms"),
                        ],
                    ));
                    st.semi_shots.clear();
                }
            }
        }
    }
}

/// Shannon entropy in bits of values bucketed by `bucket`.
pub fn entropy_bits(values: &[u64], bucket: u64) -> f64 {
    let mut counts = std::collections::BTreeMap::new();
    for v in values {
        *counts.entry(v / bucket.max(1)).or_insert(0u32) += 1;
    }
    let n = values.len() as f64;
    counts
        .values()
        .map(|c| {
            let p = *c as f64 / n;
            -p * p.log2()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec3;

    fn f(seq: u64, client: u64, server: u64) -> Frame {
        Frame {
            player: 3,
            seq,
            client_time_ms: client,
            server_time_ms: server,
            position: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            jump: false,
        }
    }

    #[test]
    fn replay_window() {
        let cfg = NetworkConfig::default();
        let mut st = NetworkState::default();
        let mut out = vec![];
        assert_eq!(
            check_frame(&cfg, &mut st, &f(10, 0, 0), &mut out),
            SeqStatus::Fresh
        );
        assert_eq!(
            check_frame(&cfg, &mut st, &f(12, 32, 32), &mut out),
            SeqStatus::Fresh
        );
        assert_eq!(
            check_frame(&cfg, &mut st, &f(11, 16, 40), &mut out),
            SeqStatus::Fresh
        );
        assert!(out.is_empty());
        assert_eq!(
            check_frame(&cfg, &mut st, &f(11, 16, 50), &mut out),
            SeqStatus::Replayed
        );
        assert_eq!(
            check_frame(&cfg, &mut st, &f(200, 3000, 3000), &mut out),
            SeqStatus::Fresh
        );
        assert_eq!(
            check_frame(&cfg, &mut st, &f(100, 1600, 3010), &mut out),
            SeqStatus::Replayed
        );
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn drift_detects_speedhack_not_jitter() {
        let cfg = NetworkConfig::default();
        let mut honest = NetworkState::default();
        let mut cheat = NetworkState::default();
        let mut out = vec![];
        let mut seed = 7u64;
        for i in 0..400u64 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let jitter = (seed >> 33) % 120;
            let client = i * 25;
            check_frame(
                &cfg,
                &mut honest,
                &f(i, client, 1000 + client + 30 + jitter),
                &mut out,
            );
        }
        assert!(out.is_empty(), "{:?}", out);
        for i in 0..400u64 {
            let server = i * 25;
            let client = server * 13 / 10;
            check_frame(&cfg, &mut cheat, &f(i, client, 1000 + server), &mut out);
        }
        assert!(out.iter().any(|x| x.rule == "network.timescale"));
    }

    #[test]
    fn entropy() {
        assert_eq!(entropy_bits(&[100, 100, 100, 100], 5), 0.0);
        assert!((entropy_bits(&[0, 5, 10, 15], 5) - 2.0).abs() < 1e-9);
    }
}
