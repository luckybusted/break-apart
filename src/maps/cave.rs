//! The cave: solid rock with chambers joined by tunnels. There's a lake in
//! the lowest chamber (with a wooden walkway over it), a pool of water in
//! the big hall, a pool of oil in the chamber on the right, a sandy floor
//! on the left, pockets of sand hidden in ceilings (shoot the rock below
//! them), and old wooden supports in the tunnels.
//!
//! The walls are rough: each chamber and tunnel is a simple shape (an
//! ellipse, a thick line) whose edge is pushed in and out by `noise`.
//!
//! Coordinates are in cells, made for the 1024 x 576 world. y grows downward.

use macroquad::prelude::{Vec2, vec2};

use super::{fill_pool, floor_below, hanging_cells, put_objects};
use crate::material::Material::{Empty, Oil, Sand, Stone, Water, Wood};
use crate::noise::noise;
use crate::objects::Object;
use crate::pattern;
use crate::world::World;

/// A chamber: an ellipse with its middle at (x, y) and radii rx and ry.
struct Chamber {
    x: i32,
    y: i32,
    rx: i32,
    ry: i32,
}

/// A tunnel: a thick line through `points`, `radius` cells around it.
struct Tunnel {
    points: &'static [(i32, i32)],
    radius: i32,
}

/// The chambers. A: where the player starts, B: the big hall (water pool),
/// C: top right (sand in the ceiling), D: right (oil pool), E: the lake at
/// the bottom, F: bottom left (sandy floor).
const A: Chamber = Chamber {
    x: 110,
    y: 120,
    rx: 75,
    ry: 38,
};
const B: Chamber = Chamber {
    x: 370,
    y: 250,
    rx: 120,
    ry: 65,
};
const C: Chamber = Chamber {
    x: 700,
    y: 120,
    rx: 100,
    ry: 42,
};
const D: Chamber = Chamber {
    x: 900,
    y: 360,
    rx: 85,
    ry: 70,
};
const E: Chamber = Chamber {
    x: 590,
    y: 470,
    rx: 150,
    ry: 55,
};
const F: Chamber = Chamber {
    x: 160,
    y: 410,
    rx: 85,
    ry: 60,
};

const TUNNELS: [Tunnel; 6] = [
    // A to B
    Tunnel {
        points: &[(170, 135), (240, 170), (285, 215)],
        radius: 13,
    },
    // B to C
    Tunnel {
        points: &[(470, 215), (560, 160), (620, 130)],
        radius: 12,
    },
    // C to D
    Tunnel {
        points: &[(780, 140), (860, 220), (890, 300)],
        radius: 13,
    },
    // B to F (leaves B high up, above its pool)
    Tunnel {
        points: &[(262, 228), (215, 300), (190, 360)],
        radius: 12,
    },
    // F to E
    Tunnel {
        points: &[(235, 440), (330, 465), (450, 468)],
        radius: 12,
    },
    // D to E (leaves D high up, above its oil)
    Tunnel {
        points: &[(825, 362), (760, 440), (720, 458)],
        radius: 12,
    },
];

/// How far rough edges reach in and out, as a share of the shape's size.
const ROUGHNESS: f32 = 0.3;

/// The seed for the `noise` of the rough edges.
const EDGE_SEED: u32 = 1;

pub fn build(world: &mut World) -> Vec2 {
    let (width, height) = (world.width as i32, world.height as i32);

    // First plan which cells are open (`true`), then write the world in one go.
    let mut open = vec![false; (width * height) as usize];
    for chamber in [A, B, C, D, E, F] {
        carve_chamber(&mut open, width, height, &chamber);
    }
    for tunnel in &TUNNELS {
        for pair in tunnel.points.windows(2) {
            carve_tunnel(&mut open, width, height, pair[0], pair[1], tunnel.radius);
        }
    }
    for y in 0..height {
        for x in 0..width {
            if !open[(y * width + x) as usize] {
                world.set(x, y, Stone);
            }
        }
    }

    // Pools, each filling the bottom of its chamber up to a level.
    fill_pool(world, (B.x, B.y + B.ry - 6), B.y + 40, Water, 20_000);
    fill_pool(world, (D.x, D.y + D.ry - 6), D.y + 40, Oil, 20_000);
    fill_pool(world, (E.x, E.y + E.ry - 6), E.y + 10, Water, 30_000);
    fill_pool(world, (F.x, F.y + F.ry - 6), F.y + 40, Sand, 20_000);

    // Sand hidden in the rock above C and B.
    sand_pocket(world, (660, 68), (22, 9));
    sand_pocket(world, (745, 66), (18, 8));
    sand_pocket(world, (400, 172), (30, 8));

    // A walkway over the lake, and supports in tunnels.
    walkway(world, E.x - 120, E.x + 120, E.y + 6);
    support(world, 230, 165);
    support(world, 545, 172);
    support(world, 340, 462);

    // Digging can leave crumbs of rock hanging in the air: remove them.
    for (x, y) in hanging_cells(world) {
        world.set(x, y, Empty);
    }

    // Things the miners left behind.
    put_objects(world, &[Object::Box], A.x + 35, A.y);
    put_objects(world, &[Object::Tnt], C.x + 30, C.y);
    put_objects(world, &[Object::Barrel], C.x - 20, C.y);
    put_objects(world, &[Object::Tnt], 290, 455);
    put_objects(world, &[Object::Box], E.x - 30, E.y);
    put_objects(world, &[Object::Barrel], E.x + 20, E.y);

    floor_below(world, A.x, A.y)
}

