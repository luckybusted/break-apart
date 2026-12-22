//! The library of objects: boxes, barrels, TNT... The sandbox lets you place
//! them, and the maps use them, too.
//!
//! An object is a small picture made of cells of one material. Placed in the
//! world it's a loose object from the start (see bodies.rs): it falls,
//! tumbles, floats or sinks, and can be broken like everything else (except
//! metal).
//!
//! To add an object: add it to the `Object` enum and to `ALL`, and give it a
//! name, a material and a picture. The compiler shows you the places.

use crate::material::Material;
use crate::pattern;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Object {
    /// A wooden box. Breaks, burns, and floats.
    Box,
    /// A box that explodes when it burns, is shot, or is hit by an explosion.
    Tnt,
    /// An empty metal barrel. Nothing can break it, but it can be pushed
    /// around, and it floats.
    Barrel,
    /// A long wooden plank.
    Plank,
    /// A heavy block of stone.
    Block,
}

/// The pictures. Each character is one cell: its shade, from 0 (the
/// material's darkest color) to 5 (the lightest). A dot is an empty spot.
const BOX: [&str; 14] = [
    "44444444444443",
    "43333333333332",
    "43000000000032",
    "43022222243032",
    "43022222431032",
    "43011114311032",
    "43022243122032",
    "43022431222032",
    "43014311111032",
    "43043122222032",
    "43031222222032",
    "43000000000032",
    "43333333333332",
    "32222222222221",
];

const TNT: [&str; 13] = [
    "4432443244324432",
    "4321432143214321",
    "4321432143214321",
    "5555555555555555",
    "5500050550500055",
    "5550550050550555",
    "5550550500550555",
    "5550550550550555",
    "5550550550550555",
    "5555555555555555",
    "4321432143214321",
    "4321432143214321",
    "2110211021102110",
];

const BARREL: [&str; 16] = [
    "245554433221",
    "122332221100",
    "134543322110",
    "134543322110",
    "134543322110",
    "245554433221",
    "122332221100",
    "134543322110",
    "134543322110",
    "134543322110",
    "245554433221",
    "122332221100",
    "134543322110",
    "134543322110",
    "134543322110",
    "245554433221",
];

const PLANK_SIZE: (i32, i32) = (36, 5);
const BLOCK_SIZE: (i32, i32) = (18, 12);

impl Object {
    /// All objects, in the order the sandbox shows them.
    pub const ALL: [Object; 5] = [
        Object::Box,
        Object::Tnt,
        Object::Barrel,
        Object::Plank,
        Object::Block,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Object::Box => "Box",
            Object::Tnt => "TNT",
            Object::Barrel => "Barrel",
            Object::Plank => "Plank",
            Object::Block => "Block",
        }
    }

    /// What it's made of. This decides how it behaves.
    pub fn material(self) -> Material {
        match self {
            Object::Box | Object::Plank => Material::Wood,
            Object::Tnt => Material::Tnt,
            Object::Barrel => Material::Metal,
            Object::Block => Material::Stone,
        }
    }

    /// Its cells: (x, y, shade), counted from its top left corner.
    pub fn cells(self) -> Vec<(i32, i32, u8)> {
        match self {
            Object::Box => from_picture(&BOX),
            Object::Tnt => from_picture(&TNT),
            Object::Barrel => from_picture(&BARREL),
            Object::Plank => from_pattern(PLANK_SIZE, pattern::planks),
            Object::Block => from_pattern(BLOCK_SIZE, pattern::bricks),
        }
    }

    /// Its width and height, in cells.
    pub fn size(self) -> (i32, i32) {
        match self {
            Object::Box => picture_size(&BOX),
            Object::Tnt => picture_size(&TNT),
            Object::Barrel => picture_size(&BARREL),
            Object::Plank => PLANK_SIZE,
            Object::Block => BLOCK_SIZE,
        }
    }
}

// `&[&str]` = a view of a list of texts, however many it has.
fn from_picture(rows: &[&str]) -> Vec<(i32, i32, u8)> {
    let mut cells = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, letter) in row.bytes().enumerate() {
            if letter != b'.' {
                cells.push((x as i32, y as i32, letter - b'0'));
            }
        }
    }
    cells
}

fn picture_size(rows: &[&str]) -> (i32, i32) {
    (rows[0].len() as i32, rows.len() as i32)
}

