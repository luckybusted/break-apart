//! The materials' patterns: which of its material's colors (see
//! `Material::palette`) a cell gets, by its position. 0 is the darkest
//! color, 5 the lightest.
//!
//! Most cells get their shade once, when they're created, and carry it with
//! them. So a falling plank keeps its grain, and sand mixes when it tumbles.
//! Liquids look up their pattern each time they're drawn instead, so the
//! water flows through its pattern and doesn't turn into colored noise.

use crate::material::Material;
use crate::noise::{hash, noise};

/// Seeds for `hash` and `noise`: a different one for each use, so the
/// patterns don't line up.
const STONE_X: u32 = 101;
const STONE_Y: u32 = 102;
const STONE_SHADE: u32 = 103;
const STONE_BLOTCH: u32 = 104;
const SPECKLE: u32 = 105;
const PLANK: u32 = 106;
const GRAIN: u32 = 107;
const CLUMP: u32 = 108;
const PEBBLE: u32 = 109;
const RIPPLE: u32 = 110;
const DASH: u32 = 111;
const TUFT: u32 = 112;

/// The shade (0 to 5) of a cell of `material` at (x, y).
pub fn shade_at(material: Material, x: i32, y: i32) -> u8 {
    match material {
        Material::Stone => rock(x, y),
        Material::Wood | Material::Ember => planks(x, y),
        Material::Earth => earth(x, y),
        Material::Grass => grass(x, y),
        Material::Sand => sand(x, y),
        Material::Dynamite => dynamite(x, y),
        Material::Water => dashes(x, y, 11),
        Material::Oil => dashes(x, y, 19),
        // Fire, smoke and steam choose their color by how long they still
        // last (see world/look.rs); this just makes neighbors differ.
        _ => (hash(x, y, SPECKLE) * 5.99) as u8,
    }
}

/// Moves a shade lighter (positive) or darker (negative), staying within
/// the 6 colors.
pub fn shift(shade: u8, amount: i8) -> u8 {
    shade.saturating_add_signed(amount).min(5)
}

/// Natural rock: big uneven stones with dark cracks between them, each lit
/// from the top left.
///
/// Every square of a rough grid has one stone, with its middle at a random
/// spot in the square. A cell belongs to the stone whose middle is closest,
/// and where two are about equally close, there's a crack. (This is called
/// Voronoi or cellular noise.)
fn rock(x: i32, y: i32) -> u8 {
    const WIDTH: i32 = 19;
    const HEIGHT: i32 = 13;
    let (square_x, square_y) = (x.div_euclid(WIDTH), y.div_euclid(HEIGHT));
    // The closest stone: (distance, offset from its middle, its square).
    let mut closest = (f32::MAX, (0.0, 0.0), (0, 0));
    let mut second = f32::MAX;
    for sy in square_y - 1..=square_y + 1 {
        for sx in square_x - 1..=square_x + 1 {
            let middle_x = (sx as f32 + 0.1 + 0.8 * hash(sx, sy, STONE_X)) * WIDTH as f32;
            let middle_y = (sy as f32 + 0.1 + 0.8 * hash(sx, sy, STONE_Y)) * HEIGHT as f32;
            // Height counts more, so stones are wider than high.
            let (dx, dy) = (x as f32 - middle_x, (y as f32 - middle_y) * 1.4);
            let distance = (dx * dx + dy * dy).sqrt();
            if distance < closest.0 {
                second = closest.0;
                closest = (distance, (dx, dy), (sx, sy));
            } else if distance < second {
                second = distance;
            }
        }
    }
    let (distance, (dx, dy), (sx, sy)) = closest;
    let to_edge = second - distance;

    // Some areas of the rock are darker than others. Measured at the stone's
    // square, so a whole stone is either dark or light.
    let blotch = noise(sx * WIDTH, sy * HEIGHT, 45, STONE_BLOTCH);
    let base = if blotch + 0.3 * hash(sx, sy, STONE_SHADE) < 0.6 {
        1
    } else {
        2
    };
    if to_edge < 1.4 {
        return base - 1; // a crack
    }
    if to_edge < 4.0 && dx + dy < -4.0 {
        return base + 1; // the lit edge
    }
    // A few marks on the stone's face.
    match hash(x.div_euclid(2), y, SPECKLE) {
        h if h < 0.03 => base - 1,
        h if h > 0.98 => base + 1,
        _ => base,
    }
}

/// A brick wall: rows of bricks, every other row shifted by half a brick.
pub fn bricks(x: i32, y: i32) -> u8 {
    const WIDTH: i32 = 12;
    const HEIGHT: i32 = 5;
    let row = y.div_euclid(HEIGHT);
    let shifted = x + (row % 2) * WIDTH / 2;
    let (in_x, in_y) = (shifted.rem_euclid(WIDTH), y.rem_euclid(HEIGHT));
    if in_x == WIDTH - 1 || in_y == HEIGHT - 1 {
        return 1; // the gap between bricks
    }
    let brick = hash(shifted.div_euclid(WIDTH), row, STONE_SHADE);
    let base = if brick < 0.35 { 2 } else { 3 };
    if in_y == 0 || in_x == 0 {
        base + 1
    } else {
        base
    }
}

