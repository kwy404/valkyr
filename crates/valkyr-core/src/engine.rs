//! The engine: routes events to the detectors, keeps per player state and
//! turns flags into verdicts through the trust ledger.

use crate::account::{AccountLinker, AltDetector, SmurfConfig, SmurfDetector};
use crate::aim::{self, AimState, Target};
use crate::combat::{self, CombatState, PositionHistory};
use crate::config::Config;
use crate::economy::{self, EconomyState, ItemLedger};
use crate::event::{Event, Frame, PlayerId, World};
use crate::flag::{Category, Evidence, Flag, Verdict};
use crate::info::{self, EnemyView, InfoState};
use crate::math::Vec3;
use crate::model::LogisticModel;
use crate::movement::{self, MovementState};
use crate::network::{self, NetworkState, SeqStatus};
use crate::replay::Recording;
use crate::stats::{bracket_of, AccountHistory, PopulationStats};
use crate::trust::{EvidenceBundle, TrustLedger, TrustReport};
use crate::visibility;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A rule supplied by the game, run on every event after the built in ones.
pub trait CustomRule: Send {
    /// Inspects an event and pushes flags (use `Category::Custom`).
    fn check(&mut self, event: &Event, out: &mut Vec<Flag>);
}

/// Per player detector state.
#[derive(Clone, Debug, Default)]
pub struct PlayerState {
    /// Team id; players on the same non zero team are allies.
    pub team: u32,
    /// Skill rating, if the game shared one.
    pub rating: Option<f64>,
    /// Matches played on the account, if shared.
    pub matches_played: Option<u32>,
    movement: MovementState,
    network: NetworkState,
    combat: CombatState,
    aim: AimState,
    info: InfoState,
    economy: EconomyState,
    last_frame: Option<Frame>,
    velocity: Vec3,
    cooldowns: BTreeMap<String, u64>,
    /// Latency reported with the player's latest shot, in ms.
    latency_ms: Option<u64>,
    state: crate::state::StateTracker,
    seq: crate::seq::SeqState,
}

impl PlayerState {
    /// Aim and information features collected so far this match.
    pub fn features(&self) -> BTreeMap<String, f64> {
        let mut f = self.aim.features();
        f.extend(self.info.features());
        f
    }
}

/// Per player summary produced at the end of a match.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchReport {
    /// Player.
    pub player: PlayerId,
    /// Population bracket used.
    pub bracket: u32,
    /// Features measured this match.
    pub features: BTreeMap<String, f64>,
    /// z scores against the bracket (empty until the bracket has data).
    pub zscores: BTreeMap<String, f64>,
    /// Aim model probability with the features available.
    pub aim_probability: f64,
    /// Standing after the match.
    pub trust: TrustReport,
    /// Sequence model windows and aggregate of the match.
    #[serde(default)]
    pub seq: crate::seq::SeqSummary,
}

/// Which direction of a feature looks suspicious: +1 high, -1 low.
pub fn suspicious_direction(feature: &str) -> f64 {
    match feature {
        "snap_rate" | "headshot_ratio" | "accuracy" | "hidden_track_ratio" | "preaim_ratio"
        | "hidden_path" | "decoy_episodes" | "offgrid_ratio" => 1.0,
        _ => -1.0,
    }
}

/// The detection engine for one match or one world.
pub struct Engine {
    config: Config,
    world: World,
    players: BTreeMap<PlayerId, PlayerState>,
    histories: BTreeMap<PlayerId, PositionHistory>,
    ledger: TrustLedger,
    decoys: BTreeMap<u64, (Vec3, Vec<PlayerId>)>,
    items: ItemLedger,
    aim_model: LogisticModel,
    population: PopulationStats,
    account_history: BTreeMap<PlayerId, AccountHistory>,
    smurf: SmurfDetector,
    alts: AltDetector,
    linker: Option<AccountLinker>,
    recording: Option<Recording>,
    rules: Vec<Box<dyn CustomRule>>,
    reports: Vec<MatchReport>,
    seq: crate::seq::EngineSeq,
    evasion: Option<crate::evasion::EvasionChecker>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("players", &self.players.len())
            .finish_non_exhaustive()
    }
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new(Config::default())
    }
}

