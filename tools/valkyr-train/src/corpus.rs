//! Training data: input windows captured by the real engine from
//! simulated matches (labelled by the simulator's ground truth) and from
//! recordings labelled by reviewers.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use valkyr_core::learning::{LabelClass, LabelStore};
use valkyr_core::seq::SeqWindow;
use valkyr_core::{Engine, Recording};
use valkyr_sim::arena::Arena;
use valkyr_sim::eval::EngineSetup;
use valkyr_sim::profile::{Archetype, Cheat, Role};
use valkyr_sim::rng::mix;
use valkyr_sim::run::run_match;
use valkyr_sim::sim::{simulate, Scenario};

/// Aim cheats the model learns, in report order.
pub const AIM_CHEATS: [Cheat; 4] = [
    Cheat::BlatantAimbot,
    Cheat::HumanizedAimbot,
    Cheat::LowFovAssist,
    Cheat::Triggerbot,
];

/// One window with its label.
#[derive(Clone, Debug)]
pub struct Sample {
    /// Raw window as captured by the engine.
    pub window: SeqWindow,
    /// Positive class (aim cheat).
    pub label: bool,
    /// Index of the player match in [`Split::groups`].
    pub group: usize,
    /// Sample weight before class balancing.
    pub weight: f32,
}

/// One player in one match.
#[derive(Clone, Debug)]
pub struct Group {
    /// `honest`, a cheat name, or `review:cheat` / `review:clean`.
    pub kind: String,
    /// Positive class.
    pub label: bool,
    /// Population bracket of the match report.
    pub bracket: u32,
    /// End of match features (aim and information).
    pub features: BTreeMap<String, f64>,
    /// Indices of its windows in [`Split::samples`], in time order.
    pub windows: Vec<usize>,
}

/// A set of samples and the player matches they belong to.
#[derive(Clone, Debug, Default)]
pub struct Split {
    /// Windows.
    pub samples: Vec<Sample>,
    /// Player matches.
    pub groups: Vec<Group>,
    /// Matches simulated or replayed.
    pub matches: usize,
}

impl Split {
    /// Appends another split.
    pub fn extend(&mut self, other: Split) {
        let base = self.samples.len();
        let gbase = self.groups.len();
        for mut s in other.samples {
            s.group += gbase;
            self.samples.push(s);
        }
        for mut g in other.groups {
            g.windows.iter_mut().for_each(|w| *w += base);
            self.groups.push(g);
        }
        self.matches += other.matches;
    }

    /// Window counts per group kind.
    pub fn window_counts(&self) -> BTreeMap<String, usize> {
        let mut m = BTreeMap::new();
        for g in &self.groups {
            *m.entry(g.kind.clone()).or_insert(0) += g.windows.len();
        }
        m
    }

    /// Player match counts per group kind.
    pub fn group_counts(&self) -> BTreeMap<String, usize> {
        let mut m = BTreeMap::new();
        for g in &self.groups {
            *m.entry(g.kind.clone()).or_insert(0) += 1;
        }
        m
    }
}

/// Roles of aim training match `m`: six honest players cycling through the
/// archetypes and the four aim cheats on an average or skilled hand.
pub fn aim_roles(m: usize) -> Vec<Role> {
    let mut out = Vec::with_capacity(10);
    let mut h = 0;
    let mut c = 0;
    for slot in 0..10 {
        if matches!(slot, 1 | 3 | 6 | 8) {
            let cheat = AIM_CHEATS[(m + c) % AIM_CHEATS.len()];
            let base = if (m + c) % 2 == 0 {
                Archetype::Average
            } else {
                Archetype::Skilled
            };
            out.push(Role::Cheater(cheat, base));
            c += 1;
        } else {
            out.push(Role::Honest(
                Archetype::CYCLE[(m * 6 + h) % Archetype::CYCLE.len()],
            ));
            h += 1;
        }
    }
    out
}

/// Scenarios of one kind with seeds `mix(seed, salt + m)`.
pub fn scenarios(
    seed: u64,
    salt: u64,
    n: usize,
    duration_s: f64,
    roles: fn(usize) -> Vec<Role>,
) -> Vec<Scenario> {
    (0..n)
        .map(|m| Scenario::new(mix(seed, salt + m as u64), roles(m), duration_s))
        .collect()
}

fn capture_match(arena: &Arena, sc: &Scenario) -> Split {
    let data = simulate(arena, sc);
    let mut engine = EngineSetup::new(valkyr_core::aim::default_model()).engine(arena);
    engine.set_seq_model(None);
    engine.set_seq_capture(true);
    let res = run_match(&mut engine, &data, None);
    let windows = engine.take_seq_windows();
    let mut split = Split {
        matches: 1,
        ..Split::default()
    };
    for (meta, r) in data.players.iter().zip(&res) {
        let (label, kind) = match meta.role {
            Role::Honest(_) => (false, "honest".to_string()),
            Role::Cheater(c, _) => (c.is_aim(), c.name().to_string()),
        };
        let start = meta.cheat_start_ms.unwrap_or(0);
        let gi = split.groups.len();
        let mut g = Group {
            kind,
            label,
            bracket: r.report.as_ref().map_or(0, |x| x.bracket),
            features: r
                .report
                .as_ref()
                .map(|x| x.features.clone())
                .unwrap_or_default(),
            windows: Vec::new(),
        };
        for w in windows
            .iter()
            .filter(|w| w.player == meta.id && w.anchor_ms >= start)
        {
            g.windows.push(split.samples.len());
            split.samples.push(Sample {
                window: w.clone(),
                label,
                group: gi,
                weight: 1.0,
            });
        }
        split.groups.push(g);
    }
    split
}