/// Wooden planks, 6 cells wide. `along` is the position along the planks,
/// `across` the position across them, so the caller chooses which way they
/// run: `planks(x, y)` lie flat, `planks(y, x)` stand upright.
pub fn planks(along: i32, across: i32) -> u8 {
    const WIDTH: i32 = 6;
    const LENGTH: i32 = 38;
    let plank = across.div_euclid(WIDTH);
    let in_across = across.rem_euclid(WIDTH);
    // Each row of planks starts somewhere else, so the ends don't line up.
    let shifted = along + (hash(plank, 0, PLANK) * LENGTH as f32) as i32;
    let in_along = shifted.rem_euclid(LENGTH);
    if in_across == WIDTH - 1 || in_along == LENGTH - 1 {
        return 1; // the gap between planks
    }
    // A nail at each end of the plank.
    if in_across == 2 && (in_along == 2 || in_along == LENGTH - 4) {
        return 0;
    }
    let base = if hash(plank, shifted.div_euclid(LENGTH), PLANK) < 0.4 {
        2
    } else {
        3
    };
    if in_across == 0 {
        return base + 1;
    }
    // The grain: darker streaks along the plank.
    let streak = hash((shifted + across * 5).div_euclid(7), across, GRAIN);
    if streak < 0.35 { base - 1 } else { base }
}

/// Earth: soft clumps in three browns, with a few pebbles and dark holes.
fn earth(x: i32, y: i32) -> u8 {
    // Pebbles: in some squares of a grid there's one, 3 x 2 cells big.
    const SQUARE: i32 = 11;
    let (sx, sy) = (x.div_euclid(SQUARE), y.div_euclid(SQUARE));
    let kind = hash(sx, sy, PEBBLE);
    if kind < 0.4 {
        let room = (SQUARE - 3) as f32;
        let px = x.rem_euclid(SQUARE) - (hash(sx, sy, PEBBLE + 100) * room) as i32;
        let py = y.rem_euclid(SQUARE) - (hash(sx, sy, PEBBLE + 200) * room) as i32;
        if (0..3).contains(&px) && (0..2).contains(&py) {
            return match (kind < 0.25, py) {
                (true, 0) => 5, // a pebble, lit from above
                (true, _) => 4,
                (false, _) => 0, // a little hole
            };
        }
    }
    let clumps = noise(x, y * 3 / 2, 7, CLUMP) * 0.75 + hash(x, y, CLUMP) * 0.25;
    match clumps {
        c if c < 0.36 => 1,
        c if c < 0.62 => 2,
        _ => 3,
    }
}

/// Grass: upright blades, each column in its own green.
fn grass(x: i32, y: i32) -> u8 {
    let column = hash(x, 0, TUFT);
    let speckle = hash(x, y, TUFT);
    1 + (column * 2.0 + speckle * 1.2) as u8
}

/// Dynamite: red sticks side by side, with a strip of paper around them.
pub fn dynamite(x: i32, y: i32) -> u8 {
    if (4..=5).contains(&y.rem_euclid(10)) {
        return 5; // the paper
    }
    [4, 3, 2, 1][x.rem_euclid(4) as usize]
}

/// Whether a blade of grass sticks out above the grass in column x. It's
/// only drawn (see world/look.rs), so nothing collides with it.
pub fn has_blade(x: i32) -> bool {
    hash(x, 1, TUFT) < 0.45
}

/// Sand: wavy ripples, with single lighter and darker grains.
fn sand(x: i32, y: i32) -> u8 {
    match hash(x, y, SPECKLE) {
        h if h < 0.08 => return 1,
        h if h > 0.93 => return 4,
        _ => {}
    }
    let wave = noise(x, 0, 13, RIPPLE) * 7.0 + noise(x, y, 17, RIPPLE) * 5.0;
    if (y as f32 + wave).rem_euclid(6.0) < 2.0 {
        2
    } else {
        3
    }
}

/// Liquids: calm, with short lighter and darker dashes lying flat.
/// `spacing` is the room for each dash.
fn dashes(x: i32, y: i32, spacing: i32) -> u8 {
    // Shift each row by a random amount, so the dashes don't form columns.
    let shifted = x + (hash(0, y, DASH) * 1000.0) as i32;
    let chance = hash(shifted.div_euclid(spacing), y, DASH);
    let length = 3 + (chance * 1000.0) as i32 % (spacing - 3);
    if shifted.rem_euclid(spacing) >= length {
        return 2;
    }
    match chance {
        c if c < 0.12 => 3,
        c if c > 0.88 => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_stays_within_the_palette_and_uses_several_colors() {
        // Around (0, 0), so negative positions are checked too.
        let shades = |pattern: &dyn Fn(i32, i32) -> u8| {
            let mut used = [false; 6];
            for y in -100..100 {
                for x in -100..100 {
                    used[pattern(x, y) as usize] = true; // crashes above 5
                }
            }
            used.iter().filter(|&&u| u).count()
        };
        for material in Material::PICKER {
            let count = shades(&|x, y| shade_at(material, x, y));
            assert!(count >= 3, "{material:?} uses only {count} colors");
        }
        assert!(shades(&bricks) >= 3);
    }
}
