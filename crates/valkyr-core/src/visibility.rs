//! Server authority helpers: decide, per viewer, what the game sends at
//! all. Information that never reaches the client cannot be read by a
//! wallhack, radar or ESP, so these helpers are the strongest defenses
//! against information cheats; everything client side can be bypassed. The
//! detectors in [`crate::info`] only cover what has to stay visible.
//!
//! * [`cull`] and [`relevance`]: per viewer culling with field of view, line
//!   of sight, peeking lead and sound relevance.
//! * [`audible`] and [`audible_listeners`]: sound and footstep culling per
//!   listener, with a hearing radius damped by every wall in between.
//! * [`fuzz_position`] and [`delayed_position`]: coarse or late positions
//!   for entities that are only [`Relevance::Audible`], so a radar learns a
//!   map cell, never the exact spot.
//! * [`place_decoys`]: honeypot entities placed per viewer in spots the
//!   viewer cannot see. They come back as [`Decoy`] events to feed the
//!   engine; a client that reacts to one is reading data it never rendered
//!   (rule `info.decoy`).

use crate::event::{Decoy, PlayerId, World};
use crate::math::{angle_between, direction, Vec3};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Culling parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CullConfig {
    /// Horizontal field of view of the client in degrees.
    pub fov_deg: f64,
    /// Margin added to the field of view so fast turns do not show pop in.
    pub fov_margin_deg: f64,
    /// Entities beyond this distance are never sent.
    pub max_distance: f64,
    /// Entities this close are sent regardless of the view direction.
    pub near_radius: f64,
    /// Both viewer and entity are extrapolated this far ahead (ms) along
    /// their velocity, so models appear one round trip before they peek.
    pub lead_ms: f64,
    /// Sideways offset (meters) of extra sample points, for peeking edges.
    pub peek_margin: f64,
    /// Eye height above the feet.
    pub eye_height: f64,
    /// Height of an entity.
    pub entity_height: f64,
}

impl Default for CullConfig {
    fn default() -> Self {
        CullConfig {
            fov_deg: 106.0,
            fov_margin_deg: 25.0,
            max_distance: 200.0,
            near_radius: 4.0,
            lead_ms: 120.0,
            peek_margin: 0.45,
            eye_height: 1.6,
            entity_height: 1.85,
        }
    }
}

/// The player for whom the snapshot is built.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    /// Feet position.
    pub position: Vec3,
    /// Velocity in m/s.
    #[serde(default)]
    pub velocity: Vec3,
    /// View yaw in degrees.
    pub yaw: f64,
    /// View pitch in degrees.
    #[serde(default)]
    pub pitch: f64,
}

/// An entity that might be sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    /// Game id.
    pub id: u64,
    /// Feet position.
    pub position: Vec3,
    /// Velocity in m/s.
    #[serde(default)]
    pub velocity: Vec3,
    /// Radius of the last sound it made, if it made one recently.
    #[serde(default)]
    pub sound_radius: Option<f64>,
}

/// What the viewer may know about an entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relevance {
    /// Send full state.
    Visible,
    /// Send only the sound cue (position quantized as the game sees fit).
    Audible,
    /// Do not send.
    Hidden,
}

/// Line of sight from an eye point to an entity, testing several sample
/// points (feet, chest, head, and the head shifted sideways).
pub fn sees(world: &World, cfg: &CullConfig, eye: Vec3, feet: Vec3) -> bool {
    let side = Vec3::new(eye.z - feet.z, 0.0, feet.x - eye.x)
        .normalized()
        .scale(cfg.peek_margin);
    let h = cfg.entity_height;
    let points = [
        feet.add(Vec3::new(0.0, h * 0.9, 0.0)),
        feet.add(Vec3::new(0.0, h * 0.5, 0.0)),
        feet.add(Vec3::new(0.0, 0.15, 0.0)),
        feet.add(Vec3::new(0.0, h * 0.8, 0.0)).add(side),
        feet.add(Vec3::new(0.0, h * 0.8, 0.0)).sub(side),
    ];
    points.iter().any(|p| world.line_of_sight(eye, *p))
}

