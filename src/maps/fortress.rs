//! The wooden fortress: two towers joined by a hall, with a keep on the
//! roof, standing on a stone foundation on grassy hills under the open sky. A water moat
//! with a drawbridge lies in front of it, and two barrels of oil stand in
//! the hall.
//!
//! All the wood is connected (no door or window cuts a tower or the keep off
//! completely; the tests check this), and it stands on the stone foundation, which
//! is part of the ground. So the fortress stays up until pieces get shot
//! off or burned away (see bodies.rs).
//!
//! Coordinates are in cells, made for the 1024 x 576 world. y grows downward.

use macroquad::prelude::Vec2;

use super::{fill, fill_pool, floor_below, put_objects};
use crate::material::Material::{Earth, Empty, Grass, Oil, Stone, Water, Wood};
use crate::noise::{hash, noise};
use crate::objects::Object;
use crate::world::World;

/// The top of the flat ground the fortress stands on.
const GROUND: i32 = 480;

/// The fortress's foundation: a stone plinth on the ground.
const LEFT: i32 = 400;
const RIGHT: i32 = 879;
const FLOOR: i32 = 470; // the top of the plinth: the fortress's ground floor

/// Thickness of walls, and of floors.
const WALL: i32 = 6;
const PLANK: i32 = 5;

/// The towers: 80 cells wide, at both ends.
const TOWER_WIDTH: i32 = 80;
const TOWER_TOP: i32 = 250;

/// The hall between the towers: its roof, a walkway between the towers,
/// and a gallery halfway up. The towers' floors are at the same heights.
const HALL_ROOF: i32 = 360;
const GALLERY: i32 = 415;

/// The keep standing on the hall's roof, in the middle.
const KEEP_LEFT: i32 = 590;
const KEEP_RIGHT: i32 = 689;
const KEEP_TOP: i32 = 280;

/// The moat in front of the fortress (on the left).
const MOAT_LEFT: i32 = 320;
const MOAT_RIGHT: i32 = 371;
const MOAT_DEPTH: i32 = 34;

/// How deep the earth goes before the rock starts (about: the border is
/// uneven).
const EARTH_DEPTH: i32 = 30;

/// Seeds for the depth of the grass and the earth.
const GRASS_SEED: u32 = 21;
const EARTH_SEED: u32 = 22;

/// Where the player starts (column).
const SPAWN_X: i32 = 150;

pub fn build(world: &mut World) -> Vec2 {
    build_ground(world);
    build_moat(world);

    // The stone foundation, with steps up to the gate.
    fill(world, (LEFT - 4, FLOOR), (RIGHT + 4, GROUND - 1), Stone);
    for (i, step_top) in [477, 475, 472].into_iter().enumerate() {
        let step_left = LEFT - 16 + 4 * i as i32;
        fill(world, (step_left, step_top), (LEFT - 5, GROUND - 1), Stone);
    }

    build_tower(world, LEFT, true);
    build_tower(world, RIGHT - TOWER_WIDTH + 1, false);
    build_hall(world);
    build_keep(world);

    place_objects(world);

    floor_below(world, SPAWN_X, 0)
}

/// The boxes, barrels and TNT standing around.
fn place_objects(world: &mut World) {
    // In front of the moat.
    put_objects(world, &[Object::Barrel], 282, GROUND - 40);
    put_objects(world, &[Object::Box], 297, GROUND - 40);
    // The hall, and the gallery in it.
    put_objects(world, &[Object::Box, Object::Box], 630, FLOOR - 1);
    put_objects(world, &[Object::Box], 645, FLOOR - 1);
    put_objects(world, &[Object::Tnt], 672, FLOOR - 1);
    put_objects(world, &[Object::Barrel], 728, FLOOR - 1);
    put_objects(world, &[Object::Barrel], 741, FLOOR - 1);
    put_objects(world, &[Object::Barrel], 500, GALLERY - 1);
    put_objects(world, &[Object::Box], 520, GALLERY - 1);
    // The right tower: a stack of boxes with TNT on top.
    let stack = [Object::Box, Object::Tnt];
    put_objects(world, &stack, RIGHT - 45, FLOOR - 1);
    // The keep.
    put_objects(world, &[Object::Tnt], KEEP_LEFT + 42, HALL_ROOF - 1);
    put_objects(world, &[Object::Box], KEEP_LEFT + 12, HALL_ROOF - 1);
}