/// A rectangle with one of the materials' patterns (see pattern.rs).
fn from_pattern((width, height): (i32, i32), shade: fn(i32, i32) -> u8) -> Vec<(i32, i32, u8)> {
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y, shade(x, y))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bodies::Bodies;
    use crate::material::SHADES;
    use crate::particles::{Kind, Particle, Particles};
    use crate::world::{Blast, Fuse, World};
    use macroquad::prelude::vec2;

    /// A world with a stone floor (its top is row 90), and `object` on it.
    fn world_with(object: Object) -> (World, Bodies, Particles) {
        let mut world = World::new(120, 100);
        for y in 90..100 {
            for x in 0..120 {
                world.set(x, y, Material::Stone);
            }
        }
        assert!(world.place_object(object, 50, 90 - object.size().1));
        let bodies = Bodies::new(&world);
        let mut all = (world, bodies, Particles::new());
        run(&mut all, 1);
        all
    }

    fn run((world, bodies, particles): &mut (World, Bodies, Particles), steps: usize) {
        for _ in 0..steps {
            particles.update(world);
            world.update();
            crate::explosions::update(world, particles);
            bodies.update(world, particles);
            bodies.push_away(&std::mem::take(&mut world.blasts));
        }
    }

    fn count(world: &World, material: Material) -> usize {
        (0..100)
            .flat_map(|y| (0..120).map(move |x| (x, y)))
            .filter(|&(x, y)| world.get(x, y) == Some(material))
            .count()
    }

    #[test]
    fn pictures_are_complete() {
        for object in Object::ALL {
            let (width, height) = object.size();
            for (x, y, shade) in object.cells() {
                assert!(x < width && y < height, "{object:?}");
                assert!((shade as usize) < SHADES, "{object:?}: shade {shade}");
            }
        }
        for rows in [&BOX[..], &TNT[..], &BARREL[..]] {
            assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{rows:?}");
        }
    }

    #[test]
    fn objects_stand_still_on_the_ground() {
        for object in Object::ALL {
            let mut all = world_with(object);
            run(&mut all, 200);
            let (width, height) = object.size();
            assert_eq!(all.1.len(), 1, "{object:?}");
            for (x, y) in [(50, 90 - height), (50 + width - 1, 89)] {
                assert_eq!(all.0.get(x, y), Some(object.material()), "{object:?}");
            }
        }
    }

    #[test]
    fn objects_need_free_space() {
        let (mut world, ..) = world_with(Object::Box);
        assert!(!world.place_object(Object::Box, 55, 70), "on another one");
        assert!(!world.place_object(Object::Box, 5, 85), "in the floor");
        assert!(!world.place_object(Object::Box, -3, 20), "outside");
        assert!(world.place_object(Object::Box, 5, 20));
    }

    #[test]
    fn nothing_breaks_a_barrel() {
        let mut all = world_with(Object::Barrel);
        let cells = Object::Barrel.cells().len();
        for _ in 0..30 {
            let bullet = Kind::Bullet { power: 12.0 };
            let (from, vel) = (vec2(5.0, 84.0), vec2(10.0, 0.0));
            all.2.spawn(Particle::new(from, vel, bullet));
            run(&mut all, 5);
        }
        all.0.fuses.push(Fuse {
            blast: Blast {
                pos: vec2(45.0, 85.0),
                radius: 40.0,
            },
            steps: 0,
        });
        run(&mut all, 300);
        assert_eq!(all.1.len(), 1);
        // Turned at an angle, it can cover a few cells more or less.
        let after = count(&all.0, Material::Metal);
        assert!(after.abs_diff(cells) < 15, "{cells} -> {after}");
    }

    #[test]
    fn a_shot_makes_tnt_explode() {
        let mut all = world_with(Object::Tnt);
        let bullet = Kind::Bullet { power: 12.0 };
        let (from, vel) = (vec2(5.0, 84.0), vec2(10.0, 0.0));
        all.2.spawn(Particle::new(from, vel, bullet));
        run(&mut all, 40);
        assert_eq!(count(&all.0, Material::Tnt), 0);
        assert_eq!(all.1.len(), 0);
        assert_eq!(all.0.get(58, 90), Some(Material::Empty), "a hole");
    }

    #[test]
    fn boxes_and_barrels_float_and_blocks_sink() {
        for (object, floats) in [
            (Object::Box, true),
            (Object::Barrel, true),
            (Object::Block, false),
        ] {
            let mut world = World::new(120, 100);
            for y in 50..100 {
                for x in 0..120 {
                    world.set(x, y, Material::Water);
                }
            }
            assert!(world.place_object(object, 50, 30));
            let bodies = Bodies::new(&world);
            let mut all = (world, bodies, Particles::new());
            run(&mut all, 600);
            let lowest = (0..100)
                .rev()
                .find(|&y| (0..120).any(|x| all.0.get(x, y) == Some(object.material())))
                .unwrap();
            assert_eq!(lowest < 80, floats, "{object:?}: lowest row {lowest}");
        }
    }
}