/// How far the rough edge at (x, y) is pushed out (positive) or in
/// (negative), as a share of the shape's size: from -ROUGHNESS/2 to
/// +ROUGHNESS/2.
fn roughness(x: i32, y: i32) -> f32 {
    (noise(x, y, 12, EDGE_SEED) - 0.5) * ROUGHNESS
}

fn carve_chamber(open: &mut [bool], width: i32, height: i32, c: &Chamber) {
    let margin = 1.0 + ROUGHNESS;
    let (reach_x, reach_y) = ((c.rx as f32 * margin) as i32, (c.ry as f32 * margin) as i32);
    for y in (c.y - reach_y).max(0)..=(c.y + reach_y).min(height - 1) {
        for x in (c.x - reach_x).max(0)..=(c.x + reach_x).min(width - 1) {
            let dx = (x - c.x) as f32 / c.rx as f32;
            let dy = (y - c.y) as f32 / c.ry as f32;
            // 1 on the ellipse's edge, less inside it.
            let distance = (dx * dx + dy * dy).sqrt();
            if distance < 1.0 + roughness(x, y) {
                open[(y * width + x) as usize] = true;
            }
        }
    }
}

fn carve_tunnel(
    open: &mut [bool],
    width: i32,
    height: i32,
    from: (i32, i32),
    to: (i32, i32),
    radius: i32,
) {
    let (a, b) = (
        vec2(from.0 as f32, from.1 as f32),
        vec2(to.0 as f32, to.1 as f32),
    );
    let reach = (radius as f32 * (1.0 + ROUGHNESS)) as i32;
    let (min_x, max_x) = (from.0.min(to.0) - reach, from.0.max(to.0) + reach);
    let (min_y, max_y) = (from.1.min(to.1) - reach, from.1.max(to.1) + reach);
    for y in min_y.max(0)..=max_y.min(height - 1) {
        for x in min_x.max(0)..=max_x.min(width - 1) {
            let p = vec2(x as f32, y as f32);
            // The closest point on the line from a to b: how far along it
            // (0 to 1), then the distance to it.
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            let distance = p.distance(a + (b - a) * t) / radius as f32;
            if distance < 1.0 + roughness(x, y) {
                open[(y * width + x) as usize] = true;
            }
        }
    }
}

/// Fills an ellipse of rock with sand, except near open space: at least 2
/// cells of rock stay around it, so it doesn't pour out until someone
/// breaks through.
fn sand_pocket(world: &mut World, (cx, cy): (i32, i32), (rx, ry): (i32, i32)) {
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            let dx = (x - cx) as f32 / rx as f32;
            let dy = (y - cy) as f32 / ry as f32;
            if dx * dx + dy * dy > 1.0 || world.get(x, y) != Some(Stone) {
                continue;
            }
            let near_open = (-2..=2).any(|oy| {
                (-2..=2).any(|ox| {
                    !world
                        .get(x + ox, y + oy)
                        .is_some_and(|m| m == Stone || m == Sand)
                })
            });
            if !near_open {
                world.set(x, y, Sand);
            }
        }
    }
}

/// A wooden walkway over a lake, 4 cells thick, from column `left` to
/// `right` with its top at row y. Posts every 60 cells stand on the lake's
/// bed (through the water), so it's held by the rock.
fn walkway(world: &mut World, left: i32, right: i32, y: i32) {
    for wy in y..y + 4 {
        for wx in left..=right {
            fill_empty(world, wx, wy, pattern::planks(wx - left, wy - y));
        }
    }
    for post_x in (left..=right - 3).step_by(60).chain([right - 3]) {
        for px in post_x..post_x + 4 {
            let mut py = y + 4;
            while world
                .get(px, py)
                .is_some_and(|m| m == Empty || m.is_liquid())
            {
                world.set_shaded(px, py, Wood, pattern::planks(py, px - post_x));
                py += 1;
            }
        }
    }
}

/// An old wooden support in a tunnel, around the open cell (x, y): a beam
/// under the ceiling and two posts down to the floor.
fn support(world: &mut World, x: i32, y: i32) {
    let mut ceiling = y;
    while world.get(x, ceiling - 1) == Some(Empty) {
        ceiling -= 1;
    }
    // The beam: 3 thick, 21 wide, right under the ceiling.
    for by in ceiling..ceiling + 3 {
        for bx in x - 10..=x + 10 {
            fill_empty(world, bx, by, pattern::planks(bx - x, by - ceiling));
        }
    }
    // The posts: 3 wide, from under the beam down to the floor.
    for post_x in [x - 10, x + 8] {
        for px in post_x..post_x + 3 {
            let mut py = ceiling + 3;
            while world.get(px, py) == Some(Empty) {
                world.set_shaded(px, py, Wood, pattern::planks(py, px - post_x));
                py += 1;
            }
        }
    }
}

/// Puts wood with this shade at (x, y) if that cell is empty.
fn fill_empty(world: &mut World, x: i32, y: i32, shade: u8) {
    if world.get(x, y) == Some(Empty) {
        world.set_shaded(x, y, Wood, shade);
    }
}