/// Simulates the scenarios on `threads` threads and captures every
/// window. Results are merged in scenario order, so the split does not
/// depend on the thread count.
pub fn simulate_split(arena: &Arena, scenarios: &[Scenario], threads: usize) -> Split {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<Split>>> = Mutex::new(vec![None; scenarios.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= scenarios.len() {
                    break;
                }
                let sp = capture_match(arena, &scenarios[k]);
                out.lock().expect("lock")[k] = Some(sp);
            });
        }
    });
    let mut all = Split::default();
    for sp in out.into_inner().expect("lock") {
        all.extend(sp.expect("simulated"));
    }
    all
}

/// Windows of reviewer labelled players. `labels` is a labels file (see
/// `valkyr_core::learning::LabelStore`); recording paths are relative to
/// its directory. Each sample is weighted by the label confidence.
///
/// # Errors
/// A description of the first file that could not be read.
pub fn from_labels(labels: &Path) -> Result<Split, String> {
    let text =
        std::fs::read_to_string(labels).map_err(|e| format!("{}: {}", labels.display(), e))?;
    let store = LabelStore::from_json(&text).map_err(|e| format!("{}: {}", labels.display(), e))?;
    let dir = labels.parent().unwrap_or(Path::new("."));
    let mut split = Split::default();
    let mut cache: BTreeMap<String, Vec<SeqWindow>> = BTreeMap::new();
    for l in &store.labels {
        if !cache.contains_key(&l.recording) {
            let p = dir.join(&l.recording);
            let rec = Recording::from_json(
                &std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", p.display(), e))?,
            )
            .map_err(|e| format!("{}: {}", p.display(), e))?;
            let mut e = Engine::new(rec.config.clone());
            e.set_world(rec.world.clone());
            e.set_aim_model(rec.aim_model.clone());
            e.set_seq_model(None);
            e.set_seq_capture(true);
            e.ingest_all(rec.events.iter());
            cache.insert(l.recording.clone(), e.take_seq_windows());
            split.matches += 1;
        }
        let label = l.label == LabelClass::Cheat;
        let gi = split.groups.len();
        let mut g = Group {
            kind: format!("review:{}", if label { "cheat" } else { "clean" }),
            label,
            bracket: 0,
            features: BTreeMap::new(),
            windows: Vec::new(),
        };
        for w in cache[&l.recording].iter().filter(|w| w.player == l.player) {
            g.windows.push(split.samples.len());
            split.samples.push(Sample {
                window: w.clone(),
                label,
                group: gi,
                weight: l.confidence.clamp(0.0, 1.0) as f32,
            });
        }
        split.groups.push(g);
    }
    Ok(split)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_roles_have_four_aim_cheats() {
        for m in 0..4 {
            let r = aim_roles(m);
            assert_eq!(r.len(), 10);
            let cheats: Vec<Cheat> = r.iter().filter_map(|x| x.cheat()).collect();
            assert_eq!(cheats.len(), 4);
            assert!(cheats.iter().all(|c| c.is_aim()));
            for c in AIM_CHEATS {
                assert!(cheats.contains(&c));
            }
        }
    }

    #[test]
    fn reviewed_recordings_become_samples() {
        let arena = Arena::new();
        let sc = Scenario::new(5, aim_roles(0), 20.0);
        let data = simulate(&arena, &sc);
        let mut engine = EngineSetup::new(valkyr_core::aim::default_model()).engine(&arena);
        engine.start_recording();
        run_match(&mut engine, &data, None);
        let rec = engine.take_recording().expect("recording");
        let dir = std::env::temp_dir().join(format!("valkyr-train-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.json"), rec.to_json()).unwrap();
        std::fs::write(
            dir.join("labels.json"),
            r#"[{"recording":"m.json","player":2,"label":"cheat","confidence":0.9},
                {"recording":"m.json","player":1,"label":"clean"}]"#,
        )
        .unwrap();
        let split = from_labels(&dir.join("labels.json")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(split.groups.len(), 2);
        assert_eq!(split.matches, 1);
        assert!(!split.samples.is_empty());
        let pos: Vec<&Sample> = split.samples.iter().filter(|s| s.label).collect();
        assert!(pos.iter().all(|s| (s.weight - 0.9).abs() < 1e-6));
        assert!(split.samples.iter().all(|s| s.window.player <= 2));
    }
}
