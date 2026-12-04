//! Server side visibility culling: decide, per viewer, which entities the
//! game should send at all. Information that never reaches the client cannot
//! be read by a wallhack, radar or ESP, so this is the strongest defense
//! against information cheats. The detectors in [`crate::info`] only cover
//! what culling has to leave visible (sounds, near corners, decoys).

use crate::event::World;
use crate::math::{angle_between, direction, Vec3};
use serde::{Deserialize, Serialize};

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
}