impl Engine {
    /// New engine with the bundled aim model.
    pub fn new(config: Config) -> Self {
        let population = PopulationStats::new(config.population.min_samples);
        let alts = AltDetector::new(config.accounts.alt_min_matches);
        Engine {
            ledger: TrustLedger::new(crate::state::with_default_llr(config.trust.clone())),
            config,
            world: World::default(),
            players: BTreeMap::new(),
            histories: BTreeMap::new(),
            decoys: BTreeMap::new(),
            items: ItemLedger::default(),
            aim_model: aim::default_model(),
            population,
            account_history: BTreeMap::new(),
            smurf: SmurfDetector::new(SmurfConfig::default()),
            alts,
            linker: None,
            recording: None,
            rules: Vec::new(),
            reports: Vec::new(),
            seq: crate::seq::EngineSeq::new(),
            evasion: None,
        }
    }

    /// Configuration in use.
    pub fn config(&self) -> &Config {
        &self.config
    }
    /// Declared level geometry.
    pub fn world(&self) -> &World {
        &self.world
    }
    /// Replaces the level geometry (colliders, occluders, floor).
    pub fn set_world(&mut self, world: World) {
        if let Some(r) = self.recording.as_mut() {
            r.world = world.clone();
        }
        self.world = world;
    }
    /// Replaces the aim model (for example one trained on your own data).
    pub fn set_aim_model(&mut self, model: LogisticModel) {
        self.aim_model = model;
    }
    /// The aim model in use.
    pub fn aim_model(&self) -> &LogisticModel {
        &self.aim_model
    }
    /// Replaces the sequence aim model; `None` turns window scoring and
    /// the `aim.seq` rule off (window capture still works).
    pub fn set_seq_model(&mut self, model: Option<crate::seq::SeqModel>) {
        if let Some(r) = self.recording.as_mut() {
            r.seq_model = model.clone();
        }
        self.seq.model = model;
    }
    /// Turns the ban evasion check (rule `account.evasion`) on with the
    /// given settings, keeping registered profiles, or off with `None`
    /// (dropping them). Off by default; see [`crate::evasion`] for what is
    /// compared and the privacy notes.
    pub fn set_evasion(&mut self, config: Option<crate::evasion::EvasionConfig>) {
        match (config, self.evasion.as_mut()) {
            (None, _) => self.evasion = None,
            (Some(c), Some(e)) => e.config = c,
            (Some(c), None) => self.evasion = Some(crate::evasion::EvasionChecker::new(c)),
        }
    }
    /// The ban evasion checker, when turned on.
    pub fn evasion(&self) -> Option<&crate::evasion::EvasionChecker> {
        self.evasion.as_ref()
    }
    /// Registers a banned profile for the evasion check (for example one
    /// exported from another server). Returns false when the check is off.
    pub fn register_banned_profile(&mut self, profile: crate::evasion::BannedProfile) -> bool {
        match self.evasion.as_mut() {
            Some(e) => {
                e.register(profile);
                true
            }
            None => false,
        }
    }
    /// Registers the gameplay profile this engine has built for `account`
    /// as banned and returns it (to store or share). `None` when the check
    /// is off or the account has no history yet.
    pub fn register_banned_account(
        &mut self,
        account: PlayerId,
        note: &str,
    ) -> Option<crate::evasion::BannedProfile> {
        let hist = self.account_history.get(&account)?;
        let e = self.evasion.as_mut()?;
        let p = crate::evasion::BannedProfile {
            account,
            matches: hist.matches,
            features: hist.snapshot(),
            note: note.to_string(),
        };
        e.register(p.clone());
        Some(p)
    }
    /// The sequence aim model in use.
    pub fn seq_model(&self) -> Option<&crate::seq::SeqModel> {
        self.seq.model.as_ref()
    }
    /// Starts or stops keeping every finished input window (for training
    /// and offline analysis). Stopping drops the kept windows.
    pub fn set_seq_capture(&mut self, on: bool) {
        self.seq.capture = on.then(Vec::new);
    }
    /// Takes the windows kept since the last call.
    pub fn take_seq_windows(&mut self) -> Vec<crate::seq::SeqWindow> {
        self.seq
            .capture
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }
    /// Calibrated window scores of a player in the current match.
    pub fn seq_scores(&self, player: PlayerId) -> &[crate::seq::WindowScore] {
        self.players.get(&player).map_or(&[], |st| st.seq.scores())
    }
    /// Population baselines (persist them between matches with serde).
    pub fn population(&self) -> &PopulationStats {
        &self.population
    }
    /// Replaces the population baselines.
    pub fn set_population(&mut self, p: PopulationStats) {
        self.population = p;
    }
    /// Trust ledger.
    pub fn ledger(&self) -> &TrustLedger {
        &self.ledger
    }
    /// Mutable trust ledger (appeals, manual clears).
    pub fn ledger_mut(&mut self) -> &mut TrustLedger {
        &mut self.ledger
    }
    /// State of one player, if known.
    pub fn player(&self, id: PlayerId) -> Option<&PlayerState> {
        self.players.get(&id)
    }
    /// Ids of all known players.
    pub fn player_ids(&self) -> Vec<PlayerId> {
        self.players.keys().copied().collect()
    }
    /// Adds a game specific rule.
    pub fn add_rule(&mut self, rule: Box<dyn CustomRule>) {
        self.rules.push(rule);
    }
    /// Turns on salted account linking. The salt must be a secret of the
    /// deployment; raw tokens are never stored.
    pub fn enable_account_linking(&mut self, salt: [u8; 32]) {
        self.linker = Some(AccountLinker::new(salt));
    }
    /// Adds a device or payment token hash supplied by the game.
    pub fn link_token(&mut self, account: PlayerId, kind: &str, token: &str) {
        if let Some(l) = self.linker.as_mut() {
            l.add_token(account, kind, token);
        }
    }
    /// Starts recording every ingested event for deterministic replay.
    pub fn start_recording(&mut self) {
        self.recording = Some(Recording::new(
            self.config.clone(),
            self.world.clone(),
            self.aim_model.clone(),
        ));
        if let Some(r) = self.recording.as_mut() {
            r.seq_model = self.seq.model.clone();
        }
    }
    /// Stops recording and returns what was recorded.
    pub fn take_recording(&mut self) -> Option<Recording> {
        self.recording.take()
    }
    /// Reports produced by the last `MatchEnd` event.
    pub fn match_reports(&self) -> &[MatchReport] {
        &self.reports
    }
    /// Current standing of a player.
    pub fn trust(&self, player: PlayerId, now_ms: u64) -> TrustReport {
        self.ledger.report(player, now_ms)
    }
    /// Evidence bundle for review or appeal.
    pub fn evidence(
        &self,
        player: PlayerId,
        now_ms: u64,
        replay_ref: Option<String>,
    ) -> EvidenceBundle {
        self.ledger.bundle(player, now_ms, replay_ref)
    }