/// Classifies one entity for one viewer.
pub fn relevance(world: &World, cfg: &CullConfig, viewer: &Viewer, e: &Entity) -> Relevance {
    let lead = cfg.lead_ms / 1000.0;
    let eye_now = viewer.position.add(Vec3::new(0.0, cfg.eye_height, 0.0));
    let eye_lead = eye_now.add(viewer.velocity.scale(lead));
    let feet_lead = e.position.add(e.velocity.scale(lead));
    let dist = eye_now.distance(e.position);
    if dist <= cfg.max_distance {
        let view = direction(viewer.yaw, viewer.pitch);
        let half = (cfg.fov_deg + cfg.fov_margin_deg) / 2.0;
        let in_fov = |feet: Vec3| {
            let to = feet
                .add(Vec3::new(0.0, cfg.entity_height * 0.5, 0.0))
                .sub(eye_now);
            let h_view = Vec3::new(view.x, 0.0, view.z);
            let h_to = Vec3::new(to.x, 0.0, to.z);
            angle_between(h_view, h_to) <= half
        };
        let near = dist <= cfg.near_radius;
        if (near || in_fov(e.position) || in_fov(feet_lead))
            && (sees(world, cfg, eye_now, e.position)
                || sees(world, cfg, eye_lead, e.position)
                || sees(world, cfg, eye_now, feet_lead)
                || sees(world, cfg, eye_lead, feet_lead))
        {
            return Relevance::Visible;
        }
    }
    if e.sound_radius.is_some_and(|r| dist <= r) {
        return Relevance::Audible;
    }
    Relevance::Hidden
}

/// Classifies every entity for one viewer. Returns `(id, relevance)` pairs in
/// input order.
pub fn cull(
    world: &World,
    cfg: &CullConfig,
    viewer: &Viewer,
    entities: &[Entity],
) -> Vec<(u64, Relevance)> {
    entities
        .iter()
        .map(|e| (e.id, relevance(world, cfg, viewer, e)))
        .collect()
}

/// Sound propagation parameters for [`audible`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundConfig {
    /// Each solid collider between source and listener multiplies the
    /// hearing radius by this factor (0.5 halves it per wall).
    pub occlusion_damping: f64,
    /// More walls than this and the sound is not sent at all.
    pub max_walls: u32,
    /// Ear height above the listener's feet.
    pub ear_height: f64,
}

impl Default for SoundConfig {
    fn default() -> Self {
        SoundConfig {
            occlusion_damping: 0.5,
            max_walls: 3,
            ear_height: 1.6,
        }
    }
}

/// Number of solid colliders crossed by the segment between two points.
/// Occluders (foliage, smoke) block sight but not sound and are ignored.
pub fn walls_between(world: &World, a: Vec3, b: Vec3) -> u32 {
    world
        .colliders
        .iter()
        .filter(|c| c.segment_hit(a, b).is_some())
        .count() as u32
}

/// Whether a listener hears a sound made at `source` with hearing `radius`
/// meters. Returns the loudness in 0..1 (1 at the source, 0 at the damped
/// radius) or `None` when the sound must not be sent to this listener.
pub fn audible(
    world: &World,
    cfg: &SoundConfig,
    listener_feet: Vec3,
    source: Vec3,
    radius: f64,
) -> Option<f64> {
    if !(radius.is_finite() && radius > 0.0) {
        return None;
    }
    let ear = listener_feet.add(Vec3::new(0.0, cfg.ear_height, 0.0));
    let walls = walls_between(world, ear, source);
    if walls > cfg.max_walls {
        return None;
    }
    let effective = radius * cfg.occlusion_damping.clamp(0.0, 1.0).powi(walls as i32);
    let d = ear.distance(source);
    if effective <= 0.0 || d > effective {
        return None;
    }
    Some((1.0 - d / effective).clamp(0.0, 1.0))
}

/// Listeners (`(id, feet position)`) that hear a sound, with loudness.
pub fn audible_listeners(
    world: &World,
    cfg: &SoundConfig,
    source: Vec3,
    radius: f64,
    listeners: &[(PlayerId, Vec3)],
) -> Vec<(PlayerId, f64)> {
    listeners
        .iter()
        .filter_map(|(id, p)| audible(world, cfg, *p, source, radius).map(|l| (*id, l)))
        .collect()
}

/// Position fuzzing parameters for [`fuzz_position`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FuzzConfig {
    /// Horizontal cell size in meters. The fuzzed position always stays in
    /// the cell of the true position, so a client learns the cell only.
    pub cell: f64,
    /// Vertical cell size in meters (floors of a building).
    pub vertical_cell: f64,
    /// Jitter inside the cell as a share of half the cell (0..1).
    pub jitter: f64,
}

