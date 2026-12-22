//! The cave's background: a dim rock wall with openings and dripstones, and
//! behind it an even darker wall far away. Both use the same rock pattern
//! as the world's stone, in much darker colors, so it's clear what's solid.

use macroquad::prelude::*;

use super::{Layer, covering_size, paint};
use crate::material::Material;
use crate::noise::{hash, noise};
use crate::pattern;

/// The walls' colors, from dark to light, for the pattern's shades 0 to 3.
const FAR_COLORS: [[u8; 3]; 4] = [[7, 6, 13], [10, 9, 18], [13, 12, 23], [17, 16, 29]];
const NEAR_COLORS: [[u8; 3]; 4] = [[20, 18, 32], [30, 28, 45], [39, 36, 56], [54, 51, 74]];

const FAR_SPEED: f32 = 0.35;
const NEAR_SPEED: f32 = 0.65;

/// Dripstones: at most one in each strip this wide.
const DRIP_SPACING: i32 = 9;
const DRIP_CHANCE: f32 = 0.6;

const OPENING_SEED: u32 = 211;
const EDGE_SEED: u32 = 212;
const DRIP_SEED: u32 = 213;

pub(super) fn layers(world_size: Vec2) -> Vec<Layer> {
    let far_size = covering_size(world_size, FAR_SPEED);
    let far = paint(far_size, |x, y| rock_color(x, y, 0, FAR_COLORS));

    let near_size = covering_size(world_size, NEAR_SPEED);
    let (width, height) = near_size;
    let solid = near_wall(width, height);
    // Outside the picture counts as solid.
    let is_solid = |x: i32, y: i32| y < 0 || y >= height || solid[(y * width + x) as usize];
    let near = paint(near_size, |x, y| {
        if !is_solid(x, y) {
            return [0; 4]; // an opening: the far wall shows
        }
        // Lit from above, like the world.
        let light = if !is_solid(x, y - 1) {
            2
        } else if !is_solid(x, y + 1) {
            -1
        } else {
            0
        };
        rock_color(x + 5000, y, light, NEAR_COLORS)
    });

    let layer = |image, speed| Layer {
        image,
        speed,
        drift: 0.0,
        repeats: false,
    };
    vec![layer(far, FAR_SPEED), layer(near, NEAR_SPEED)]
}

fn rock_color(x: i32, y: i32, light: i8, colors: [[u8; 3]; 4]) -> [u8; 4] {
    let shade = pattern::shift(pattern::shade_at(Material::Stone, x, y), light);
    let [r, g, b] = colors[shade.min(3) as usize];
    [r, g, b, 255]
}

/// Which cells of the near wall are rock (`true`), row by row: a wall with
/// big ragged openings, and dripstones at their ceilings and floors.
fn near_wall(width: i32, height: i32) -> Vec<bool> {
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let mut solid = vec![false; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            // Stretched, so the openings are wider than high.
            let shape = noise(x * 2 / 3, y, 48, OPENING_SEED);
            let ragged = noise(x, y, 9, EDGE_SEED) * 0.14;
            solid[index(x, y)] = shape + ragged > 0.54;
        }
    }

    let wall = solid.clone(); // dripstones only grow on the wall itself
    for strip in 0..width / DRIP_SPACING {
        let middle = strip * DRIP_SPACING + DRIP_SPACING / 2;
        for y in 1..height {
            let (above, here) = (wall[index(middle, y - 1)], wall[index(middle, y)]);
            if above == here || hash(strip, y, DRIP_SEED) > DRIP_CHANCE {
                continue;
            }
            // Hanging from a ceiling (long), or standing on a floor (short).
            let (direction, longest) = if above { (1, 26.0) } else { (-1, 14.0) };
            let length = 5 + (hash(strip, y, DRIP_SEED + 1) * longest) as i32;
            // From a few cells inside the rock, so a sloped edge leaves no gap.
            for step in -4..length {
                let dy = y + step * direction;
                // Up to 3 cells to each side at the wall, 0 at the tip.
                let half = (3 * (length - step.max(0)) / length).min(3);
                for x in (middle - half).max(0)..=(middle + half).min(width - 1) {
                    if (0..height).contains(&dy) {
                        solid[index(x, dy)] = true;
                    }
                }
            }
        }
    }
    solid
}