    /// Runs the detectors on one event and returns the raw flags, without
    /// touching the trust ledger.
    pub fn detect(&mut self, ev: &Event) -> Vec<Flag> {
        if let Some(r) = self.recording.as_mut() {
            r.events.push(ev.clone());
        }
        let mut out = Vec::new();
        match ev {
            Event::Frame(f) => self.on_frame(f, &mut out),
            Event::Shot(s) => {
                let weapon = self.config.combat.weapon(s.weapon).cloned();
                if self.decoys.contains_key(&s.target.unwrap_or(u64::MAX)) {
                    out.push(Flag::new(
                        "info.decoy",
                        Category::Information,
                        s.player,
                        s.server_time_ms,
                        1.0,
                        "claimed a hit on a decoy that honest clients never render".into(),
                        vec![Evidence::info(
                            "decoy_id",
                            s.target.unwrap_or(0) as f64,
                            "id",
                        )],
                    ));
                }
                let st = self.players.entry(s.player).or_default();
                st.latency_ms = Some(s.latency_ms as u64);
                let semi = weapon.as_ref().is_some_and(|w| !w.automatic);
                network::check_shot(&self.config.network, &mut st.network, s, semi, &mut out);
                let chk = combat::check_shot(
                    &self.config.combat,
                    &self.world,
                    &mut st.combat,
                    s,
                    st.last_frame.as_ref(),
                    &self.histories,
                    &mut out,
                );
                aim::on_shot(
                    &self.config.aim,
                    &mut st.aim,
                    s,
                    chk.hit_valid,
                    &self.aim_model,
                    &mut out,
                );
                crate::seq::on_shot(&self.config.aim.seq, &mut st.seq, s, chk.hit_valid);
            }
            Event::Ability(a) => {
                let st = self.players.entry(a.player).or_default();
                combat::check_ability(&self.config.combat, &mut st.combat, a, &mut out);
            }
            Event::Economy(e) => {
                let st = self.players.entry(e.player).or_default();
                economy::check_change(&self.config.economy, &mut st.economy, e, &mut out);
            }
            Event::Item(i) => economy::check_item(&mut self.items, i, &mut out),
            Event::Sound(snd) => {
                for (id, st) in self.players.iter_mut() {
                    if *id == snd.player {
                        continue;
                    }
                    if let Some(f) = st.last_frame.as_ref() {
                        if f.position.distance(snd.position) <= snd.radius {
                            st.info
                                .heard_at(snd.player, snd.server_time_ms, snd.position);
                        }
                    }
                }
            }
            Event::Spawn(sp) => {
                let st = self.players.entry(sp.player).or_default();
                st.team = sp.team;
                st.movement.reset(sp.position, sp.server_time_ms);
                st.aim.reset_view();
                st.seq.reset_view();
                st.velocity = Vec3::ZERO;
                if let Some(f) = st.last_frame.as_mut() {
                    f.position = sp.position;
                    f.server_time_ms = sp.server_time_ms;
                }
                let h = self.histories.entry(sp.player).or_default();
                h.clear();
                h.push(sp.server_time_ms, sp.position, 2000);
            }
            Event::Profile(pr) => {
                let st = self.players.entry(pr.player).or_default();
                if pr.rating.is_some() {
                    st.rating = pr.rating;
                }
                if pr.matches_played.is_some() {
                    st.matches_played = pr.matches_played;
                }
                if pr.mouse_step_deg.is_some() {
                    st.aim.set_mouse_step(pr.mouse_step_deg);
                    st.seq.set_mouse_step(pr.mouse_step_deg);
                }
            }
            Event::Decoy(d) => match d.position {
                Some(p) => {
                    self.decoys.insert(d.id, (p, d.shown_to.clone()));
                }
                None => {
                    self.decoys.remove(&d.id);
                }
            },
            Event::Client(c) => {
                for pr in &c.problems {
                    out.push(Flag::new(
                        "client.problem",
                        Category::Client,
                        c.player,
                        c.server_time_ms,
                        0.6,
                        format!("heartbeat problem: {}", pr),
                        vec![],
                    ));
                }
                if !c.signals.is_empty() {
                    out.push(Flag::new(
                        "client.signal",
                        Category::Client,
                        c.player,
                        c.server_time_ms,
                        0.3,
                        format!("client reported: {}", c.signals.join(", ")),
                        vec![Evidence::info("signals", c.signals.len() as f64, "count")],
                    ));
                }
            }
            Event::State(r) => {
                let st = self.players.entry(r.player).or_default();
                crate::state::check(&self.config.state, &mut st.state, r, &mut out);
            }
            Event::MatchEnd(m) => self.on_match_end(m.server_time_ms, &mut out),
        }
        for r in self.rules.iter_mut() {
            r.check(ev, &mut out);
        }
        self.apply_cooldowns(out)
    }

