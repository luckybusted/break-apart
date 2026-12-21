//! The maps of game mode: hand-made places to explore and destroy.
//!
//! Each map is built in code, one file per map. It's the same every time
//! it's loaded: where a map uses "randomness" (rough cave walls), it comes
//! from `noise`, which gives the same numbers for the same position.

use macroquad::prelude::{Vec2, vec2};

use crate::background::Background;
use crate::material::Material;
use crate::world::World;

mod cave;
mod fortress;

/// The maps you can choose in game mode.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Map {
    Cave,
    Fortress,
}

impl Map {
    /// All maps, in the order the map picker shows them.
    pub const ALL: [Map; 2] = [Map::Cave, Map::Fortress];

    pub fn name(self) -> &'static str {
        match self {
            Map::Cave => "Cave",
            Map::Fortress => "Wooden fortress",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Map::Cave => "A dark cave with water, oil and sand",
            Map::Fortress => "A wooden fortress under the open sky",
        }
    }

    pub fn background(self) -> Background {
        match self {
            Map::Cave => Background::Plain([5, 4, 8]),
            Map::Fortress => Background::Sky,
        }
    }

    /// Builds the map into `world`, which must be empty. Returns where the
    /// player starts (the middle of their feet).
    pub fn build(self, world: &mut World) -> Vec2 {
        let spawn = match self {
            Map::Cave => cave::build(world),
            Map::Fortress => fortress::build(world),
        };
        // Building replaced cells of stone (carving tunnels, cutting
        // windows). Those aren't cuts that should make anything fall.
        world.removed_structure.clear();
        spawn
    }
}

/// Fills the rectangle from (x0, y0) to (x1, y1), both corners included.
fn fill(world: &mut World, (x0, y0): (i32, i32), (x1, y1): (i32, i32), material: Material) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            world.set(x, y, material);
        }
    }
}

/// Fills the empty space below row `level` that's connected to (x, y)
/// with `material` (cells touching diagonally count as connected). For
/// liquids this is a pool that's already at rest: every empty cell it could
/// flow into is filled, and its surface is flat. Stops after `max_cells`
/// cells, in case the space is open to much more than intended. Returns
/// how many cells it filled.
fn fill_pool(
    world: &mut World,
    (x, y): (i32, i32),
    level: i32,
    material: Material,
    max_cells: usize,
) -> usize {
    let mut to_visit = vec![(x, y)];
    let mut filled = 0;
    while let Some((x, y)) = to_visit.pop() {
        if filled >= max_cells {
            break;
        }
        if y < level || world.get(x, y) != Some(Material::Empty) {
            continue;
        }
        world.set(x, y, material);
        filled += 1;
        for dy in -1..=1 {
            for dx in -1..=1 {
                to_visit.push((x + dx, y + dy));
            }
        }
    }
    filled
}

/// Where a player standing at column x lands when dropped from row y: the
/// middle of their feet, on top of the first non-empty cell below.
fn floor_below(world: &World, x: i32, y: i32) -> Vec2 {
    let mut floor = y;
    while world.get(x, floor) == Some(Material::Empty) {
        floor += 1;
    }
    vec2(x as f32 + 0.5, floor as f32)
}

/// A number from 0 to 1 that looks random, but is always the same for the
/// same x, y and seed.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    // Multiplying by big odd numbers and mixing the bits scrambles the
    // input. `wrapping_mul` lets the numbers overflow (wrap around), which
    // Rust otherwise reports as an error in debug builds.
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth noise from 0 to 1: a value from `hash` every `size` cells, and
/// smooth blends in between. Neighboring cells get similar values, so it
/// makes blobs instead of salt and pepper. Always the same for the same input.
fn noise(x: i32, y: i32, size: i32, seed: u32) -> f32 {
    // The grid square (x, y) is in, and where in it (0 to 1).
    let (gx, gy) = (x.div_euclid(size), y.div_euclid(size));
    let fx = x.rem_euclid(size) as f32 / size as f32;
    let fy = y.rem_euclid(size) as f32 / size as f32;
    // Smoothstep: blends slowly near the grid points, so there are no
    // visible creases.
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = hash(gx, gy, seed) * (1.0 - sx) + hash(gx + 1, gy, seed) * sx;
    let bottom = hash(gx, gy + 1, seed) * (1.0 - sx) + hash(gx + 1, gy + 1, seed) * sx;
    top * (1.0 - sy) + bottom * sy
}

#[cfg(test)]
mod tests;
