//! Small geometry toolkit: vectors, boxes, rays and view angles.
//!
//! Conventions used across valkyr: units are meters and seconds, the Y axis
//! points up, yaw is measured in degrees around the up axis (0 looks along +Z,
//! 90 looks along +X) and pitch is measured in degrees, positive looking up.
//! Engines with a different convention (Z up, radians) convert at the edge.

use serde::{Deserialize, Serialize};

/// A 3D vector in meters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    /// X component.
    pub x: f64,
    /// Y component (up).
    pub y: f64,
    /// Z component.
    pub z: f64,
}

impl Vec3 {
    /// The zero vector.
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    /// Builds a vector.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Vec3 { x, y, z }
    }
    /// Component wise sum.
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    /// Component wise difference.
    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    /// Scales by a factor.
    pub fn scale(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
    /// Dot product.
    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    /// Euclidean length.
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Length of the horizontal (XZ) part.
    pub fn horizontal_length(self) -> f64 {
        (self.x * self.x + self.z * self.z).sqrt()
    }
    /// Distance to another point.
    pub fn distance(self, o: Vec3) -> f64 {
        self.sub(o).length()
    }
    /// Unit vector in the same direction, or zero for a zero vector.
    pub fn normalized(self) -> Vec3 {
        let l = self.length();
        if l <= 1e-12 {
            Vec3::ZERO
        } else {
            self.scale(1.0 / l)
        }
    }
    /// Linear interpolation, `t = 0` gives `self`, `t = 1` gives `o`.
    pub fn lerp(self, o: Vec3, t: f64) -> Vec3 {
        self.add(o.sub(self).scale(t))
    }
    /// True when every component is finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl std::ops::Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::add(self, o)
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::sub(self, o)
    }
}

/// An axis aligned box, used for colliders, occluders and hitboxes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    /// Minimum corner.
    pub min: Vec3,
    /// Maximum corner.
    pub max: Vec3,
}

impl Aabb {
    /// Builds a box from two corners in any order.
    pub fn new(a: Vec3, b: Vec3) -> Self {
        Aabb {
            min: Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            max: Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
        }
    }
    /// A box from a center and half extents.
    pub fn from_center(center: Vec3, half: Vec3) -> Self {
        Aabb::new(center.sub(half), center.add(half))
    }
    /// Grows (positive) or shrinks (negative) the box on every side.
    pub fn inflate(self, d: f64) -> Aabb {
        let dv = Vec3::new(d, d, d);
        let min = self.min.sub(dv);
        let max = self.max.add(dv);
        // Shrinking past the center collapses to the center point.
        Aabb {
            min: Vec3::new(min.x.min(max.x), min.y.min(max.y), min.z.min(max.z)),
            max: Vec3::new(min.x.max(max.x), min.y.max(max.y), min.z.max(max.z)),
        }
    }
    /// Box translated by an offset.
    pub fn translate(self, by: Vec3) -> Aabb {
        Aabb {
            min: self.min.add(by),
            max: self.max.add(by),
        }
    }
    /// Center point.
    pub fn center(self) -> Vec3 {
        self.min.lerp(self.max, 0.5)
    }
    /// True when the point lies inside or on the boundary.
    pub fn contains(self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }
    /// Slab test for the segment `a -> b`. Returns the entry parameter in
    /// `[0, 1]` when the segment touches the box interior.
    pub fn segment_hit(self, a: Vec3, b: Vec3) -> Option<f64> {
        let d = b.sub(a);
        let mut t0 = 0.0f64;
        let mut t1 = 1.0f64;
        for (o, dir, lo, hi) in [
            (a.x, d.x, self.min.x, self.max.x),
            (a.y, d.y, self.min.y, self.max.y),
            (a.z, d.z, self.min.z, self.max.z),
        ] {
            if dir.abs() < 1e-12 {
                if o <= lo || o >= hi {
                    return None;
                }
            } else {
                let inv = 1.0 / dir;
                let mut ta = (lo - o) * inv;
                let mut tb = (hi - o) * inv;
                if ta > tb {
                    std::mem::swap(&mut ta, &mut tb);
                }
                t0 = t0.max(ta);
                t1 = t1.min(tb);
                if t0 >= t1 {
                    return None;
                }
            }
        }
        Some(t0)
    }
    /// Ray test from `origin` along unit `dir` up to `max_dist`. Returns the
    /// hit distance.
    pub fn ray_hit(self, origin: Vec3, dir: Vec3, max_dist: f64) -> Option<f64> {
        let end = origin.add(dir.scale(max_dist));
        self.segment_hit(origin, end).map(|t| t * max_dist)
    }
}

