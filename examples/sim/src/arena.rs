//! The simulated arena: a 64 x 64 m point symmetric map with walls, tall and
//! low crates, corridors and a sight blocking hedge, plus a navigation grid,
//! spawn points, objective zones and the common angles good players pre aim.

use valkyr_core::{Aabb, Vec3, World};

/// Half size of the arena in meters.
pub const HALF: f64 = 32.0;
/// Navigation cell size in meters.
const CELL: f64 = 1.0;
/// Cells per side.
const N: usize = (2.0 * HALF / CELL) as usize;
/// Player radius used for navigation clearance.
pub const PLAYER_RADIUS: f64 = 0.45;

/// Level geometry plus navigation data.
#[derive(Clone, Debug)]
pub struct Arena {
    /// Geometry handed to the engine.
    pub world: World,
    blocked: Vec<bool>,
    /// Spawn points per team (index 0 is team 1).
    pub spawns: [Vec<Vec3>; 2],
    /// Points players walk to.
    pub zones: Vec<Vec3>,
    /// Corners worth pre aiming, at head height.
    pub angles: Vec<Vec3>,
}

fn boxed(x0: f64, x1: f64, z0: f64, z1: f64, h: f64) -> Aabb {
    Aabb::new(Vec3::new(x0, 0.0, z0), Vec3::new(x1, h, z1))
}

fn mirrored(b: Aabb) -> Aabb {
    Aabb::new(
        Vec3::new(-b.min.x, b.min.y, -b.min.z),
        Vec3::new(-b.max.x, b.max.y, -b.max.z),
    )
}

impl Default for Arena {
    fn default() -> Self {
        Arena::new()
    }
}