impl Default for FuzzConfig {
    fn default() -> Self {
        FuzzConfig {
            cell: 8.0,
            vertical_cell: 3.0,
            jitter: 0.8,
        }
    }
}

fn hash64(parts: &[u64]) -> u64 {
    let mut h = Sha256::new();
    h.update(b"valkyr-visibility");
    for p in parts {
        h.update(p.to_le_bytes());
    }
    let d = h.finalize();
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[..8]);
    u64::from_le_bytes(b)
}

fn unit(h: u64, shift: u32) -> f64 {
    // Two signed values in -1..1 from one hash.
    let v = (h >> shift) & 0xffff_ffff;
    (v as f64 / u32::MAX as f64) * 2.0 - 1.0
}

/// Coarse position of `entity` as sent to `viewer`: snapped to the center of
/// its map cell, then moved by a jitter that is fixed per `(seed, entity,
/// viewer, cell)`. Because the jitter does not change while the entity
/// stays in a cell, averaging many snapshots does not recover the true
/// position, and two viewers get different offsets, so pooling radar data
/// between accounts does not help either. Use it for entities that are only
/// [`Relevance::Audible`] (a footstep reveals a rough area, not a spot), and
/// rotate `seed` per match.
pub fn fuzz_position(
    entity: u64,
    viewer: PlayerId,
    seed: u64,
    position: Vec3,
    cfg: &FuzzConfig,
) -> Vec3 {
    let cell = if cfg.cell.is_finite() && cfg.cell > 0.0 {
        cfg.cell
    } else {
        1.0
    };
    let vcell = if cfg.vertical_cell.is_finite() && cfg.vertical_cell > 0.0 {
        cfg.vertical_cell
    } else {
        1.0
    };
    let (ix, iy, iz) = (
        (position.x / cell).floor(),
        (position.y / vcell).floor(),
        (position.z / cell).floor(),
    );
    let h = hash64(&[
        seed,
        entity,
        viewer,
        ix as i64 as u64,
        iy as i64 as u64,
        iz as i64 as u64,
    ]);
    let j = cfg.jitter.clamp(0.0, 0.99) * cell * 0.5;
    Vec3::new(
        (ix + 0.5) * cell + unit(h, 0) * j,
        (iy + 0.5) * vcell,
        (iz + 0.5) * cell + unit(h, 32) * j,
    )
}

/// What to send for an entity given its relevance: the exact position when
/// visible, a fuzzed one when only audible, nothing when hidden.
pub fn position_for(
    relevance: Relevance,
    entity: u64,
    viewer: PlayerId,
    seed: u64,
    position: Vec3,
    cfg: &FuzzConfig,
) -> Option<Vec3> {
    match relevance {
        Relevance::Visible => Some(position),
        Relevance::Audible => Some(fuzz_position(entity, viewer, seed, position, cfg)),
        Relevance::Hidden => None,
    }
}

/// The position an entity had `delay_ms` before `now_ms`, from a history of
/// `(server_time_ms, position)` samples in increasing time order. Sending
/// late positions of entities out of sight makes radar information stale.
/// Returns `None` when the history does not reach back that far.
pub fn delayed_position(history: &[(u64, Vec3)], now_ms: u64, delay_ms: u64) -> Option<Vec3> {
    let t = now_ms.checked_sub(delay_ms)?;
    history
        .iter()
        .rev()
        .find(|(at, _)| *at <= t)
        .map(|(_, p)| *p)
}

/// Honeypot placement parameters for [`place_decoys`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoneypotConfig {
    /// Decoys per viewer.
    pub per_viewer: usize,
    /// Spots closer than this to the viewer are not used.
    pub min_distance: f64,
    /// Spots farther than this are not used (a radar should find them).
    pub max_distance: f64,
}

impl Default for HoneypotConfig {
    fn default() -> Self {
        HoneypotConfig {
            per_viewer: 1,
            min_distance: 10.0,
            max_distance: 60.0,
        }
    }
}