/// Gentle hills of earth on rock, with grass growing on top. They're flat
/// where the fortress and the moat are.
fn build_ground(world: &mut World) {
    let (width, height) = (world.width as i32, world.height as i32);
    for x in 0..width {
        let top = ground_top(x);
        // No grass under the foundation (it starts with the steps).
        let grass_depth = if (LEFT - 16..=RIGHT + 4).contains(&x) {
            0
        } else {
            2 + (hash(x, 0, GRASS_SEED) * 3.0) as i32 // 2 to 4
        };
        let earth_depth = EARTH_DEPTH + (noise(x, 0, 30, EARTH_SEED) * 24.0) as i32 - 12;
        for y in top..height {
            let material = match y - top {
                depth if depth < grass_depth => Grass,
                depth if depth < earth_depth => Earth,
                _ => Stone,
            };
            world.set(x, y, material);
        }
    }
}

/// The top row of the ground in column x.
fn ground_top(x: i32) -> i32 {
    // Hills: two waves added together, fading out toward the flat middle
    // (from the moat to the fortress's right end).
    let flat_from = MOAT_LEFT - 40;
    let flat_to = RIGHT + 40;
    let distance_from_flat = if x < flat_from {
        flat_from - x
    } else if x > flat_to {
        x - flat_to
    } else {
        0
    };
    let fade = (distance_from_flat as f32 / 60.0).min(1.0);
    let x = x as f32;
    let hills = 10.0 * (x / 70.0).sin() + 5.0 * (x / 23.0 + 1.0).sin();
    GROUND - (hills * fade).round() as i32
}

/// The moat: a ditch in the ground, mostly filled with water, with a wooden
/// drawbridge across it.
fn build_moat(world: &mut World) {
    let bottom = GROUND + MOAT_DEPTH;
    fill(world, (MOAT_LEFT, GROUND), (MOAT_RIGHT, bottom), Empty);
    fill_pool(world, (MOAT_LEFT + 5, bottom), GROUND + 6, Water, 5_000);
    // The bridge rests on the ground at both ends.
    fill(
        world,
        (MOAT_LEFT - 6, GROUND - 3),
        (MOAT_RIGHT + 6, GROUND - 1),
        Wood,
    );
}

/// A tower `TOWER_WIDTH` wide starting at column `left`: walls, three
/// floors with a hole each (to fly up through), a roof with battlements,
/// windows, and doors. `outer_is_left` says which side faces outward;
/// the left tower's outer wall has the gate.
///
/// Something must hold the top of the tower: the outer wall in the right
/// tower, and the inner wall in the left one, where the gate cuts the outer
/// one. So the left tower has no door to the hall's roof (fly up from
/// outside, or make a hole).
fn build_tower(world: &mut World, left: i32, outer_is_left: bool) {
    let right = left + TOWER_WIDTH - 1;
    // Walls, from the roof down to the plinth.
    fill(world, (left, TOWER_TOP), (left + WALL - 1, FLOOR - 1), Wood);
    fill(
        world,
        (right - WALL + 1, TOWER_TOP),
        (right, FLOOR - 1),
        Wood,
    );
    // Roof, with battlements on top.
    fill(
        world,
        (left, TOWER_TOP),
        (right, TOWER_TOP + PLANK - 1),
        Wood,
    );
    battlements(world, left, right, TOWER_TOP);

    // Floors, each with a hole on alternating sides.
    let inner_left = left + WALL;
    let inner_right = right - WALL;
    for (i, floor_y) in [GALLERY, HALL_ROOF, 305].into_iter().enumerate() {
        fill(
            world,
            (inner_left, floor_y),
            (inner_right, floor_y + PLANK - 1),
            Wood,
        );
        let hole_x = if i % 2 == 0 {
            inner_left + 6
        } else {
            inner_right - 21
        };
        fill(
            world,
            (hole_x, floor_y),
            (hole_x + 15, floor_y + PLANK - 1),
            Empty,
        );
    }

    let (outer_wall, inner_wall) = if outer_is_left {
        (left, right - WALL + 1)
    } else {
        (right - WALL + 1, left)
    };
    // Windows in the outer wall, one per storey. They only go halfway
    // through the wall, so they don't cut it into pieces.
    let window_x = if outer_is_left {
        outer_wall
    } else {
        outer_wall + WALL / 2
    };
    for window_y in [440, 385, 330, 275] {
        fill(
            world,
            (window_x, window_y),
            (window_x + WALL / 2 - 1, window_y + 11),
            Empty,
        );
    }
    // A door into the hall on the ground floor. The left tower also has the
    // gate and a door onto the gallery, the right one a door onto the
    // hall's roof.
    let mut door_bottoms = vec![FLOOR - 1];
    if outer_is_left {
        fill(
            world,
            (outer_wall, FLOOR - 30),
            (outer_wall + WALL - 1, FLOOR - 1),
            Empty,
        );
        door_bottoms.push(GALLERY - 1);
    } else {
        door_bottoms.push(HALL_ROOF - 1);
    }
    for door_bottom in door_bottoms {
        fill(
            world,
            (inner_wall, door_bottom - 21),
            (inner_wall + WALL - 1, door_bottom),
            Empty,
        );
    }
}

