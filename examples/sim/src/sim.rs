//! Match simulation. Players move with simple shooter physics on the arena,
//! aim with a human motor model (or a cheat), shoot, make sounds, and send
//! their inputs through a modeled network. The simulated game server turns
//! everything into valkyr-core events in arrival order.

use crate::arena::{Arena, PLAYER_RADIUS};
use crate::profile::{Archetype, Cheat, NetProfile, Role, Skill};
use crate::rng::{mix, Rng};
use std::collections::BTreeMap;
use valkyr_core::math::{angles_of, direction, wrap_deg};
use valkyr_core::visibility::{sees, CullConfig};
use valkyr_core::{
    Aabb, Bone, Decoy, Event, Frame, ItemAction, ItemEvent, MatchEnd, Profile, Shot, SoundEvent,
    Spawn, Vec3,
};

/// Client input rate in Hz.
pub const TICK_HZ: f64 = 32.0;
/// Milliseconds per client tick.
pub const TICK_MS: f64 = 1000.0 / TICK_HZ;
const EYE: f64 = 1.6;
const GRAVITY: f64 = 20.0;
const JUMP_HEIGHT: f64 = 1.2;
const INTERP_MS: f64 = 50.0;
const FIRE_INTERVAL_MS: f64 = 100.0;
const RESPAWN_MS: f64 = 3000.0;
const HALF_WIDTH: f64 = 0.35;
const BODY_HEIGHT: f64 = 1.85;
const FOV_HALF: f64 = 55.0;

/// Everything needed to simulate one match.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Seed of the whole match.
    pub seed: u64,
    /// One role per player; player ids are 1 + index.
    pub roles: Vec<Role>,
    /// Match length in seconds.
    pub duration_s: f64,
    /// Place decoy honeypots.
    pub decoys: bool,
    /// Optional (rating, matches played) per player, overriding defaults.
    pub accounts: Vec<Option<(f64, u32)>>,
    /// Server time of the match start (for series of matches).
    pub time_base_ms: u64,
    /// Seed used to draw player skills (stable across a series).
    pub skill_seed: Option<u64>,
    /// Cheat start time in seconds; `None` draws 5 to 20 s.
    pub cheat_start_s: Option<f64>,
    /// Record a downsampled track for the demo.
    pub track: bool,
}

impl Scenario {
    /// A plain scenario.
    pub fn new(seed: u64, roles: Vec<Role>, duration_s: f64) -> Self {
        let n = roles.len();
        Scenario {
            seed,
            roles,
            duration_s,
            decoys: true,
            accounts: vec![None; n],
            time_base_ms: 0,
            skill_seed: None,
            cheat_start_s: None,
            track: false,
        }
    }
}

/// Facts about one simulated player.
#[derive(Clone, Debug)]
pub struct PlayerMeta {
    /// Engine player id.
    pub id: u64,
    /// Role (ground truth).
    pub role: Role,
    /// Team (1 or 2).
    pub team: u32,
    /// Server time the cheat was switched on.
    pub cheat_start_ms: Option<u64>,
    /// Rating sent in the profile.
    pub rating: f64,
    /// Mean one way latency, ms.
    pub latency_ms: f64,
}

/// Output of a simulated match.
#[derive(Clone, Debug)]
pub struct MatchData {
    /// Players.
    pub players: Vec<PlayerMeta>,
    /// Events in server order.
    pub events: Vec<Event>,
    /// Per player samples `[t_s, x, z, yaw]` every third tick (about 10.7 Hz),
    /// only when requested; dead players are omitted.
    pub track: Vec<Vec<[f64; 4]>>,
    /// Server time of the match end event.
    pub end_ms: u64,
}

#[derive(Clone, Debug)]
struct Packet {
    uid: u64,
    send: f64,
    frame: bool,
    ev: Event,
}

#[derive(Clone, Debug)]
struct Sub {
    start: f64,
    dur: f64,
    dy: f64,
    dp: f64,
}

#[derive(Clone, Copy, Debug)]
enum LookKind {
    Point(Vec3),
    Heading,
    Follow(usize),
    Decoy(u64),
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    React(f64),
    Move { check: f64, n: u32 },
    Track { since: f64 },
}

#[derive(Clone, Debug)]
struct Engage {
    j: usize,
    phase: Phase,
    last_vis: f64,
    aim_h: f64,
    flick: bool,
    trig_delay: f64,
    bot: bool,
    smooth: f64,
    offset: (f64, f64),
    prev_ang: Option<(f64, f64)>,
    stop_to_shoot: bool,
    on_since: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct Mem {
    pos: Vec3,
    t: f64,
}

#[derive(Clone, Debug)]
struct Player {
    id: u64,
    role: Role,
    cheat: Option<Cheat>,
    team: u32,
    skill: Skill,
    net: NetProfile,
    rng: Rng,
    cheat_start: f64,
    alive: bool,
    health: f64,
    respawn_at: f64,
    pos: Vec3,
    vel: Vec3,
    vy: f64,
    on_ground: bool,
    yaw: f64,
    pitch: f64,
    yaw_f: f64,
    pitch_f: f64,
    subs: Vec<Sub>,
    last_aim_t: f64,
    tremor: (f64, f64),
    look: LookKind,
    look_gain: f64,
    next_glance: f64,
    engage: Option<Engage>,
    mem: Vec<Option<Mem>>,
    path: Vec<Vec3>,
    hold_until: f64,
    next_goal_refresh: f64,
    strafe: f64,
    strafe_until: f64,
    trigger: bool,
    shots_left: u32,
    burst_index: u32,
    next_fire: f64,
    refire_at: f64,
    scroll_left: u32,
    scroll_at: f64,
    fly_until: f64,
    next_fly: f64,
    fly_spoof: bool,
    next_teleport: f64,
    next_replay: f64,
    next_dupe: f64,
    fake_lag_cd: f64,
    speed_scale: f64,
    speed_acc: f64,
    fire_interval: f64,
    seq: u64,
    game_time: f64,
    clock_offset: f64,
    foot_acc: f64,
    packets: Vec<Packet>,
    holds: Vec<(f64, f64)>,
    spikes: Vec<(f64, f64)>,
    latency_report: u32,
    dead: Vec<(u64, f64)>,
    rating: f64,
    matches_played: u32,
}

#[derive(Clone, Debug)]
struct DecoyLive {
    id: u64,
    pos: Vec3,
    owner: usize,
    until: f64,
}

struct Sim<'a> {
    arena: &'a Arena,
    cull: CullConfig,
    rng: Rng,
    players: Vec<Option<Player>>,
    hist: Vec<Vec<(Vec3, bool)>>,
    uplink: Vec<f64>,
    sounds: Vec<(usize, Vec3, f64)>,
    new_sounds: Vec<(usize, Vec3, f64)>,
    server: Vec<(f64, u8, Event)>,
    decoys: Vec<DecoyLive>,
    next_decoy: Vec<f64>,
    next_decoy_id: u64,
    hits: Vec<(usize, f64, u64)>,
    next_uid: u64,
    owners: BTreeMap<u64, u64>,
    next_item: u64,
    next_honest_item: f64,
    duration_ms: f64,
    base: f64,
    track: Vec<Vec<[f64; 4]>>,
    want_track: bool,
    tick: usize,
}

/// Minimum jerk position profile on [0, 1].
fn min_jerk(tau: f64) -> f64 {
    let t = tau.clamp(0.0, 1.0);
    t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}

fn bearing(from: Vec3, to: Vec3) -> f64 {
    (to.x - from.x).atan2(to.z - from.z).to_degrees()
}

fn hitbox(feet: Vec3) -> Aabb {
    Aabb::new(
        feet.add(Vec3::new(-HALF_WIDTH, 0.0, -HALF_WIDTH)),
        feet.add(Vec3::new(HALF_WIDTH, BODY_HEIGHT, HALF_WIDTH)),
    )
}