impl Arena {
    /// Builds the arena.
    pub fn new() -> Self {
        let mut colliders = vec![
            // Outer walls.
            boxed(-HALF - 1.0, HALF + 1.0, HALF, HALF + 1.0, 5.0),
            boxed(-HALF - 1.0, HALF + 1.0, -HALF - 1.0, -HALF, 5.0),
            boxed(-HALF - 1.0, -HALF, -HALF, HALF, 5.0),
            boxed(HALF, HALF + 1.0, -HALF, HALF, 5.0),
            // Central pillar.
            boxed(-3.0, 3.0, -1.5, 1.5, 3.0),
        ];
        let half_set = [
            // Long lane separator.
            boxed(-14.0, 2.0, 8.0, 9.0, 3.5),
            // Tall crate near mid.
            boxed(-10.0, -8.0, -4.0, -2.0, 2.2),
            // Low crate (can be seen over, not walked through).
            boxed(-18.0, -16.5, 2.0, 3.5, 1.0),
            // West south wall.
            boxed(-22.0, -21.0, -20.0, -8.0, 3.5),
            // Tall crates near spawn.
            boxed(-24.0, -22.5, 10.0, 11.5, 2.2),
            // Corridor wall.
            boxed(-2.0, 10.0, -16.0, -15.0, 3.5),
            // Box by the lane.
            boxed(-14.0, -12.0, 3.0, 5.0, 2.2),
            // Spawn cover.
            boxed(-30.0, -26.0, -2.0, -1.0, 3.0),
            // Stacked crates in the south west.
            boxed(-12.0, -10.0, -24.0, -22.0, 2.2),
            boxed(-28.0, -26.5, -26.0, -24.5, 1.0),
            // North west room walls.
            boxed(-26.0, -18.0, 20.0, 21.0, 3.5),
            boxed(-18.0, -17.0, 21.0, 27.0, 3.5),
        ];
        for b in half_set {
            colliders.push(b);
            colliders.push(mirrored(b));
        }
        let hedge = boxed(-6.0, -5.0, -24.0, -18.0, 2.5);
        let occluders = vec![hedge, mirrored(hedge)];
        let world = World {
            colliders,
            occluders,
            floor_y: Some(0.0),
        };
        let mut arena = Arena {
            world,
            blocked: vec![false; N * N],
            spawns: [Vec::new(), Vec::new()],
            zones: Vec::new(),
            angles: Vec::new(),
        };
        for i in 0..N {
            for j in 0..N {
                let p = arena.cell_center(i, j);
                arena.blocked[i * N + j] = arena.blocked_at(p, PLAYER_RADIUS + 0.1);
            }
        }
        let spawn1 = [
            (-28.0, -12.0),
            (-29.0, -6.0),
            (-28.0, 3.0),
            (-29.0, 8.0),
            (-27.0, 14.0),
            (-25.0, -16.0),
        ];
        for (x, z) in spawn1 {
            let p = Vec3::new(x, 0.0, z);
            assert!(!arena.blocked_at(p, PLAYER_RADIUS + 0.2), "spawn {:?}", p);
            arena.spawns[0].push(p);
            arena.spawns[1].push(Vec3::new(-x, 0.0, -z));
        }
        let zones = [
            (0.0, 22.0),
            (-6.0, 5.0),
            (-15.0, -12.0),
            (-15.0, 14.0),
            (-6.0, 12.0),
            (-4.0, -8.0),
            (-22.0, 24.0),
            (-16.0, -26.0),
            (8.0, -10.0),
            (-8.0, 26.0),
        ];
        for (x, z) in zones {
            for p in [Vec3::new(x, 0.0, z), Vec3::new(-x, 0.0, -z)] {
                if !arena.blocked_at(p, PLAYER_RADIUS + 0.2) {
                    arena.zones.push(p);
                }
            }
        }
        // Corners of tall boxes, pushed out diagonally, at head height.
        let mut angles = Vec::new();
        for c in &arena.world.colliders {
            if c.max.y < 1.7 || (c.max.x - c.min.x) > 30.0 || (c.max.z - c.min.z) > 30.0 {
                continue;
            }
            for (x, sx) in [(c.min.x, -1.0), (c.max.x, 1.0)] {
                for (z, sz) in [(c.min.z, -1.0), (c.max.z, 1.0)] {
                    let p = Vec3::new(x + sx * 0.6, 1.6, z + sz * 0.6);
                    if p.x.abs() < HALF - 1.0
                        && p.z.abs() < HALF - 1.0
                        && !arena.blocked_at(Vec3::new(p.x, 0.0, p.z), 0.2)
                    {
                        angles.push(p);
                    }
                }
            }
        }
        arena.angles = angles;
        arena
    }

    fn cell_center(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(
            -HALF + (i as f64 + 0.5) * CELL,
            0.0,
            -HALF + (j as f64 + 0.5) * CELL,
        )
    }

    fn cell_of(&self, p: Vec3) -> (usize, usize) {
        let i = ((p.x + HALF) / CELL).floor().clamp(0.0, (N - 1) as f64) as usize;
        let j = ((p.z + HALF) / CELL).floor().clamp(0.0, (N - 1) as f64) as usize;
        (i, j)
    }

    /// True when a disc of radius `r` at `p` overlaps a collider footprint.
    pub fn blocked_at(&self, p: Vec3, r: f64) -> bool {
        self.world.colliders.iter().any(|c| {
            p.x > c.min.x - r && p.x < c.max.x + r && p.z > c.min.z - r && p.z < c.max.z + r
        })
    }

    /// True when walking the straight segment keeps clearance `r`.
    pub fn walkable(&self, a: Vec3, b: Vec3, r: f64) -> bool {
        let lift = Vec3::new(0.0, 0.5, 0.0);
        !self.world.colliders.iter().any(|c| {
            let inflated = Aabb::new(
                Vec3::new(c.min.x - r, -1.0, c.min.z - r),
                Vec3::new(c.max.x + r, c.max.y.max(2.0), c.max.z + r),
            );
            inflated.segment_hit(a.add(lift), b.add(lift)).is_some()
                || inflated.contains(b.add(lift))
        })
    }

    /// Straight line sight between two points (colliders and occluders).
    pub fn line_of_sight(&self, a: Vec3, b: Vec3) -> bool {
        self.world.line_of_sight(a, b)
    }