/// True when a spot is (or is about to be) in line of sight of the viewer,
/// whatever direction the viewer looks. A decoy there must be removed.
pub fn decoy_exposed(world: &World, cfg: &CullConfig, viewer: &Viewer, spot: Vec3) -> bool {
    let eye = viewer.position.add(Vec3::new(0.0, cfg.eye_height, 0.0));
    let eye_lead = eye.add(viewer.velocity.scale(cfg.lead_ms / 1000.0));
    sees(world, cfg, eye, spot) || sees(world, cfg, eye_lead, spot)
}

/// Places up to `cfg.per_viewer` decoys for one viewer among candidate
/// `spots` (for example nav mesh points behind walls). Only spots that are
/// out of line of sight in every direction and within the distance band are
/// used; the choice is deterministic per `(seed, viewer)`. Returns `Decoy`
/// events shown to this viewer only, with ids `first_id`, `first_id + 1`,
/// ...: send the decoy entity to the viewer's client in a form an honest
/// client never renders and feed the events to the engine. Re-check
/// [`decoy_exposed`] every tick and remove decoys before they come into
/// view ([`retire_decoys`]).
#[allow(clippy::too_many_arguments)]
pub fn place_decoys(
    world: &World,
    cull: &CullConfig,
    viewer: &Viewer,
    viewer_id: PlayerId,
    spots: &[Vec3],
    cfg: &HoneypotConfig,
    seed: u64,
    first_id: u64,
    now_ms: u64,
) -> Vec<Decoy> {
    let mut ranked: Vec<(u64, Vec3)> = spots
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let d = viewer.position.distance(**s);
            d >= cfg.min_distance && d <= cfg.max_distance
        })
        .filter(|(_, s)| !decoy_exposed(world, cull, viewer, **s))
        .map(|(i, s)| (hash64(&[seed, viewer_id, i as u64]), *s))
        .collect();
    ranked.sort_by_key(|(h, _)| *h);
    ranked
        .into_iter()
        .take(cfg.per_viewer)
        .enumerate()
        .map(|(i, (_, p))| Decoy {
            server_time_ms: now_ms,
            id: first_id + i as u64,
            position: Some(p),
            shown_to: vec![viewer_id],
        })
        .collect()
}