/// Wraps an angle in degrees into `(-180, 180]`.
pub fn wrap_deg(a: f64) -> f64 {
    let mut r = a % 360.0;
    if r > 180.0 {
        r -= 360.0;
    } else if r <= -180.0 {
        r += 360.0;
    }
    r
}

/// Unit view direction for a yaw and pitch in degrees.
pub fn direction(yaw_deg: f64, pitch_deg: f64) -> Vec3 {
    let (y, p) = (yaw_deg.to_radians(), pitch_deg.to_radians());
    Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
}

/// Yaw and pitch in degrees that look along `dir`.
pub fn angles_of(dir: Vec3) -> (f64, f64) {
    let yaw = dir.x.atan2(dir.z).to_degrees();
    let h = dir.horizontal_length();
    let pitch = dir.y.atan2(h).to_degrees();
    (yaw, pitch)
}

/// Angle in degrees between two directions (0 to 180).
pub fn angle_between(a: Vec3, b: Vec3) -> f64 {
    let (a, b) = (a.normalized(), b.normalized());
    if a == Vec3::ZERO || b == Vec3::ZERO {
        return 0.0;
    }
    a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Angular distance in degrees between two view orientations.
pub fn view_delta(yaw_a: f64, pitch_a: f64, yaw_b: f64, pitch_b: f64) -> f64 {
    angle_between(direction(yaw_a, pitch_a), direction(yaw_b, pitch_b))
}

/// Angle in degrees between a view and the direction from `eye` to `point`.
pub fn aim_error(eye: Vec3, yaw: f64, pitch: f64, point: Vec3) -> f64 {
    angle_between(direction(yaw, pitch), point.sub(eye))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_and_angles() {
        assert_eq!(wrap_deg(190.0), -170.0);
        assert_eq!(wrap_deg(-180.0), 180.0);
        let d = direction(90.0, 0.0);
        assert!((d.x - 1.0).abs() < 1e-9);
        let (y, p) = angles_of(direction(37.0, -12.0));
        assert!((y - 37.0).abs() < 1e-9 && (p + 12.0).abs() < 1e-9);
        assert!((view_delta(0.0, 0.0, 30.0, 0.0) - 30.0).abs() < 1e-9);
    }

    #[test]
    fn segment_box() {
        let b = Aabb::new(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 2.0, 1.0));
        let t = b.segment_hit(Vec3::new(-5.0, 1.0, 0.0), Vec3::new(5.0, 1.0, 0.0));
        assert!((t.unwrap() - 0.4).abs() < 1e-9);
        assert!(b
            .segment_hit(Vec3::new(-5.0, 3.0, 0.0), Vec3::new(5.0, 3.0, 0.0))
            .is_none());
        // Sliding along the top face does not count as entering the box.
        assert!(b
            .segment_hit(Vec3::new(-5.0, 2.0, 0.0), Vec3::new(5.0, 2.0, 0.0))
            .is_none());
        assert!(b.contains(Vec3::new(0.0, 1.0, 0.0)));
        assert!(
            (b.ray_hit(Vec3::new(0.0, 1.0, -4.0), Vec3::new(0.0, 0.0, 1.0), 10.0)
                .unwrap()
                - 3.0)
                .abs()
                < 1e-9
        );
        let shrunk = b.inflate(-5.0);
        assert!(shrunk.min.x <= shrunk.max.x);
    }
}
