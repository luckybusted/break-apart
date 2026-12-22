//! What the player looks like: a miner with a helmet lamp and a jetpack,
//! drawn as pixel art.
//!
//! The pictures are written as text: one letter per pixel, and `color` says
//! which letter is which color. The figure faces right; for facing left it's
//! mirrored. The upper body is always the same, the legs change with the
//! pose, and the weapon is turned toward the aim.

use macroquad::prelude::{Vec2, vec2};

use crate::weapons::Weapon;

/// What the player is doing, for choosing the legs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pose {
    Stand,
    /// Running (or kicking, in water): which of the 4 pictures of a stride.
    Run(usize),
    /// In the air, moving up or down.
    Rise,
    Fall,
    /// Using the jetpack.
    Fly,
}

/// Everything that decides how the player looks right now.
pub struct Look {
    pub pose: Pose,
    pub blinking: bool,
    /// -1 when facing left, 1 when facing right.
    pub facing: f32,
    /// Where the weapon points (length 1).
    pub aim: Vec2,
    pub weapon: Weapon,
}

/// Head, body and backpack: the upper 8 of the figure's 12 rows. The
/// collision box is the middle 5 columns; the rest sticks out a bit.
const BODY: [&str; 8] = [
    "...hHHH..",
    "..hHHHHW.",
    "..hhhhhhh",
    "..Ssses..",
    "...Ssss..",
    "PPtTTTt..",
    "PpdtTTt..",
    "ppdbbbb..",
];

/// The row and column of the eye in `BODY`.
const EYE: (usize, usize) = (3, 5);

const STAND: [&str; 4] = [
    "..kk.ll..", //
    "..kk.ll..",
    "..kk.ll..",
    "..rr.BBB.",
];
const RUN: [[&str; 4]; 4] = [
    [
        "...kll...", //
        "..kk.ll..",
        ".rk...ll.",
        ".r....BB.",
    ],
    [
        "...ll....", //
        "...lkk...",
        "...l.rr..",
        "...BB....",
    ],
    [
        "...lkk...", //
        "..ll.kk..",
        ".Bl...kk.",
        ".B....rr.",
    ],
    [
        "...kk....", //
        "...kll...",
        "...k.BB..",
        "...rr....",
    ],
];
const RISE: [&str; 4] = [
    "..kkll...", //
    "..kk.ll..",
    "..rr.BB..",
    ".........",
];
const FALL: [&str; 4] = [
    "..kkll...", //
    ".kk..ll..",
    ".rr...ll.",
    "......BB.",
];
const FLY: [&str; 4] = [
    "..kkll...", //
    "..kkll...",
    "..k.ll...",
    ".rr.BB...",
];

/// The weapons, with the hands holding them, pointing right. The shoulder
/// is at `GRIP`, and the barrel ends 6 pixels to the right of it.
const GUN: [&str; 3] = [
    "...g.g.", //
    "tdaGGGG", "..dagg.",
];
const FLAMETHROWER: [&str; 3] = [
    "...oOo.", //
    "tdaOOgG", "..dRRR.",
];
const WATER_HOSE: [&str; 3] = [
    "..cCCc.", //
    "tdaCCgG", "..dcc..",
];
const GRENADE: [&str; 3] = [
    "...g...", //
    "tdaNn..", "...nn..",
];
/// The point in the weapon pictures (column, row) that sits on the shoulder.
/// It's the middle of a pixel: on an edge between two, tiny rounding errors
/// would decide which one is drawn.
const GRIP: Vec2 = vec2(1.5, 1.5);

/// How high the shoulder is above the feet. It's the middle of a pixel, so
/// a weapon aimed straight ahead isn't distorted.
pub const SHOULDER_HEIGHT: f32 = 5.5;

fn color(letter: u8) -> [u8; 3] {
    // `b'h'` is the letter h as a byte (a number).
    match letter {
        // Helmet (dark, light) and its lamp
        b'h' => [206, 128, 44],
        b'H' => [248, 190, 76],
        b'W' => [255, 246, 196],
        // Skin and eye
        b'S' => [204, 144, 112],
        b's' => [240, 198, 156],
        b'e' => [34, 26, 44],
        // Suit, from dark to light, and belt
        b'd' => [32, 98, 110],
        b't' => [48, 150, 142],
        b'T' => [92, 206, 174],
        b'b' => [108, 68, 48],
        // Jetpack
        b'p' => [92, 96, 120],
        b'P' => [158, 166, 184],
        // Trousers and boots: the far leg is darker than the near one
        b'k' => [48, 50, 82],
        b'l' => [76, 82, 124],
        b'r' => [84, 50, 40],
        b'B' => [138, 88, 54],
        // Hands, and weapons: metal, flamethrower, water hose, grenade
        b'a' => [240, 198, 156],
        b'g' => [104, 108, 128],
        b'G' => [190, 196, 210],
        b'o' => [190, 84, 36],
        b'O' => [244, 136, 48],
        b'R' => [176, 44, 44],
        b'c' => [40, 92, 178],
        b'C' => [88, 158, 240],
        b'n' => [62, 98, 58],
        b'N' => [118, 160, 84],
        _ => panic!("no color for {:?}", letter as char),
    }
}