/// Angular width (deg) of a body at distance `d`.
fn width_deg(d: f64) -> f64 {
    2.0 * (HALF_WIDTH / d.max(0.5)).atan().to_degrees()
}

impl Player {
    fn eye(&self) -> Vec3 {
        self.pos.add(Vec3::new(0.0, EYE, 0.0))
    }
    fn cheat_on(&self, t: f64, c: Cheat) -> bool {
        self.cheat == Some(c) && t >= self.cheat_start
    }
    fn level(&self) -> usize {
        self.role.archetype().level()
    }
    /// Error from the intended view to a point: (dyaw, dpitch, total).
    fn err_to(&self, p: Vec3) -> (f64, f64, f64) {
        let (ty, tp) = angles_of(p.sub(self.eye()));
        let dy = wrap_deg(ty - self.yaw_f);
        let dp = tp - self.pitch_f;
        (dy, dp, (dy * dy + dp * dp).sqrt())
    }
    fn true_err(&self, p: Vec3) -> f64 {
        let (ty, tp) = angles_of(p.sub(self.eye()));
        let dy = wrap_deg(ty - self.yaw);
        let dp = tp - self.pitch;
        (dy * dy + dp * dp).sqrt()
    }
    fn add_sub(&mut self, t: f64, dur: f64, dy: f64, dp: f64) {
        self.subs.push(Sub {
            start: t,
            dur: dur.max(TICK_MS),
            dy,
            dp,
        });
    }
}

/// Simulates one match.
pub fn simulate(arena: &Arena, sc: &Scenario) -> MatchData {
    let mut rng = Rng::new(mix(sc.seed, 0xA11C_E5ED));
    let n = sc.roles.len();
    let skill_seed = sc.skill_seed.unwrap_or(sc.seed);
    let duration_ms = sc.duration_s * 1000.0;
    let mut players = Vec::with_capacity(n);
    let mut metas = Vec::with_capacity(n);
    for (i, role) in sc.roles.iter().enumerate() {
        let mut prng = Rng::new(mix(sc.seed, 1000 + i as u64));
        let mut srng = Rng::new(mix(skill_seed, 5000 + i as u64));
        let arch = role.archetype();
        let skill = Skill::draw(arch.level(), &mut srng);
        let net = if arch == Archetype::BadConnection {
            NetProfile::bad(&mut srng)
        } else {
            NetProfile::good(&mut srng)
        };
        let team = 1 + (i % 2) as u32;
        let cheat = role.cheat();
        let cheat_start = match cheat {
            Some(Cheat::Smurf) | Some(Cheat::Dupe) => {
                sc.cheat_start_s.unwrap_or(prng.range(5.0, 20.0)) * 1000.0
            }
            Some(_) => sc.cheat_start_s.unwrap_or(prng.range(5.0, 20.0)) * 1000.0,
            None => f64::INFINITY,
        };
        let (rating, matches_played) =
            sc.accounts[i].unwrap_or((skill.rating, 40 + prng.below(400) as u32));
        // Lag spikes for the whole match.
        let mut spikes = Vec::new();
        if net.spike_every_s > 0.0 {
            let mut t = prng.exp(net.spike_every_s * 1000.0);
            while t < duration_ms {
                let len = prng.range(net.spike_ms.0, net.spike_ms.1);
                spikes.push((t, t + len));
                t += len + prng.exp(net.spike_every_s * 1000.0);
            }
        }
        let latency_report = (2.0 * net.latency_ms + 2.0 * net.jitter_ms).round() as u32;
        let spawn = arena.spawns[(team - 1) as usize][(i / 2) % arena.spawns[0].len()];
        let face = if team == 1 { 90.0 } else { -90.0 };
        let speed_scale = if cheat == Some(Cheat::Speedhack) {
            prng.range(1.2, 1.5)
        } else {
            1.0
        };
        let fire_interval = if cheat == Some(Cheat::FireRate) {
            prng.range(55.0, 70.0)
        } else {
            FIRE_INTERVAL_MS
        };
        metas.push(PlayerMeta {
            id: 1 + i as u64,
            role: *role,
            team,
            cheat_start_ms: cheat.map(|_| sc.time_base_ms + cheat_start.min(duration_ms) as u64),
            rating,
            latency_ms: net.latency_ms,
        });
        let p = Player {
            id: 1 + i as u64,
            role: *role,
            cheat,
            team,
            net,
            rng: prng.fork(77),
            cheat_start,
            alive: true,
            health: 100.0,
            respawn_at: 0.0,
            pos: spawn,
            vel: Vec3::ZERO,
            vy: 0.0,
            on_ground: true,
            yaw: face,
            pitch: 0.0,
            yaw_f: face,
            pitch_f: 0.0,
            subs: Vec::new(),
            last_aim_t: 0.0,
            tremor: (0.0, 0.0),
            look: LookKind::Heading,
            look_gain: 0.08,
            next_glance: prng.range(0.0, 800.0),
            engage: None,
            mem: vec![None; n],
            path: Vec::new(),
            hold_until: prng.range(0.0, 1500.0),
            next_goal_refresh: 0.0,
            strafe: 1.0,
            strafe_until: 0.0,
            trigger: false,
            shots_left: 0,
            burst_index: 0,
            next_fire: 0.0,
            refire_at: 0.0,
            scroll_left: 0,
            scroll_at: 0.0,
            fly_until: 0.0,
            next_fly: cheat_start + prng.range(500.0, 4000.0),
            fly_spoof: prng.chance(0.5),
            next_teleport: cheat_start + prng.range(500.0, 6000.0),
            next_replay: cheat_start + prng.range(500.0, 4000.0),
            next_dupe: cheat_start + prng.range(500.0, 8000.0),
            fake_lag_cd: 0.0,
            speed_scale,
            speed_acc: 0.0,
            fire_interval,
            seq: 1 + prng.below(1000),
            game_time: 0.0,
            clock_offset: 1_000_000.0 + prng.range(0.0, 5_000_000.0),
            foot_acc: 0.0,
            packets: Vec::new(),
            holds: Vec::new(),
            spikes,
            latency_report,
            dead: Vec::new(),
            rating,
            matches_played,
            skill,
        };
        players.push(Some(p));
    }
    let mut sim = Sim {
        arena,
        cull: CullConfig::default(),
        rng: rng.fork(1),
        players,
        hist: vec![Vec::new(); n],
        uplink: Vec::new(),
        sounds: Vec::new(),
        new_sounds: Vec::new(),
        server: Vec::new(),
        decoys: Vec::new(),
        next_decoy: (0..n).map(|_| rng.range(3000.0, 9000.0)).collect(),
        next_decoy_id: 1_000_000 + sc.seed % 1000 * 1000,
        hits: Vec::new(),
        next_uid: 1,
        owners: BTreeMap::new(),
        next_item: 1 + (sc.seed % 1_000_000) * 1000,
        next_honest_item: rng.range(5000.0, 20000.0),
        duration_ms,
        base: sc.time_base_ms as f64,
        track: vec![Vec::new(); n],
        want_track: sc.track,
        tick: 0,
    };
    sim.uplink = sim
        .players
        .iter()
        .map(|p| {
            p.as_ref()
                .map_or(0.0, |p| p.net.latency_ms + p.net.jitter_ms)
        })
        .collect();
    sim.start_events();
    let ticks = (duration_ms / TICK_MS) as usize;
    for k in 0..ticks {
        sim.tick = k;
        let t = k as f64 * TICK_MS;
        sim.server_tick(t, sc.decoys);
        for i in 0..n {
            let Some(mut p) = sim.players[i].take() else {
                continue;
            };
            if p.alive {
                let steps = if p.speed_scale > 1.0 && t >= p.cheat_start {
                    p.speed_acc += p.speed_scale;
                    let s = p.speed_acc.floor();
                    p.speed_acc -= s;
                    s as usize
                } else {
                    1
                };
                for s in 0..steps {
                    let ts = t + s as f64 * TICK_MS / steps as f64;
                    sim.step_player(&mut p, i, ts);
                }
            }
            sim.players[i] = Some(p);
        }
        sim.apply_hits(t);
        for i in 0..n {
            let p = sim.players[i].as_ref().expect("player");
            sim.hist[i].push((p.pos, p.alive));
            if sim.want_track && k % 3 == 0 && p.alive {
                sim.track[i].push([
                    (t / 10.0).round() / 100.0,
                    (p.pos.x * 100.0).round() / 100.0,
                    (p.pos.z * 100.0).round() / 100.0,
                    (wrap_deg(p.yaw) * 10.0).round() / 10.0,
                ]);
            }
        }
        sim.sounds = std::mem::take(&mut sim.new_sounds);
    }
    let (events, end_ms) = sim.deliver();
    MatchData {
        players: metas,
        events,
        track: sim.track,
        end_ms,
    }
}