    fn apply_cooldowns(&mut self, flags: Vec<Flag>) -> Vec<Flag> {
        let cd = self.config.flag_cooldown_ms;
        let mut kept = Vec::with_capacity(flags.len());
        for f in flags {
            let st = self.players.entry(f.player).or_default();
            let last = st.cooldowns.get(&f.rule).copied();
            if last.is_some_and(|l| f.server_time_ms < l.saturating_add(cd)) {
                continue;
            }
            st.cooldowns.insert(f.rule.clone(), f.server_time_ms);
            kept.push(f);
        }
        kept
    }

    /// Runs the detectors and the trust policy on one event. Returns one
    /// verdict per player that got flags.
    pub fn ingest(&mut self, ev: &Event) -> Vec<Verdict> {
        let flags = self.detect(ev);
        self.judge(ev.server_time_ms(), flags)
    }

    /// Ingests many events in order.
    pub fn ingest_all<'a>(&mut self, events: impl IntoIterator<Item = &'a Event>) -> Vec<Verdict> {
        let mut v = Vec::new();
        for e in events {
            v.extend(self.ingest(e));
        }
        v
    }

    /// Feeds flags (from `detect` or elsewhere) into the trust ledger.
    pub fn judge(&mut self, now: u64, flags: Vec<Flag>) -> Vec<Verdict> {
        let mut by: BTreeMap<PlayerId, Vec<Flag>> = BTreeMap::new();
        for f in flags {
            by.entry(f.player).or_default().push(f);
        }
        by.into_iter()
            .map(|(p, fl)| self.ledger.record(p, now, fl))
            .collect()
    }

    fn on_frame(&mut self, f: &Frame, out: &mut Vec<Flag>) {
        let cfg = &self.config;
        let eye_h = cfg.combat.eye_height;
        // What this player's client could see: the other players as they
        // were one round trip plus the interpolation delay ago, the same
        // rewind the hit validation uses. Without it, aim and information
        // analysis would compare the view with positions the client had not
        // received yet.
        let rewind = self
            .players
            .get(&f.player)
            .and_then(|st| st.latency_ms)
            .unwrap_or(0)
            .min(cfg.combat.max_rewind_ms)
            + cfg.combat.interp_delay_ms;
        let view_t = f.server_time_ms.saturating_sub(rewind);
        // Snapshot the other players before borrowing this one mutably.
        let others: Vec<(PlayerId, u32, Vec3)> = self
            .players
            .iter()
            .filter(|(id, _)| **id != f.player)
            .filter_map(|(id, st)| {
                let lf = st.last_frame.as_ref()?;
                let pos = self
                    .histories
                    .get(id)
                    .and_then(|h| h.at(view_t))
                    .unwrap_or(lf.position);
                Some((*id, st.team, pos))
            })
            .collect();
        let st = self.players.entry(f.player).or_default();
        if network::check_frame(&cfg.network, &mut st.network, f, out) == SeqStatus::Replayed {
            return;
        }
        movement::check(&cfg.movement, &self.world, &mut st.movement, f, out);
        if let Some(prev) = st.last_frame.as_ref() {
            let dt = f.server_time_ms.saturating_sub(prev.server_time_ms);
            if dt > 0 {
                let v = f.position.sub(prev.position).scale(1000.0 / dt as f64);
                st.velocity = st.velocity.lerp(v, 0.5);
            }
        }
        st.last_frame = Some(f.clone());
        self.histories
            .entry(f.player)
            .or_default()
            .push(f.server_time_ms, f.position, 2000);

        let eye = f.position.add(Vec3::new(0.0, eye_h, 0.0));
        let half_h = cfg.combat.hitbox_height * 0.5;
        let team = st.team;
        let mut targets = Vec::new();
        let mut enemies = Vec::new();
        for (id, oteam, pos) in others {
            if team != 0 && team == oteam {
                continue;
            }
            let center = pos.add(Vec3::new(0.0, half_h, 0.0));
            let dist = eye.distance(center);
            if dist > 150.0 {
                continue;
            }
            let los = visibility::sees(&self.world, &cfg.visibility, eye, pos);
            let radius = (cfg.combat.hitbox_half_width / dist.max(0.5))
                .atan()
                .to_degrees();
            targets.push(Target {
                id,
                center,
                los,
                radius_deg: radius,
            });
            enemies.push(EnemyView { id, center, los });
        }
        let decoys: Vec<(u64, Vec3)> = self
            .decoys
            .iter()
            .filter(|(_, (_, shown))| shown.is_empty() || shown.contains(&f.player))
            .map(|(id, (p, _))| (*id, p.add(Vec3::new(0.0, half_h, 0.0))))
            .collect();
        aim::on_frame(&cfg.aim, &mut st.aim, f, eye, &targets);
        crate::seq::engine_frame(&mut self.seq, &cfg.aim, &mut st.seq, f, eye, &targets, out);
        info::on_frame(
            &cfg.info,
            &mut st.info,
            f.player,
            f.server_time_ms,
            eye,
            f.yaw,
            f.pitch,
            st.velocity,
            &enemies,
            &decoys,
            out,
        );
    }

    fn on_match_end(&mut self, now: u64, out: &mut Vec<Flag>) {
        let pc = self.config.population.clone();
        let ac = self.config.accounts.clone();
        let mut reports = Vec::new();
        let ids: Vec<PlayerId> = self.players.keys().copied().collect();
        for id in &ids {
            let st = &self.players[id];
            let features = st.features();
            let bracket = bracket_of(st.rating.unwrap_or(0.0), pc.bracket_width);
            let zscores = if pc.enabled {
                self.population.zscores(bracket, &features)
            } else {
                BTreeMap::new()
            };
            let pred = self.aim_model.predict_named(&features);
            // Bracket outliers: the three most suspicious z scores.
            let mut sus: Vec<(String, f64)> = zscores
                .iter()
                .map(|(k, z)| (k.clone(), z * suspicious_direction(k)))
                .collect();
            sus.sort_by(|a, b| b.1.total_cmp(&a.1));
            if sus.len() >= 3 {
                let top = &sus[..3];
                let mean = top.iter().map(|x| x.1).sum::<f64>() / 3.0;
                if mean >= pc.outlier_z {
                    let cat = if top[0].0.starts_with("hidden")
                        || top[0].0.starts_with("preaim")
                        || top[0].0 == "vis_corr"
                    {
                        Category::Information
                    } else {
                        Category::Aim
                    };
                    let mut ev = vec![Evidence::new("mean_top_z", mean, pc.outlier_z, "z")];
                    for (k, z) in top {
                        ev.push(Evidence::info(&format!("{} z", k), *z, "z"));
                        ev.push(Evidence::info(
                            k,
                            features.get(k).copied().unwrap_or(f64::NAN),
                            "feature",
                        ));
                    }
                    out.push(Flag::new(
                        "stats.outlier",
                        cat,
                        *id,
                        now,
                        (mean / (pc.outlier_z * 2.0)).clamp(0.4, 1.0),
                        format!(
                            "far outside skill bracket {} on {}, {}, {} (mean z {:.1})",
                            bracket, top[0].0, top[1].0, top[2].0, mean
                        ),
                        ev,
                    ));
                }
            }
            // Account level, opt in.
            if ac.smurf {
                if let (Some(m), Some(r)) = (st.matches_played, st.rating) {
                    let perf = zscores.get("accuracy").copied().unwrap_or(0.0);
                    if let Some(sig) = self.smurf.observe(*id, m, r, perf) {
                        out.push(Flag::new(
                            "account.smurf",
                            Category::Account,
                            *id,
                            now,
                            sig.score,
                            sig.explanation.clone(),
                            vec![Evidence::info("mean_z", sig.mean_z, "z")],
                        ));
                    }
                }
            }
            let hist = self
                .account_history
                .entry(*id)
                .or_insert_with(|| AccountHistory::new(0.3));
            hist.update(&features);
            if let Some(e) = self.evasion.as_mut() {
                let snap = hist.snapshot();
                e.observe(*id, hist.matches, &snap);
                let hits = e.check(*id, hist.matches, &snap);
                if let Some(f) = e.flag(*id, now, &hits) {
                    out.push(f);
                }
            }
            if ac.alts {
                self.alts.update(*id, hist.matches, &hist.snapshot());
                let sim = self.alts.similar(*id, ac.alt_similarity);
                if !sim.is_empty() {
                    out.push(Flag::new(
                        "account.alt",
                        Category::Account,
                        *id,
                        now,
                        0.3,
                        format!(
                            "behavior matches account(s) {:?}",
                            sim.iter().map(|(a, _)| *a).collect::<Vec<_>>()
                        ),
                        vec![Evidence::info("best_similarity", sim[0].1, "cosine")],
                    ));
                }
            }
            if let Some(l) = self.linker.as_ref() {
                for link in l.linked(*id) {
                    let other = self.ledger.report(link.other, now);
                    if other.action >= crate::flag::Action::Restrict {
                        out.push(Flag::new(
                            "account.linked",
                            Category::Account,
                            *id,
                            now,
                            0.5,
                            format!(
                                "shares {:?} with restricted account {}",
                                link.shared_kinds, link.other
                            ),
                            vec![],
                        ));
                    }
                }
            }
            reports.push(MatchReport {
                player: *id,
                bracket,
                features: features.clone(),
                zscores,
                aim_probability: pred.probability,
                trust: self.ledger.report(*id, now),
                seq: crate::seq::summary(
                    &self.config.aim.seq,
                    &self.players[id].seq,
                    self.seq.model.as_ref(),
                ),
            });
        }
        // Learn baselines only from players that look clean.
        if pc.enabled {
            for r in &reports {
                let flagged = out.iter().any(|f| f.player == r.player);
                if !flagged && r.trust.probability <= pc.max_probability_to_learn {
                    self.population.observe_all(r.bracket, &r.features);
                }
            }
        }
        self.reports = reports;
        // Fresh detector state for the next match; trust and history stay.
        for st in self.players.values_mut() {
            let keep = (
                st.team,
                st.rating,
                st.matches_played,
                std::mem::take(&mut st.cooldowns),
                st.latency_ms,
            );
            *st = PlayerState {
                team: keep.0,
                rating: keep.1,
                matches_played: keep.2,
                cooldowns: keep.3,
                latency_ms: keep.4,
                ..PlayerState::default()
            };
        }
        self.histories.clear();
        self.decoys.clear();
    }
}