/// `Decoy` events that remove the given decoys.
pub fn retire_decoys(ids: &[u64], now_ms: u64) -> Vec<Decoy> {
    ids.iter()
        .map(|id| Decoy {
            server_time_ms: now_ms,
            id: *id,
            position: None,
            shown_to: Vec::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Aabb;

    #[test]
    fn wall_hides_and_lead_reveals() {
        let wall = Aabb::new(Vec3::new(-1.0, 0.0, 9.0), Vec3::new(1.0, 3.0, 10.0));
        let world = World {
            colliders: vec![wall],
            ..World::default()
        };
        let cfg = CullConfig::default();
        let v = Viewer {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
        };
        let hidden = Entity {
            id: 1,
            position: Vec3::new(0.0, 0.0, 15.0),
            velocity: Vec3::ZERO,
            sound_radius: None,
        };
        assert_eq!(relevance(&world, &cfg, &v, &hidden), Relevance::Hidden);
        let open = Entity {
            id: 2,
            position: Vec3::new(6.0, 0.0, 15.0),
            ..hidden.clone()
        };
        assert_eq!(relevance(&world, &cfg, &v, &open), Relevance::Visible);
        let behind = Entity {
            id: 3,
            position: Vec3::new(0.0, 0.0, -15.0),
            ..hidden.clone()
        };
        assert_eq!(relevance(&world, &cfg, &v, &behind), Relevance::Hidden);
        // About to step out from behind the wall: sent early thanks to lead.
        let peeking = Entity {
            id: 4,
            position: Vec3::new(1.3, 0.0, 15.0),
            velocity: Vec3::new(6.0, 0.0, 0.0),
            sound_radius: None,
        };
        assert_eq!(relevance(&world, &cfg, &v, &peeking), Relevance::Visible);
        let loud = Entity {
            sound_radius: Some(30.0),
            ..hidden
        };
        assert_eq!(relevance(&world, &cfg, &v, &loud), Relevance::Audible);
        assert_eq!(cull(&world, &cfg, &v, &[open, behind]).len(), 2);
    }

    fn walled() -> World {
        World {
            colliders: vec![Aabb::new(
                Vec3::new(-1.0, 0.0, 9.0),
                Vec3::new(1.0, 3.0, 10.0),
            )],
            ..World::default()
        }
    }

    #[test]
    fn walls_damp_sound() {
        let w = walled();
        let c = SoundConfig::default();
        let src = Vec3::new(0.0, 0.5, 16.0);
        // In the open, 16 m from a 25 m footstep: heard.
        assert!(audible(&World::default(), &c, Vec3::ZERO, src, 25.0).is_some());
        // One wall halves the radius to 12.5 m: not heard.
        assert_eq!(audible(&w, &c, Vec3::ZERO, src, 25.0), None);
        // A loud shot still carries through.
        let l = audible(&w, &c, Vec3::ZERO, src, 60.0).unwrap();
        assert!(l > 0.0 && l < 1.0);
        let strict = SoundConfig {
            max_walls: 0,
            ..c.clone()
        };
        assert_eq!(audible(&w, &strict, Vec3::ZERO, src, 1000.0), None);
        assert_eq!(audible(&w, &c, Vec3::ZERO, src, f64::NAN), None);
        let who = audible_listeners(
            &w,
            &c,
            src,
            25.0,
            &[(1, Vec3::ZERO), (2, Vec3::new(5.0, 0.0, 16.0))],
        );
        assert_eq!(who.len(), 1);
        assert_eq!(who[0].0, 2);
    }

    #[test]
    fn fuzz_stays_in_cell_and_is_stable() {
        let cfg = FuzzConfig::default();
        let p = Vec3::new(13.3, 1.0, -4.2);
        let a = fuzz_position(5, 7, 99, p, &cfg);
        assert_eq!(a, fuzz_position(5, 7, 99, Vec3::new(13.9, 1.2, -4.9), &cfg));
        assert!((a.x / cfg.cell).floor() == (p.x / cfg.cell).floor());
        assert!((a.z / cfg.cell).floor() == (p.z / cfg.cell).floor());
        assert_ne!(a, p);
        assert_ne!(a, fuzz_position(5, 8, 99, p, &cfg), "per viewer offsets");
        assert_ne!(a, fuzz_position(5, 7, 100, p, &cfg), "per seed offsets");
        assert_eq!(position_for(Relevance::Visible, 5, 7, 99, p, &cfg), Some(p));
        assert_eq!(position_for(Relevance::Audible, 5, 7, 99, p, &cfg), Some(a));
        assert_eq!(position_for(Relevance::Hidden, 5, 7, 99, p, &cfg), None);
        let h = [(0, Vec3::ZERO), (100, Vec3::new(1.0, 0.0, 0.0)), (200, p)];
        assert_eq!(
            delayed_position(&h, 250, 100),
            Some(Vec3::new(1.0, 0.0, 0.0))
        );
        assert_eq!(delayed_position(&h, 50, 100), None);
    }

    #[test]
    fn decoys_only_in_hidden_spots() {
        let w = walled();
        let cull = CullConfig::default();
        let v = Viewer {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
        };
        let spots = [
            Vec3::new(0.0, 0.0, 15.0),  // behind the wall
            Vec3::new(20.0, 0.0, 0.0),  // open, to the side
            Vec3::new(0.0, 0.0, -20.0), // open, behind the viewer
            Vec3::new(0.0, 0.0, 200.0), // hidden but too far
        ];
        let hp = HoneypotConfig {
            per_viewer: 3,
            ..HoneypotConfig::default()
        };
        let d = place_decoys(&w, &cull, &v, 7, &spots, &hp, 1, 100, 5);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].position, Some(spots[0]));
        assert_eq!(d[0].shown_to, vec![7]);
        assert_eq!(d[0].id, 100);
        assert!(!decoy_exposed(&w, &cull, &v, spots[0]));
        assert!(decoy_exposed(&w, &cull, &v, spots[2]));
        let gone = retire_decoys(&[100], 9);
        assert_eq!(gone[0].position, None);
        // The engine accepts them and flags a hit on the decoy.
        let mut e = crate::Engine::default();
        for dec in d {
            e.detect(&crate::Event::Decoy(dec));
        }
        let flags = e.detect(&crate::Event::Shot(crate::Shot {
            player: 7,
            server_time_ms: 10,
            client_time_ms: 10,
            weapon: 0,
            yaw: 0.0,
            pitch: 0.0,
            target: Some(100),
            bone: None,
            latency_ms: 0,
        }));
        assert!(flags.iter().any(|f| f.rule == "info.decoy"));
    }
}