impl<'a> Sim<'a> {
    fn ev_time(&self, t: f64) -> f64 {
        self.base + t
    }

    fn start_events(&mut self) {
        let n = self.players.len();
        for i in 0..n {
            let p = self.players[i].as_ref().expect("player");
            let (id, team, pos, step, rating, mp) = (
                p.id,
                p.team,
                p.pos,
                p.skill.mouse_step,
                p.rating,
                p.matches_played,
            );
            self.server.push((
                self.base,
                0,
                Event::Profile(Profile {
                    player: id,
                    server_time_ms: 0,
                    rating: Some(rating),
                    mouse_step_deg: Some(step),
                    matches_played: Some(mp),
                }),
            ));
            self.server.push((
                self.base,
                1,
                Event::Spawn(Spawn {
                    player: id,
                    server_time_ms: 0,
                    position: pos,
                    team,
                }),
            ));
            let item = self.next_item;
            self.next_item += 1;
            self.owners.insert(item, id);
            self.server.push((
                self.base + 1.0,
                4,
                Event::Item(ItemEvent {
                    server_time_ms: 0,
                    item,
                    action: ItemAction::Create,
                    from: None,
                    to: Some(id),
                }),
            ));
        }
    }

    fn seen_pos(&self, j: usize, t: f64) -> Option<Vec3> {
        let h = &self.hist[j];
        if h.is_empty() {
            return None;
        }
        let f = (t / TICK_MS).max(0.0);
        let k0 = (f.floor() as usize).min(h.len() - 1);
        let k1 = (k0 + 1).min(h.len() - 1);
        let (a, aa) = h[k0];
        let (b, ba) = h[k1];
        if !aa || !ba {
            return None;
        }
        Some(a.lerp(b, (f - k0 as f64).clamp(0.0, 1.0)))
    }

    /// Where player `p`'s client shows enemy `j` at time `t`: the server's
    /// copy of `j` (behind by `j`'s uplink) sent down to `p` and rendered
    /// with interpolation delay.
    fn view_of(&self, p: &Player, j: usize, t: f64) -> Option<Vec3> {
        self.seen_pos(j, t - p.net.latency_ms - INTERP_MS - self.uplink[j])
    }

    fn alive(&self, j: usize) -> bool {
        self.players[j].as_ref().is_some_and(|p| p.alive)
    }

    fn team_of(&self, j: usize) -> u32 {
        self.players[j].as_ref().map_or(0, |p| p.team)
    }

    /// Server side work once per tick: decoys, items, respawns.
    fn server_tick(&mut self, t: f64, decoys: bool) {
        let n = self.players.len();
        // Respawns.
        for i in 0..n {
            let mut p = self.players[i].take().expect("player");
            if !p.alive && t >= p.respawn_at {
                let spawns = &self.arena.spawns[(p.team - 1) as usize];
                let s = spawns[self.rng.below(spawns.len() as u64) as usize];
                p.alive = true;
                p.health = 100.0;
                p.pos = s;
                p.vel = Vec3::ZERO;
                p.vy = 0.0;
                p.on_ground = true;
                p.engage = None;
                p.path.clear();
                p.subs.clear();
                p.trigger = false;
                p.hold_until = t + p.rng.range(0.0, 800.0);
                self.server.push((
                    self.ev_time(t),
                    1,
                    Event::Spawn(Spawn {
                        player: p.id,
                        server_time_ms: 0,
                        position: s,
                        team: p.team,
                    }),
                ));
            }
            self.players[i] = Some(p);
        }
        // Decoys: one at a time per player, out of sight and out of view.
        if decoys {
            let mut k = 0;
            while k < self.decoys.len() {
                if t >= self.decoys[k].until {
                    let d = self.decoys.remove(k);
                    self.server.push((
                        self.ev_time(t),
                        2,
                        Event::Decoy(Decoy {
                            server_time_ms: 0,
                            id: d.id,
                            position: None,
                            shown_to: vec![],
                        }),
                    ));
                } else {
                    k += 1;
                }
            }
            for i in 0..n {
                if t < self.next_decoy[i] || !self.alive(i) {
                    continue;
                }
                if self.decoys.iter().any(|d| d.owner == i) {
                    continue;
                }
                let (eye, yaw, id) = {
                    let p = self.players[i].as_ref().expect("player");
                    (p.eye(), p.yaw, p.id)
                };
                for _ in 0..10 {
                    let ang = self.rng.range(-180.0, 180.0);
                    let dist = self.rng.range(6.0, 20.0);
                    let raw = Vec3::new(
                        eye.x + dist * ang.to_radians().sin(),
                        0.0,
                        eye.z + dist * ang.to_radians().cos(),
                    );
                    if raw.x.abs() > 30.0 || raw.z.abs() > 30.0 {
                        continue;
                    }
                    if self.arena.blocked_at(raw, PLAYER_RADIUS) {
                        continue;
                    }
                    if wrap_deg(bearing(eye, raw) - yaw).abs() < 60.0 {
                        continue;
                    }
                    if sees(&self.arena.world, &self.cull, eye, raw) {
                        continue;
                    }
                    let did = self.next_decoy_id;
                    self.next_decoy_id += 1;
                    self.decoys.push(DecoyLive {
                        id: did,
                        pos: raw,
                        owner: i,
                        until: t + self.rng.range(4000.0, 8000.0),
                    });
                    self.server.push((
                        self.ev_time(t),
                        2,
                        Event::Decoy(Decoy {
                            server_time_ms: 0,
                            id: did,
                            position: Some(raw),
                            shown_to: vec![id],
                        }),
                    ));
                    break;
                }
                self.next_decoy[i] = t + self.rng.range(6000.0, 12000.0);
            }
        }
        // Honest item traffic: transfers between teammates.
        if t >= self.next_honest_item {
            self.next_honest_item = t + self.rng.range(8000.0, 20000.0);
            let owned: Vec<(u64, u64)> = self.owners.iter().map(|(a, b)| (*a, *b)).collect();
            if !owned.is_empty() {
                let (item, from) = owned[self.rng.below(owned.len() as u64) as usize];
                let fi = (from - 1) as usize;
                let team = self.team_of(fi);
                let mates: Vec<usize> = (0..n)
                    .filter(|j| *j != fi && self.team_of(*j) == team)
                    .collect();
                if !mates.is_empty() {
                    let to = 1 + mates[self.rng.below(mates.len() as u64) as usize] as u64;
                    self.owners.insert(item, to);
                    self.server.push((
                        self.ev_time(t),
                        4,
                        Event::Item(ItemEvent {
                            server_time_ms: 0,
                            item,
                            action: ItemAction::Transfer,
                            from: Some(from),
                            to: Some(to),
                        }),
                    ));
                }
            }
        }
    }