/// The hall between the towers: a roof (the walkway between the towers'
/// doors) held up by two pillars, a gallery on the left, and two wooden
/// barrels full of oil.
fn build_hall(world: &mut World) {
    let left = LEFT + TOWER_WIDTH;
    let right = RIGHT - TOWER_WIDTH;
    fill(
        world,
        (left, HALL_ROOF),
        (right, HALL_ROOF + PLANK - 1),
        Wood,
    );
    for pillar_x in [560, 714] {
        fill(
            world,
            (pillar_x, HALL_ROOF),
            (pillar_x + WALL - 1, FLOOR - 1),
            Wood,
        );
    }
    // The gallery: a floor halfway up, from the left tower to the first
    // pillar.
    fill(world, (left, GALLERY), (560, GALLERY + PLANK - 1), Wood);

    for barrel_x in [600, 760] {
        barrel(world, barrel_x, FLOOR - 1);
    }
}

/// A wooden barrel full of oil, 14 wide and 18 high, with its bottom on
/// row `bottom`.
fn barrel(world: &mut World, left: i32, bottom: i32) {
    let (right, top) = (left + 13, bottom - 17);
    fill(world, (left, top), (right, bottom), Wood);
    fill(world, (left + 2, top + 2), (right - 2, bottom - 2), Oil);
}

/// The keep: a small tower standing on the hall's roof, with a door on
/// the right and battlements on its roof. (The left wall holds it up.)
fn build_keep(world: &mut World) {
    let bottom = HALL_ROOF - 1;
    fill(
        world,
        (KEEP_LEFT, KEEP_TOP),
        (KEEP_LEFT + WALL - 1, bottom),
        Wood,
    );
    fill(
        world,
        (KEEP_RIGHT - WALL + 1, KEEP_TOP),
        (KEEP_RIGHT, bottom),
        Wood,
    );
    fill(
        world,
        (KEEP_LEFT, KEEP_TOP),
        (KEEP_RIGHT, KEEP_TOP + PLANK - 1),
        Wood,
    );
    battlements(world, KEEP_LEFT, KEEP_RIGHT, KEEP_TOP);
    fill(
        world,
        (KEEP_RIGHT - WALL + 1, bottom - 21),
        (KEEP_RIGHT, bottom),
        Empty,
    );
}

/// A row of battlements (blocks with gaps) standing on a roof whose top is
/// row `roof`, from column `left` to `right`.
fn battlements(world: &mut World, left: i32, right: i32, roof: i32) {
    let (block, gap, height) = (10, 8, 12);
    let mut x = left;
    while x <= right {
        let block_right = (x + block - 1).min(right);
        fill(world, (x, roof - height), (block_right, roof - 1), Wood);
        x += block + gap;
    }
    // Always end with a block at the right edge, so both ends match.
    fill(
        world,
        (right - block + 1, roof - height),
        (right, roof - 1),
        Wood,
    );
}