    /// A free cell near `p`.
    pub fn nearest_free(&self, p: Vec3) -> Vec3 {
        let (ci, cj) = self.cell_of(p);
        for r in 0..N as i64 {
            for di in -r..=r {
                for dj in -r..=r {
                    if di.abs() != r && dj.abs() != r {
                        continue;
                    }
                    let (i, j) = (ci as i64 + di, cj as i64 + dj);
                    if i < 0 || j < 0 || i >= N as i64 || j >= N as i64 {
                        continue;
                    }
                    if !self.blocked[i as usize * N + j as usize] {
                        return self.cell_center(i as usize, j as usize);
                    }
                }
            }
        }
        p
    }

    /// Smoothed path of waypoints from `from` to `to` (excluding `from`).
    pub fn path(&self, from: Vec3, to: Vec3) -> Vec<Vec3> {
        let start = self.cell_of(from);
        let goal_p = self.nearest_free(to);
        let goal = self.cell_of(goal_p);
        let idx = |c: (usize, usize)| c.0 * N + c.1;
        let mut prev = vec![usize::MAX; N * N];
        let mut queue = std::collections::VecDeque::new();
        prev[idx(start)] = idx(start);
        queue.push_back(start);
        let mut found = false;
        while let Some((i, j)) = queue.pop_front() {
            if (i, j) == goal {
                found = true;
                break;
            }
            for (di, dj) in [
                (1i64, 0i64),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
            ] {
                let (ni, nj) = (i as i64 + di, j as i64 + dj);
                if ni < 0 || nj < 0 || ni >= N as i64 || nj >= N as i64 {
                    continue;
                }
                let (ni, nj) = (ni as usize, nj as usize);
                if self.blocked[ni * N + nj] || prev[ni * N + nj] != usize::MAX {
                    continue;
                }
                if di != 0 && dj != 0 && (self.blocked[ni * N + j] || self.blocked[i * N + nj]) {
                    continue;
                }
                prev[ni * N + nj] = idx((i, j));
                queue.push_back((ni, nj));
            }
        }
        if !found {
            return Vec::new();
        }
        let mut cells = Vec::new();
        let mut c = idx(goal);
        while c != idx(start) {
            cells.push(self.cell_center(c / N, c % N));
            c = prev[c];
        }
        cells.reverse();
        if let Some(last) = cells.last_mut() {
            *last = goal_p;
        }
        // String pulling: skip waypoints that are directly walkable.
        let mut out = Vec::new();
        let mut cur = from;
        let mut k = 0;
        while k < cells.len() {
            let mut far = k;
            for m in (k..cells.len()).rev() {
                if self.walkable(cur, cells[m], PLAYER_RADIUS) {
                    far = m;
                    break;
                }
            }
            out.push(cells[far]);
            cur = cells[far];
            k = far + 1;
        }
        out
    }

    /// Top down rectangles of colliders `[x0, z0, x1, z1, height]`.
    pub fn rects(&self) -> Vec<[f64; 5]> {
        self.world
            .colliders
            .iter()
            .map(|c| [c.min.x, c.min.z, c.max.x, c.max.z, c.max.y])
            .collect()
    }

    /// Top down rectangles of occluders.
    pub fn occluder_rects(&self) -> Vec<[f64; 5]> {
        self.world
            .occluders
            .iter()
            .map(|c| [c.min.x, c.min.z, c.max.x, c.max.z, c.max.y])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_avoid_walls() {
        let a = Arena::new();
        assert!(a.zones.len() >= 10);
        assert!(!a.angles.is_empty());
        for s in &a.spawns[0] {
            for z in &a.zones {
                let p = a.path(*s, *z);
                assert!(!p.is_empty(), "{:?} -> {:?}", s, z);
                let mut cur = *s;
                for w in &p {
                    assert!(
                        a.walkable(cur, *w, PLAYER_RADIUS - 0.05),
                        "{:?} {:?}",
                        cur,
                        w
                    );
                    cur = *w;
                }
            }
        }
    }
}