    fn apply_hits(&mut self, t: f64) {
        let hits = std::mem::take(&mut self.hits);
        for (v, dmg, uid) in hits {
            let mut p = self.players[v].take().expect("player");
            if p.alive {
                p.health -= dmg;
                if p.health <= 0.0 {
                    p.alive = false;
                    p.trigger = false;
                    p.engage = None;
                    p.respawn_at = t + RESPAWN_MS;
                    p.dead.push((uid, p.respawn_at));
                }
            }
            self.players[v] = Some(p);
        }
    }

    /// Enemies this player can see now: (index, seen feet position, distance).
    fn visible(&self, p: &Player, t: f64, fov_half: f64) -> Vec<(usize, Vec3, f64)> {
        let eye = p.eye();
        let mut out = Vec::new();
        for j in 0..self.players.len() {
            if j as u64 + 1 == p.id || self.team_of(j) == p.team || !self.alive(j) {
                continue;
            }
            let Some(q) = self.view_of(p, j, t) else {
                continue;
            };
            let d = eye.distance(q.add(Vec3::new(0.0, 1.0, 0.0)));
            if d > 90.0 {
                continue;
            }
            if wrap_deg(bearing(eye, q) - p.yaw).abs() > fov_half {
                continue;
            }
            if sees(&self.arena.world, &self.cull, eye, q) {
                out.push((j, q, d));
            }
        }
        out
    }

    /// All living enemies with their (delayed) positions: what a wallhack shows.
    fn all_enemies(&self, p: &Player, t: f64) -> Vec<(usize, Vec3, f64)> {
        let eye = p.eye();
        (0..self.players.len())
            .filter(|j| *j as u64 + 1 != p.id && self.team_of(*j) != p.team && self.alive(*j))
            .filter_map(|j| {
                let q = self.view_of(p, j, t)?;
                Some((j, q, eye.distance(q)))
            })
            .collect()
    }

    fn choose_goal(&mut self, p: &mut Player, t: f64) {
        let info_cheat = p.cheat_on(t, Cheat::Wallhack)
            || p.cheat_on(t, Cheat::Radar)
            || p.cheat_on(t, Cheat::EspDecoy);
        let closet = p.cheat_on(t, Cheat::ClosetWallhack);
        let mut goal = None;
        if (info_cheat && p.rng.chance(0.85)) || (closet && p.rng.chance(0.2)) {
            let all = self.all_enemies(p, t);
            if let Some((_, q, _)) = all.iter().min_by(|a, b| a.2.total_cmp(&b.2)) {
                goal = Some(*q);
            }
            p.next_goal_refresh = t + p.rng.range(1500.0, 3000.0);
        } else {
            p.next_goal_refresh = f64::INFINITY;
        }
        if goal.is_none() {
            let recent = p
                .mem
                .iter()
                .flatten()
                .filter(|m| t - m.t < 5000.0)
                .min_by(|a, b| b.t.total_cmp(&a.t))
                .copied();
            if let (Some(m), true) = (recent, p.rng.chance(0.45)) {
                goal = Some(m.pos);
            } else {
                let z = &self.arena.zones;
                goal = Some(z[p.rng.below(z.len() as u64) as usize]);
            }
        }
        let g = goal.expect("goal");
        p.path = self.arena.path(p.pos, g);
    }

