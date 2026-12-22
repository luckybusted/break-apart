//! The sky behind the fortress: bands of blue, and two layers of clouds.

use macroquad::prelude::*;

use super::{Layer, paint};
use crate::noise::hash;

/// The sky's color at the top and at the bottom of the world.
const SKY_TOP: [u8; 3] = [70, 130, 215];
const SKY_BOTTOM: [u8; 3] = [240, 245, 250];

/// How many bands of color the sky has.
const BANDS: f32 = 14.0;

/// Where two bands meet, their pixels mix in this pattern (a "Bayer
/// matrix"). Old consoles did this to fake colors they didn't have.
const DITHER: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

/// The clouds' colors: lit from above, in between, and their shadow. The
/// far ones are closer to the sky's blue.
const FAR_COLORS: [[u8; 3]; 3] = [[206, 224, 245], [184, 209, 239], [164, 194, 232]];
const NEAR_COLORS: [[u8; 3]; 3] = [[255, 255, 255], [224, 236, 249], [186, 207, 236]];

const CLOUD_SEED: u32 = 201;

pub(super) fn layers(world_size: Vec2) -> Vec<Layer> {
    let (width, height) = (world_size.x as i32, world_size.y as i32);
    vec![
        Layer {
            image: paint((width, height), |x, y| sky_color(x, y, height)),
            speed: 1.0,
            drift: 0.0,
            repeats: false,
        },
        Layer {
            image: clouds(width + 200, height, 11, 0.55, FAR_COLORS, 1),
            speed: 0.2,
            drift: 1.5,
            repeats: true,
        },
        Layer {
            image: clouds(width + 400, height, 8, 1.0, NEAR_COLORS, 2),
            speed: 0.4,
            drift: 4.0,
            repeats: true,
        },
    ]
}

fn sky_color(x: i32, y: i32, height: i32) -> [u8; 4] {
    let position = y as f32 / height as f32 * BANDS;
    // The last part of each band is mixed with the next one.
    let mix = ((position.fract() - 0.6) / 0.4).max(0.0);
    let dither = (DITHER[y as usize % 4][x as usize % 4] + 0.5) / 16.0;
    let band = position.floor() + if mix > dither { 1.0 } else { 0.0 };
    let t = (band / (BANDS - 1.0)).min(1.0); // 0 at the top, 1 at the bottom
    let blend = |i: usize| {
        let (top, bottom) = (SKY_TOP[i] as f32, SKY_BOTTOM[i] as f32);
        (top + (bottom - top) * t) as u8
    };
    [blend(0), blend(1), blend(2), 255]
}

/// A see-through picture with `count` clouds. It fits together at its left
/// and right edges, so it can repeat.
fn clouds(
    width: i32,
    height: i32,
    count: i32,
    size: f32,
    colors: [[u8; 3]; 3],
    seed: i32,
) -> Image {
    let mut pixels = vec![[0; 4]; (width * height) as usize];
    // A random number for this layer's cloud number `i`.
    let random = |i: i32, what: i32| hash(i * 100 + what, seed, CLOUD_SEED);
    for i in 0..count {
        // Spread out evenly, then moved a bit. Neighbors are at different
        // heights: every third one is high, medium or low.
        let slot = width as f32 / count as f32;
        let middle_x = (i as f32 + 0.2 + 0.6 * random(i, 0)) * slot;
        let base = height as f32 * (0.14 + 0.16 * (i % 3) as f32 + 0.12 * random(i, 1));
        let length = (70.0 + 70.0 * random(i, 2)) * size;

        // A cloud is a row of round puffs, bigger in the middle, cut off
        // flat at the base. Later puffs are in front of earlier ones.
        let puffs = 5 + (random(i, 3) * 4.0) as i32;
        for puff in 0..puffs {
            let along = (puff as f32 + 0.5) / puffs as f32 * 2.0 - 1.0; // -1 to 1
            let bulge = 1.0 - along * along * 0.75;
            let radius = (9.0 + 13.0 * random(i, 10 + puff)) * bulge * size + 2.0;
            let x = middle_x + along * length / 2.0;
            let y = base - radius * (0.2 + 0.5 * random(i, 30 + puff));
            draw_puff(&mut pixels, (width, height), (x, y), radius, base, colors);
        }
    }
    paint((width, height), |x, y| pixels[(y * width + x) as usize])
}

/// One round puff of a cloud: light on top, darker toward the bottom right.
/// Nothing is drawn below row `base`.
fn draw_puff(
    pixels: &mut [[u8; 4]],
    (width, height): (i32, i32),
    (middle_x, middle_y): (f32, f32),
    radius: f32,
    base: f32,
    colors: [[u8; 3]; 3],
) {
    let reach = radius.ceil() as i32;
    for y in middle_y as i32 - reach..=(middle_y as i32 + reach).min(base as i32) {
        for x in middle_x as i32 - reach..=middle_x as i32 + reach {
            let dx = (x as f32 - middle_x) / radius;
            let dy = (y as f32 - middle_y) / radius;
            if dx * dx + dy * dy > 1.0 || y < 0 || y >= height {
                continue;
            }
            // The distance from a point at the puff's top left, where the
            // light falls, so the shadow is a rounded crescent.
            let shadow = (dx + 0.3).powi(2) + (dy + 0.5).powi(2);
            let shade = if y >= base as i32 - 1 || shadow > 1.35 {
                2
            } else if shadow > 0.75 {
                1
            } else {
                0
            };
            let [r, g, b] = colors[shade];
            // What sticks out on one side comes back in on the other.
            pixels[(y * width + x.rem_euclid(width)) as usize] = [r, g, b, 255];
        }
    }
}
