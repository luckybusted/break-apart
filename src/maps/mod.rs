//! The maps of game mode: hand-made places to explore and destroy.
//!
//! Each map is built in code, one file per map. It's the same every time
//! it's loaded: where a map uses "randomness" (rough cave walls), it comes
//! from `noise`, which gives the same numbers for the same position.

use macroquad::prelude::{Vec2, vec2};

use crate::background::Background;
use crate::material::Material;
use crate::pattern;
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
            Map::Cave => Background::Cave,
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
/// Wood gets planks along the rectangle's long side, lined up with its
/// corner, and stone becomes a brick wall.
fn fill(world: &mut World, (x0, y0): (i32, i32), (x1, y1): (i32, i32), material: Material) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            // The position inside the rectangle.
            let (dx, dy) = (x - x0, y - y0);
            match material {
                Material::Wood if y1 - y0 > x1 - x0 => {
                    world.set_shaded(x, y, material, pattern::planks(dy, dx));
                }
                Material::Wood => world.set_shaded(x, y, material, pattern::planks(dx, dy)),
                Material::Stone => world.set_shaded(x, y, material, pattern::bricks(x, dy)),
                _ => world.set(x, y, material),
            }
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

/// A pack of dynamite, 12 wide and 10 high, standing on the floor below
/// (left, y). On uneven ground it fills the gaps below it.
fn dynamite(world: &mut World, left: i32, y: i32) {
    let bottom = floor_below(world, left + 6, y).y as i32 - 1;
    for dx in 0..12 {
        let mut row = bottom - 9;
        while row <= bottom || world.get(left + dx, row) == Some(Material::Empty) {
            if world.get(left + dx, row) == Some(Material::Empty) {
                let shade = pattern::dynamite(dx, row - bottom + 9);
                world.set_shaded(left + dx, row, Material::Dynamite, shade);
            }
            row += 1;
        }
    }
}

/// The cells of everything that holds together but isn't connected to an
/// edge of the world, so that nothing holds it up.
fn hanging_cells(world: &World) -> Vec<(i32, i32)> {
    let (width, height) = (world.width as i32, world.height as i32);
    let is_structure = |x, y| world.get(x, y).is_some_and(|m| m.is_structure());
    let mut held = vec![false; world.width * world.height];
    // Start at the edges and visit everything connected to them.
    let mut to_visit: Vec<(i32, i32)> = Vec::new();
    to_visit.extend((0..width).flat_map(|x| [(x, 0), (x, height - 1)]));
    to_visit.extend((0..height).flat_map(|y| [(0, y), (width - 1, y)]));
    while let Some((x, y)) = to_visit.pop() {
        if !is_structure(x, y) || held[(y * width + x) as usize] {
            continue;
        }
        held[(y * width + x) as usize] = true;
        // Touching at a corner is enough, as in bodies.rs.
        for dy in -1..=1 {
            for dx in -1..=1 {
                to_visit.push((x + dx, y + dy));
            }
        }
    }
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|&(x, y)| is_structure(x, y) && !held[(y * width + x) as usize])
        .collect()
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

#[cfg(test)]
mod tests;