    fn pick_look(&mut self, p: &mut Player, t: f64) {
        let lvl = p.level();
        let wall = p.cheat_on(t, Cheat::Wallhack);
        let esp = p.cheat_on(t, Cheat::EspDecoy);
        p.next_glance = t + if wall || esp {
            p.rng.lognormal(500.0, 0.3)
        } else {
            p.rng.lognormal(900.0, 0.4)
        };
        let eye = p.eye();
        if p.cheat_on(t, Cheat::ClosetWallhack) {
            // Uses the wallhack now and then: a glance that pre aims the
            // nearest hidden enemy, sometimes a short track through the wall.
            let roll = p.rng.f64();
            if roll < 0.35 {
                let hidden = self
                    .all_enemies(p, t)
                    .into_iter()
                    .filter(|e| {
                        e.2 < 40.0
                            && !self
                                .arena
                                .line_of_sight(eye, e.1.add(Vec3::new(0.0, 1.5, 0.0)))
                    })
                    .min_by(|a, b| a.2.total_cmp(&b.2));
                if let Some((j, q, _)) = hidden {
                    if roll < 0.12 {
                        p.look = LookKind::Follow(j);
                        p.look_gain = 0.12;
                    } else {
                        p.look = LookKind::Point(q.add(Vec3::new(0.0, 1.5, 0.0)));
                        p.look_gain = 0.05 + 0.015 * lvl as f64;
                    }
                    return;
                }
            }
        }
        if wall && p.rng.chance(0.8) {
            let all = self.all_enemies(p, t);
            if let Some((j, _, _)) = all
                .iter()
                .filter(|e| e.2 < 45.0)
                .min_by(|a, b| a.2.total_cmp(&b.2))
            {
                p.look = LookKind::Follow(*j);
                p.look_gain = 0.22;
                return;
            }
        }
        if esp && p.rng.chance(0.8) {
            // An ESP overlay draws every entity the client knows about, so
            // the cheater cannot tell decoys from enemies: follow the nearest
            // drawn box, whichever it is.
            let enemy = self
                .all_enemies(p, t)
                .into_iter()
                .filter(|e| e.2 < 40.0)
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|(j, _, d)| (d, LookKind::Follow(j)));
            let decoy = self
                .decoys
                .iter()
                .filter(|d| d.owner as u64 + 1 == p.id)
                .map(|d| (d.pos.distance(p.pos), LookKind::Decoy(d.id)))
                .filter(|d| d.0 < 40.0)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let pick = match (enemy, decoy) {
                (Some(a), Some(b)) => Some(if b.0 <= a.0 { b.1 } else { a.1 }),
                (a, b) => a.or(b).map(|x| x.1),
            };
            if let Some(look) = pick {
                p.look = look;
                p.look_gain = 0.2;
                return;
            }
        }
        p.look_gain = 0.05 + 0.015 * lvl as f64;
        let recent = p
            .mem
            .iter()
            .flatten()
            .filter(|m| t - m.t < 4000.0)
            .min_by(|a, b| b.t.total_cmp(&a.t))
            .copied();
        if let (Some(m), true) = (recent, p.rng.chance(0.55)) {
            p.look = LookKind::Point(m.pos.add(Vec3::new(0.0, 1.5, 0.0)));
            return;
        }
        if p.rng.chance(p.skill.crosshair_placement) {
            let heading = if p.vel.horizontal_length() > 1.0 {
                p.vel.x.atan2(p.vel.z).to_degrees()
            } else {
                p.yaw
            };
            let mut cands: Vec<(Vec3, f64)> = Vec::new();
            for a in &self.arena.angles {
                let d = eye.distance(*a);
                if !(5.0..40.0).contains(&d) {
                    continue;
                }
                let diff = wrap_deg(bearing(eye, *a) - heading).abs();
                if diff > 80.0 {
                    continue;
                }
                if !self.arena.line_of_sight(eye, *a) {
                    continue;
                }
                cands.push((*a, 1.0 / (1.0 + diff / 25.0)));
            }
            if !cands.is_empty() {
                let w: Vec<f64> = cands.iter().map(|c| c.1).collect();
                let k = p.rng.weighted(&w);
                p.look = LookKind::Point(cands[k].0);
                return;
            }
        }
        p.look = LookKind::Heading;
    }

    fn look_point(&self, p: &Player, t: f64) -> Option<Vec3> {
        match p.look {
            LookKind::Point(q) => Some(q),
            LookKind::Heading => {
                if p.vel.horizontal_length() < 0.5 {
                    return None;
                }
                let h = p.vel.scale(1.0 / p.vel.horizontal_length());
                let drop = [-1.6, -0.8, -0.3, 0.0][p.level()];
                Some(p.eye().add(Vec3::new(h.x * 10.0, drop, h.z * 10.0)))
            }
            LookKind::Follow(j) => {
                let q = self.view_of(p, j, t)?;
                Some(q.add(Vec3::new(0.0, 1.55, 0.0)))
            }
            LookKind::Decoy(id) => self
                .decoys
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.pos.add(Vec3::new(0.0, 1.3, 0.0))),
        }
    }

    /// Ray from the eye along `dir` against enemy hitboxes the shooter sees.
    fn ray_target(&self, p: &Player, t: f64, dir: Vec3) -> Option<(usize, Bone)> {
        let eye = p.eye();
        let mut best: Option<(f64, usize, Bone)> = None;
        for j in 0..self.players.len() {
            if j as u64 + 1 == p.id || self.team_of(j) == p.team || !self.alive(j) {
                continue;
            }
            let Some(q) = self.view_of(p, j, t) else {
                continue;
            };
            if let Some(d) = hitbox(q).ray_hit(eye, dir, 150.0) {
                if best.is_some_and(|b| b.0 <= d) {
                    continue;
                }
                let hit = eye.add(dir.scale(d));
                if !self.arena.line_of_sight(eye, hit) {
                    continue;
                }
                let h = hit.y - q.y;
                let bone = if h > 1.55 {
                    Bone::Head
                } else if h > 0.85 {
                    Bone::Body
                } else {
                    Bone::Limb
                };
                best = Some((d, j, bone));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    fn fire(&mut self, p: &mut Player, t_send: f64, game_t: f64) {
        let moving = p.vel.horizontal_length();
        let mut sd = 0.22;
        if moving > 3.0 {
            sd += 1.3;
        } else if moving > 1.0 {
            sd += 0.5;
        }
        if !p.on_ground {
            sd += 2.0;
        }
        let rec = (0.35 * p.burst_index as f64).min(3.0)
            * (1.0 - p.skill.recoil_control * p.rng.range(0.7, 1.1)).max(0.0);
        let sy = (p.yaw + p.rng.gauss(0.0, sd).clamp(-5.0, 5.0)).to_owned();
        let sp = (p.pitch + rec * 0.6 + p.rng.gauss(0.0, sd).clamp(-5.0, 5.0)).clamp(-89.0, 89.0);
        p.burst_index += 1;
        let dir = direction(sy, sp);
        let tgt = self.ray_target(p, t_send, dir);
        let mut target = None;
        let mut bone = None;
        if let Some((j, b)) = tgt {
            target = Some(j as u64 + 1);
            bone = Some(b);
            let dmg = match b {
                Bone::Head => 100.0,
                Bone::Body => 34.0,
                Bone::Limb => 25.0,
            };
            self.hits.push((j, dmg, self.next_uid));
        }
        p.packets.push(Packet {
            uid: self.next_uid,
            send: t_send,
            frame: false,
            ev: Event::Shot(Shot {
                player: p.id,
                server_time_ms: 0,
                client_time_ms: (p.clock_offset + game_t).round() as u64,
                weapon: 0,
                yaw: wrap_deg(sy),
                pitch: sp,
                target,
                bone,
                latency_ms: p.latency_report,
            }),
        });
        self.next_uid += 1;
        self.new_sounds.push(((p.id - 1) as usize, p.pos, 45.0));
        self.server.push((
            self.ev_time(t_send) + p.net.latency_ms,
            3,
            Event::Sound(SoundEvent {
                player: p.id,
                server_time_ms: 0,
                position: p.pos,
                radius: 45.0,
            }),
        ));
    }

    fn start_burst(&mut self, p: &mut Player, t: f64) {
        p.trigger = true;
        p.burst_index = 0;
        p.shots_left = 3 + p.rng.below([7, 6, 5, 5][p.level()]) as u32;
        p.next_fire = p.next_fire.max(p.game_time);
        let _ = t;
    }

    fn step_player(&mut self, p: &mut Player, i: usize, t: f64) {
        let dt = TICK_MS / 1000.0;
        let lvl = p.level();
        let eye = p.eye();

        // Perception.
        let blatant = p.cheat_on(t, Cheat::BlatantAimbot);
        let fov = if blatant { 75.0 } else { FOV_HALF };
        let vis = self.visible(p, t, fov);
        for (j, q, _) in &vis {
            p.mem[*j] = Some(Mem { pos: *q, t });
        }
        for (src, pos, radius) in &self.sounds {
            if self.team_of(*src) != p.team && pos.distance(p.pos) <= *radius {
                p.mem[*src] = Some(Mem { pos: *pos, t });
                if p.engage.is_none() && p.rng.chance(0.15) {
                    p.look = LookKind::Point(pos.add(Vec3::new(0.0, 1.5, 0.0)));
                    p.next_glance = t + p.rng.lognormal(1200.0, 0.3);
                }
            }
        }

        // Engagement bookkeeping.
        if let Some(e) = p.engage.as_mut() {
            if vis.iter().any(|v| v.0 == e.j) {
                e.last_vis = t;
            }
        }
        let lost = p
            .engage
            .as_ref()
            .is_some_and(|e| !self.alive(e.j) || t - e.last_vis > 400.0);
        if lost {
            let j = p.engage.as_ref().expect("engage").j;
            p.engage = None;
            p.trigger = false;
            if let Some(m) = p.mem[j] {
                p.look = LookKind::Point(m.pos.add(Vec3::new(0.0, 1.5, 0.0)));
                p.look_gain = 0.08;
                p.next_glance = t + p.rng.lognormal(1500.0, 0.3);
            }
        }
        if p.engage.is_none() && !vis.is_empty() {
            let (j, q, d) = *vis
                .iter()
                .min_by(|a, b| {
                    let ea = p.true_err(a.1.add(Vec3::new(0.0, 1.4, 0.0)));
                    let eb = p.true_err(b.1.add(Vec3::new(0.0, 1.4, 0.0)));
                    (ea + a.2 * 0.3).total_cmp(&(eb + b.2 * 0.3))
                })
                .expect("visible");
            let aim_h = if p.rng.chance(p.skill.head_aim) {
                p.rng.gauss(1.62, 0.05)
            } else {
                p.rng.gauss(1.25, 0.12)
            };
            let pre = p.true_err(q.add(Vec3::new(0.0, aim_h, 0.0))) < width_deg(d) * 1.5;
            let mut react = p.rng.lognormal(p.skill.reaction_ms, p.skill.reaction_sigma);
            if pre {
                react *= 0.8;
            }
            let humanized = p.cheat_on(t, Cheat::HumanizedAimbot)
                && p.true_err(q.add(Vec3::new(0.0, 1.5, 0.0))) < 35.0
                && p.rng.chance(0.85);
            if blatant {
                react = p.rng.lognormal(45.0, 0.4);
            } else if humanized {
                react = p.rng.lognormal(180.0, 0.15);
            }
            let ov = if humanized && p.rng.chance(0.35) {
                p.rng.range(0.05, 0.12)
            } else {
                0.0
            };
            p.engage = Some(Engage {
                j,
                phase: Phase::React(t + react),
                last_vis: t,
                aim_h: if blatant || humanized {
                    p.rng.gauss(1.64, 0.03)
                } else {
                    aim_h
                },
                flick: p.rng.chance(p.skill.flick_share),
                trig_delay: p.rng.lognormal(p.skill.trigger_ms, 0.3),
                bot: humanized,
                smooth: p.rng.range(3.5, 7.0),
                offset: (ov, ov),
                prev_ang: None,
                stop_to_shoot: blatant || p.rng.chance([0.3, 0.5, 0.75, 0.9][lvl]),
                on_since: None,
            });
        }

        // Aim.
        let prev_t = if p.last_aim_t > 0.0 { p.last_aim_t } else { t };
        p.last_aim_t = t;
        let mut k = 0;
        while k < p.subs.len() {
            let s = p.subs[k].clone();
            let f0 = min_jerk((prev_t - s.start) / s.dur);
            let f1 = min_jerk((t - s.start) / s.dur);
            p.yaw_f += s.dy * (f1 - f0);
            p.pitch_f += s.dp * (f1 - f0);
            if t >= s.start + s.dur {
                p.subs.remove(k);
            } else {
                k += 1;
            }
        }
        let mut write_view: Option<(f64, f64)> = None;
        let mut want_fire = false;
        let low_fov = p.cheat_on(t, Cheat::LowFovAssist);
        let trigbot = p.cheat_on(t, Cheat::Triggerbot);
        if let Some(mut e) = p.engage.take() {
            let q = self.view_of(p, e.j, t);
            if let Some(q) = q {
                let target = q.add(Vec3::new(0.0, e.aim_h, 0.0));
                let d = eye.distance(target);
                let w = width_deg(d);
                let (dy, dp, err) = p.err_to(target);
                let tol = (w * 0.35).max(0.25);
                if blatant {
                    if let Phase::React(at) = e.phase {
                        if t >= at {
                            e.phase = Phase::Track { since: t };
                        }
                    }
                    if let Phase::Track { .. } = e.phase {
                        let (ty, tp) = angles_of(target.sub(eye));
                        write_view = Some((p.yaw_f + wrap_deg(ty - p.yaw_f), tp));
                        want_fire = true;
                    }
                } else if e.bot {
                    if let Phase::React(at) = e.phase {
                        if t >= at {
                            e.phase = Phase::Track { since: t };
                            e.offset = (dy * e.offset.0, dp * e.offset.1);
                        }
                    }
                    if let Phase::Track { .. } = e.phase {
                        if err < 0.8 {
                            e.offset = (0.0, 0.0);
                        }
                        p.subs.clear();
                        p.yaw_f += (dy + e.offset.0) / e.smooth + p.rng.gauss(0.0, 0.03);
                        p.pitch_f += (dp + e.offset.1) / e.smooth + p.rng.gauss(0.0, 0.03);
                        if err < 0.45 {
                            let since = *e.on_since.get_or_insert(t);
                            if t - since >= e.trig_delay.clamp(40.0, 140.0) {
                                want_fire = true;
                            }
                        } else if err > 0.9 {
                            e.on_since = None;
                        } else if e.on_since.is_some() {
                            want_fire = true;
                        }
                    }
                } else {
                    match e.phase {
                        Phase::React(at) if t >= at => {
                            if err <= tol {
                                e.phase = Phase::Track { since: t };
                            } else {
                                let id = (err / w + 1.0).log2();
                                let mt = (p.skill.fitts_a + p.skill.fitts_b * id)
                                    * p.rng.lognormal(1.0, 0.12);
                                let gain =
                                    1.0 + p.rng.gauss(p.skill.overshoot_bias, p.skill.endpoint_sd);
                                let perp = p.rng.gauss(0.0, p.skill.endpoint_sd * 0.5);
                                p.add_sub(t, mt, dy * gain - dp * perp, dp * gain + dy * perp);
                                e.phase = Phase::Move {
                                    check: t + mt * 0.9 + p.rng.lognormal(55.0, 0.3),
                                    n: 0,
                                };
                            }
                        }
                        Phase::Move { check, n } if t >= check => {
                            if e.flick && n == 0 && err < (w * 0.9).max(0.6) {
                                e.phase = Phase::Track {
                                    since: t - e.trig_delay,
                                };
                            } else if err > tol && n < 3 {
                                let id = (err / w + 1.0).log2();
                                let dur = (0.55 * p.skill.fitts_a + 0.45 * p.skill.fitts_b * id)
                                    .max(60.0)
                                    * p.rng.lognormal(1.0, 0.1);
                                let gain = 1.0
                                    + p.rng.gauss(
                                        p.skill.overshoot_bias * 0.5,
                                        p.skill.endpoint_sd * 0.8,
                                    );
                                let perp = p.rng.gauss(0.0, p.skill.endpoint_sd * 0.4);
                                p.add_sub(t, dur, dy * gain - dp * perp, dp * gain + dy * perp);
                                e.phase = Phase::Move {
                                    check: t + dur * 0.9 + p.rng.lognormal(50.0, 0.3),
                                    n: n + 1,
                                };
                            } else {
                                e.phase = Phase::Track { since: t };
                            }
                        }
                        Phase::Track { since } => {
                            // Smooth pursuit plus a gentle correction.
                            let ang = angles_of(target.sub(eye));
                            if let Some(pa) = e.prev_ang {
                                p.yaw_f += p.skill.pursuit_gain * wrap_deg(ang.0 - pa.0);
                                p.pitch_f += p.skill.pursuit_gain * (ang.1 - pa.1);
                            }
                            e.prev_ang = Some(ang);
                            if p.subs.is_empty() {
                                let kp = 0.08 + 0.03 * lvl as f64;
                                p.yaw_f += kp * dy;
                                p.pitch_f += kp * dp;
                            }
                            if err > (4.0 * w).max(3.0) {
                                e.phase = Phase::React(t + p.rng.lognormal(150.0, 0.25));
                                e.prev_ang = None;
                            } else if !p.trigger
                                && t >= p.refire_at
                                && t - since >= e.trig_delay
                                && err < w * 0.5 + 0.25
                            {
                                want_fire = true;
                            }
                        }
                        _ => {}
                    }
                }
                if low_fov {
                    let (dy, dp, err) = p.err_to(target);
                    if err < 3.0 {
                        p.yaw_f += 0.3 * dy;
                        p.pitch_f += 0.3 * dp;
                    }
                }
            }
            p.engage = Some(e);
        } else {
            // Not engaged: look around.
            if t >= p.next_glance {
                self.pick_look(p, t);
                if let Some(lp) = self.look_point(p, t) {
                    let (dy, dp, err) = p.err_to(lp);
                    if err > 4.0 && p.subs.is_empty() {
                        let id = (err / 3.0 + 1.0).log2();
                        let mt = (p.skill.fitts_a + p.skill.fitts_b * id)
                            * 1.3
                            * p.rng.lognormal(1.0, 0.15);
                        let g = 1.0 + p.rng.gauss(0.0, p.skill.endpoint_sd);
                        p.add_sub(t, mt, dy * g, dp * g);
                        // Dwell at the new look point once the turn is done.
                        p.next_glance += mt;
                    }
                }
            }
            if p.subs.is_empty() {
                if let Some(lp) = self.look_point(p, t) {
                    let (dy, dp, _) = p.err_to(lp);
                    p.yaw_f += p.look_gain * dy;
                    p.pitch_f += p.look_gain * dp;
                }
            }
        }
        // Tremor.
        let tr = p.skill.tremor_deg;
        p.tremor = (
            0.6 * p.tremor.0 + p.rng.gauss(0.0, tr),
            0.6 * p.tremor.1 + p.rng.gauss(0.0, tr * 0.7),
        );
        p.yaw_f += p.tremor.0 * 0.4;
        p.pitch_f += p.tremor.1 * 0.4;
        p.pitch_f = p.pitch_f.clamp(-89.0, 89.0);
        if let Some((wy, wp)) = write_view {
            // View angles written directly by the cheat: no mouse grid.
            p.yaw = wy;
            p.pitch = wp.clamp(-89.0, 89.0);
            p.yaw_f = p.yaw;
            p.pitch_f = p.pitch;
        } else {
            let step = p.skill.mouse_step;
            p.yaw += ((p.yaw_f - p.yaw) / step).round() * step;
            p.pitch = (p.pitch + ((p.pitch_f - p.pitch) / step).round() * step).clamp(-89.0, 89.0);
        }

        // Movement.
        let engaged = p
            .engage
            .as_ref()
            .is_some_and(|e| !matches!(e.phase, Phase::React(_)));
        let mut desired = Vec3::ZERO;
        let run = p.skill.run_speed;
        if engaged {
            let e = p.engage.as_ref().expect("engage");
            if p.trigger && e.stop_to_shoot {
                desired = Vec3::ZERO;
            } else {
                if t >= p.strafe_until {
                    p.strafe = -p.strafe;
                    p.strafe_until = t + p.rng.range(250.0, 700.0);
                }
                let b = p.yaw.to_radians();
                desired = Vec3::new(b.cos() * p.strafe, 0.0, -b.sin() * p.strafe).scale(run * 0.7);
            }
        } else if t >= p.hold_until {
            if t >= p.next_goal_refresh {
                self.choose_goal(p, t);
            }
            if p.path.is_empty() {
                if p.rng.chance(0.45 + 0.1 * lvl as f64) && p.hold_until < t - 500.0 {
                    p.hold_until = t + p.rng.range(1000.0, 5000.0);
                } else {
                    self.choose_goal(p, t);
                }
            }
            if let Some(w) = p.path.first().copied() {
                let to = Vec3::new(w.x - p.pos.x, 0.0, w.z - p.pos.z);
                let d = to.horizontal_length();
                if d < 0.6 {
                    p.path.remove(0);
                } else {
                    desired = to.scale(run / d);
                }
            }
        }
        let fly = p.cheat_on(t, Cheat::Fly);
        if p.on_ground || fly {
            let dv = desired.sub(Vec3::new(p.vel.x, 0.0, p.vel.z));
            let max_dv = 45.0 * dt;
            let l = dv.horizontal_length();
            let dv = if l > max_dv { dv.scale(max_dv / l) } else { dv };
            p.vel = Vec3::new(p.vel.x + dv.x, 0.0, p.vel.z + dv.z);
        }
        let step = p.vel.scale(dt);
        let np = p.pos.add(Vec3::new(step.x, 0.0, step.z));
        let flying_high = p.pos.y > 3.6;
        if flying_high || !self.arena.blocked_at(np, PLAYER_RADIUS) {
            p.pos = Vec3::new(np.x, p.pos.y, np.z);
        } else {
            let nx = p.pos.add(Vec3::new(step.x, 0.0, 0.0));
            let nz = p.pos.add(Vec3::new(0.0, 0.0, step.z));
            if !self.arena.blocked_at(nx, PLAYER_RADIUS) {
                p.pos = Vec3::new(nx.x, p.pos.y, nx.z);
                p.vel.z = 0.0;
            } else if !self.arena.blocked_at(nz, PLAYER_RADIUS) {
                p.pos = Vec3::new(nz.x, p.pos.y, nz.z);
                p.vel.x = 0.0;
            } else {
                p.vel = Vec3::ZERO;
                p.path.clear();
            }
        }
        // Keep inside the arena.
        p.pos.x = p.pos.x.clamp(-31.0, 31.0);
        p.pos.z = p.pos.z.clamp(-31.0, 31.0);

        // Vertical.
        let mut jump = false;
        let mut claim_ground = None;
        if fly && t >= p.next_fly && p.fly_until <= p.next_fly {
            p.fly_until = t + p.rng.range(1500.0, 3000.0);
            p.next_fly = p.fly_until + p.rng.range(6000.0, 14000.0);
        }
        if fly && t < p.fly_until {
            let target_h = 4.0;
            p.vy = if p.pos.y < target_h { 4.0 } else { 0.0 };
            p.pos.y = (p.pos.y + p.vy * dt).min(target_h + 0.02);
            p.on_ground = false;
            if p.fly_spoof {
                claim_ground = Some(true);
            }
        } else if !p.on_ground {
            p.vy -= GRAVITY * dt;
            p.pos.y += p.vy * dt;
            if p.pos.y <= 0.0 {
                p.pos.y = 0.0;
                p.vy = 0.0;
                p.on_ground = true;
            }
        }
        let moving = desired.horizontal_length() > 1.0;
        if p.on_ground {
            if p.cheat_on(t, Cheat::BhopScript) && moving && !engaged {
                jump = true;
            } else if p.role.archetype() == Archetype::ScrollHopper && moving && !engaged {
                if p.scroll_left == 0 && p.rng.chance(0.15) {
                    p.scroll_left = 2 + p.rng.below(4) as u32;
                }
            } else if moving && p.rng.chance(0.004) {
                jump = true;
            }
        } else if p.role.archetype() == Archetype::ScrollHopper
            && p.vy < 0.0
            && p.scroll_left == 0
            && t >= p.scroll_at
            && p.pos.y < p.rng.range(0.0, 0.8)
        {
            p.scroll_left = 3 + p.rng.below(4) as u32;
            p.scroll_at = t + 400.0;
        }
        if p.scroll_left > 0 {
            jump = true;
            p.scroll_left -= 1;
        }
        let reported_ground = p.on_ground;
        if jump && p.on_ground && !(fly && t < p.fly_until) {
            p.vy = (2.0 * GRAVITY * JUMP_HEIGHT).sqrt();
            p.on_ground = false;
        }

        // Firing.
        if trigbot {
            // The bot fires whenever the crosshair covers an enemy.
            let on = self.ray_target(p, t, direction(p.yaw, p.pitch)).is_some();
            if on && !p.trigger {
                self.start_burst(p, t);
                p.shots_left = 1 + p.rng.below(3) as u32;
            }
            if !on && p.trigger && p.burst_index > 0 {
                p.trigger = false;
            }
        } else if want_fire && !p.trigger {
            self.start_burst(p, t);
            if blatant || p.engage.as_ref().is_some_and(|e| e.bot) {
                p.shots_left = 4;
            }
        }
        if p.engage.is_none() && !trigbot {
            p.trigger = false;
        }
        let game_end = p.game_time + TICK_MS;
        while p.trigger && p.shots_left > 0 && p.next_fire < game_end {
            let ft = p.next_fire.max(p.game_time);
            let send = t + 0.01 + (ft - p.game_time) / p.speed_scale.max(1.0);
            self.fire(p, send, ft);
            p.next_fire = ft + p.fire_interval;
            p.shots_left -= 1;
        }
        if p.trigger && p.shots_left == 0 {
            p.trigger = false;
            p.refire_at = t + p.rng.lognormal(160.0, 0.3);
            if let Some(e) = p.engage.as_mut() {
                e.trig_delay = p.rng.lognormal(p.skill.trigger_ms * 0.4, 0.3);
            }
        }
        // Fake lag: hold packets while engaging.
        if p.cheat_on(t, Cheat::FakeLag) && p.trigger && t >= p.fake_lag_cd {
            let len = p.rng.range(300.0, 600.0);
            p.holds.push((t, t + len));
            p.fake_lag_cd = t + len + p.rng.range(1200.0, 2500.0);
        }

        // Teleport cheat.
        if p.cheat_on(t, Cheat::Teleport) && t >= p.next_teleport {
            p.next_teleport = t + p.rng.range(8000.0, 20000.0);
            let z = &self.arena.zones;
            for _ in 0..6 {
                let g = z[p.rng.below(z.len() as u64) as usize];
                if g.distance(p.pos) > 12.0 {
                    p.pos = Vec3::new(g.x, p.pos.y, g.z);
                    p.path.clear();
                    break;
                }
            }
        }

        // Footsteps.
        let hspeed = p.vel.horizontal_length();
        if p.on_ground && hspeed > 4.0 {
            p.foot_acc += dt;
            if p.foot_acc >= 0.35 {
                p.foot_acc = 0.0;
                self.new_sounds.push((i, p.pos, 20.0));
                self.server.push((
                    self.ev_time(t) + p.net.latency_ms,
                    3,
                    Event::Sound(SoundEvent {
                        player: p.id,
                        server_time_ms: 0,
                        position: p.pos,
                        radius: 20.0,
                    }),
                ));
            }
        }

        // Frame.
        p.seq += 1;
        self.next_uid += 1;
        let frame = Frame {
            player: p.id,
            seq: p.seq,
            client_time_ms: (p.clock_offset + p.game_time).round() as u64,
            server_time_ms: 0,
            position: p.pos,
            yaw: wrap_deg(p.yaw),
            pitch: p.pitch,
            on_ground: claim_ground.unwrap_or(reported_ground && p.pos.y < 0.01),
            jump,
        };
        self.next_uid += 1;
        p.packets.push(Packet {
            uid: self.next_uid,
            send: t,
            frame: true,
            ev: Event::Frame(frame),
        });
        p.game_time += TICK_MS;

        // Replay cheat: resend a few old input packets.
        if p.cheat_on(t, Cheat::Replay) && t >= p.next_replay {
            p.next_replay = t + p.rng.range(3000.0, 8000.0);
            let frames: Vec<Packet> = p
                .packets
                .iter()
                .rev()
                .filter(|x| x.frame)
                .skip(2)
                .take(3 + p.rng.below(10) as usize)
                .cloned()
                .collect();
            for (k, mut f) in frames.into_iter().rev().enumerate() {
                f.send = t + 1.0 + k as f64;
                p.packets.push(f);
            }
        }

        // Dupe exploit.
        if p.cheat_on(t, Cheat::Dupe) && t >= p.next_dupe {
            p.next_dupe = t + p.rng.range(12000.0, 25000.0);
            let mine: Vec<u64> = self
                .owners
                .iter()
                .filter(|(_, o)| **o == p.id)
                .map(|(k, _)| *k)
                .collect();
            let mates: Vec<u64> = (0..self.players.len())
                .filter(|j| *j != i && self.team_of(*j) == p.team)
                .map(|j| j as u64 + 1)
                .collect();
            let item = if let Some(x) = mine.first() {
                *x
            } else {
                let x = self.next_item;
                self.next_item += 1;
                self.owners.insert(x, p.id);
                self.server.push((
                    self.ev_time(t),
                    4,
                    Event::Item(ItemEvent {
                        server_time_ms: 0,
                        item: x,
                        action: ItemAction::Create,
                        from: None,
                        to: Some(p.id),
                    }),
                ));
                x
            };
            if let Some(m) = mates.first() {
                self.server.push((
                    self.ev_time(t) + 1.0,
                    4,
                    Event::Item(ItemEvent {
                        server_time_ms: 0,
                        item,
                        action: ItemAction::Transfer,
                        from: Some(p.id),
                        to: Some(*m),
                    }),
                ));
                // The exploit makes the server create the same item again.
                self.server.push((
                    self.ev_time(t) + 400.0,
                    4,
                    Event::Item(ItemEvent {
                        server_time_ms: 0,
                        item,
                        action: ItemAction::Create,
                        from: None,
                        to: Some(p.id),
                    }),
                ));
                self.owners.insert(item, p.id);
            }
        }
    }

    /// Applies the network model and returns every event in server order.
    fn deliver(&mut self) -> (Vec<Event>, u64) {
        let mut all: Vec<(u64, u8, u64, u64, Event)> = Vec::new();
        let mut order = 0u64;
        let n = self.players.len();
        // Pass 1: arrival time of every packet.
        let mut arrived: Vec<Vec<(f64, Packet)>> = Vec::with_capacity(n);
        let mut shot_arrival: BTreeMap<u64, f64> = BTreeMap::new();
        for i in 0..n {
            let mut p = self.players[i].take().expect("player");
            let mut rng = p.rng.fork(991);
            let mut packets = std::mem::take(&mut p.packets);
            packets.sort_by(|a, b| a.send.total_cmp(&b.send));
            let mut last = 0.0f64;
            let mut out = Vec::with_capacity(packets.len());
            for pk in packets {
                if pk.frame && rng.chance(p.net.loss) {
                    continue;
                }
                let mut a = pk.send + p.net.latency_ms + rng.exp(p.net.jitter_ms);
                for (s0, s1) in &p.spikes {
                    if pk.send >= *s0 && pk.send < *s1 {
                        a = a.max(s1 + p.net.latency_ms + rng.exp(2.0));
                    }
                }
                for (h0, h1) in &p.holds {
                    if pk.send >= *h0 && pk.send < *h1 {
                        a = a.max(h1 + p.net.latency_ms);
                    }
                }
                a = a.max(last + 0.02);
                last = a;
                let ms = self.base + a;
                if !pk.frame {
                    shot_arrival.insert(pk.uid, ms);
                }
                out.push((ms, pk));
            }
            arrived.push(out);
            self.players[i] = Some(p);
        }
        // Pass 2: a player dies when the killing shot reaches the server and
        // is parked far away until the respawn.
        let mut dead: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
        for (i, d) in dead.iter_mut().enumerate() {
            let p = self.players[i].as_ref().expect("player");
            for (uid, respawn_true) in &p.dead {
                let respawn = self.base + respawn_true;
                let death = shot_arrival
                    .get(uid)
                    .map_or(respawn - RESPAWN_MS + p.net.latency_ms, |a| a + 1.0)
                    .min(respawn - 1.0);
                d.push((death, respawn));
                let limbo = Vec3::new(1000.0 + 10.0 * i as f64, -500.0, 1000.0);
                self.server.push((
                    death,
                    5,
                    Event::Spawn(Spawn {
                        player: p.id,
                        server_time_ms: 0,
                        position: limbo,
                        team: p.team,
                    }),
                ));
            }
        }
        let is_dead = |j: usize, ms: f64| dead[j].iter().any(|(a, b)| ms >= *a && ms < *b);
        // Pass 3: the server drops input from dead players and hits on them.
        for (i, packets) in arrived.into_iter().enumerate() {
            let id = i as u64 + 1;
            for (ms, pk) in packets {
                if is_dead(i, ms) {
                    continue;
                }
                let mut ev = pk.ev;
                let st = ms.ceil() as u64;
                match &mut ev {
                    Event::Frame(f) => f.server_time_ms = st,
                    Event::Shot(s) => {
                        s.server_time_ms = st;
                        if let Some(tg) = s.target {
                            if is_dead((tg - 1) as usize, ms) {
                                s.target = None;
                                s.bone = None;
                            }
                        }
                    }
                    _ => {}
                }
                order += 1;
                all.push((st, 2, id, order, ev));
            }
        }
        for (t, prio, mut ev) in std::mem::take(&mut self.server) {
            let st = t.ceil() as u64;
            match &mut ev {
                Event::Profile(e) => e.server_time_ms = st,
                Event::Spawn(e) => e.server_time_ms = st,
                Event::Sound(e) => e.server_time_ms = st,
                Event::Decoy(e) => e.server_time_ms = st,
                Event::Item(e) => e.server_time_ms = st,
                _ => {}
            }
            order += 1;
            all.push((st, prio, ev.player().unwrap_or(0), order, ev));
        }
        let end = (self.base + self.duration_ms + 2000.0) as u64;
        all.retain(|e| e.0 < end);
        all.sort_by_key(|a| (a.0, a.1, a.3));
        let mut events: Vec<Event> = all.into_iter().map(|e| e.4).collect();
        events.push(Event::MatchEnd(MatchEnd {
            server_time_ms: end,
        }));
        (events, end)
    }
}