/// The figure's pixels as (x, y, color). x is counted from the column of the
/// player's middle, y is the row above the feet (0 is the lowest). Later
/// pixels are in front of earlier ones.
pub fn pixels(look: &Look) -> Vec<(i32, i32, [u8; 3])> {
    let legs = match look.pose {
        Pose::Stand => &STAND,
        Pose::Run(step) => &RUN[step % RUN.len()],
        Pose::Rise => &RISE,
        Pose::Fall => &FALL,
        Pose::Fly => &FLY,
    };
    let mut pixels = Vec::new();
    for (row, line) in BODY.iter().chain(legs).enumerate() {
        for (column, letter) in line.bytes().enumerate() {
            if letter == b'.' {
                continue;
            }
            let closed_eye = look.blinking && (row, column) == EYE;
            let letter = if closed_eye { b'S' } else { letter };
            let x = (column as i32 - 4) * look.facing as i32;
            pixels.push((x, 11 - row as i32, color(letter)));
        }
    }
    add_weapon(&mut pixels, look);
    pixels
}

/// Adds the weapon, turned toward the aim. It goes through the pixels around
/// the shoulder and looks up which pixel of the picture lands there, so the
/// turned weapon has no holes and stays on the figure's pixel grid.
fn add_weapon(pixels: &mut Vec<(i32, i32, [u8; 3])>, look: &Look) {
    let picture = match look.weapon {
        Weapon::Gun => &GUN,
        Weapon::Flamethrower => &FLAMETHROWER,
        Weapon::WaterHose => &WATER_HOSE,
        Weapon::Grenade => &GRENADE,
    };
    let reach = 8;
    let shoulder_row = SHOULDER_HEIGHT as i32;
    for up in -reach..=reach {
        for x in -reach..=reach {
            // From the shoulder to this pixel (y grows downward here).
            let offset = vec2(x as f32, -up as f32);
            let along = offset.dot(look.aim);
            // Mirrored when facing left, so the weapon isn't upside down.
            let across = look.aim.perp_dot(offset) * look.facing;
            let spot = (vec2(along, across) + GRIP).floor();
            if spot.x < 0.0 || spot.y < 0.0 {
                continue;
            }
            // `get` gives `None` outside the picture instead of crashing.
            let letter = picture
                .get(spot.y as usize)
                .and_then(|line| line.as_bytes().get(spot.x as usize));
            if let Some(&letter) = letter
                && letter != b'.'
            {
                pixels.push((x, shoulder_row + up, color(letter)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSES: [Pose; 8] = [
        Pose::Stand,
        Pose::Run(0),
        Pose::Run(1),
        Pose::Run(2),
        Pose::Run(3),
        Pose::Rise,
        Pose::Fall,
        Pose::Fly,
    ];

    fn look(pose: Pose, weapon: Weapon, angle: f32) -> Look {
        let aim = Vec2::from_angle(angle);
        Look {
            pose,
            blinking: false,
            facing: if aim.x < 0.0 { -1.0 } else { 1.0 },
            aim,
            weapon,
        }
    }

    /// Also finds typos: a letter without a color crashes.
    #[test]
    fn every_picture_is_complete() {
        for line in BODY.iter().chain(RUN.iter().flatten()) {
            assert_eq!(line.len(), 9, "{line}");
        }
        for pose in POSES {
            for weapon in Weapon::ALL {
                for angle in 0..16 {
                    let pixels = pixels(&look(pose, weapon, angle as f32 * 0.4));
                    assert!(pixels.len() > 60);
                }
            }
        }
    }

    #[test]
    fn facing_left_mirrors_the_figure() {
        let right = pixels(&look(Pose::Stand, Weapon::Gun, 0.0));
        let left = pixels(&look(Pose::Stand, Weapon::Gun, std::f32::consts::PI));
        for pixel in &right {
            let mirrored = (-pixel.0, pixel.1, pixel.2);
            assert!(left.contains(&mirrored), "{pixel:?}");
        }
    }

    /// Not a real test: saves a picture of all poses and weapons to
    /// `target/figure.png`. Run with `cargo test save_figure -- --ignored`.
    #[test]
    #[ignore]
    fn save_figure_picture() {
        use macroquad::prelude::{Color, Image};
        const CELL: i32 = 22;
        let background = Color::from_rgba(120, 165, 225, 255);
        let mut image = Image::gen_image_color(8 * CELL as u16, 5 * CELL as u16, background);
        // Upside down, because `export_png` saves the rows bottom-up.
        let mut draw = |column: i32, row: i32, look: &Look| {
            for (x, y, [r, g, b]) in pixels(look) {
                let px = column * CELL + CELL / 2 + x;
                let py = (4 - row) * CELL + 4 + y;
                image.set_pixel(px as u32, py as u32, Color::from_rgba(r, g, b, 255));
            }
        };
        for (i, pose) in POSES.into_iter().enumerate() {
            draw(i as i32, 0, &look(pose, Weapon::Gun, 0.0));
        }
        for (row, weapon) in Weapon::ALL.into_iter().enumerate() {
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::TAU / 8.0 + 0.01;
                draw(i, row as i32 + 1, &look(Pose::Stand, weapon, angle));
            }
        }
        image.export_png(concat!(env!("CARGO_MANIFEST_DIR"), "/target/figure.png"));
    }
}
