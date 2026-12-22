//! Explosions: grenades and TNT.
//!
//! An explosion sends rays out from its middle in all directions, each with
//! some power. A ray loses power with every cell, a lot in hard materials
//! and little in air, and destroys what it passes until its power runs out.
//! So an explosion blows a big hole into sand and a small one into stone,
//! and a stone wall protects what's behind it.
//!
//! What it does to the things around it: broken cells fly off as chips,
//! water is flung away, wood and oil catch fire, TNT goes off as
//! well, and loose objects and the player get pushed (see `Blast`).

use std::f32::consts::TAU;

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::material::Material;
use crate::particles::{Kind, Particle, Particles};
use crate::sound::Sound;
use crate::world::{Blast, World};

/// How much of its power a ray loses per cell: this much in air, plus the
/// material's hardness times `HARDNESS_COST` in solids.
const AIR_COST: f32 = 1.0;
const HARDNESS_COST: f32 = 0.55;
/// Liquids slow an explosion down, too.
const LIQUID_COST: f32 = 0.8;

/// Rays move this far (in cells) at a time.
const RAY_STEP: f32 = 0.6;

/// The chance that a destroyed cell flies off as a chip.
const CHIP_CHANCE: f32 = 0.12;
/// The chance that something burnable at the hole's edge catches fire.
const IGNITE_CHANCE: f32 = 0.25;
/// The chance that an empty cell in the inner part is filled with fire, and
/// further out with smoke.
const FIRE_CHANCE: f32 = 0.35;
const SMOKE_CHANCE: f32 = 0.12;

/// One simulation step: counts down the fuses, and sets off the explosions
/// whose time has come.
pub fn update(world: &mut World, particles: &mut Particles) {
    let mut ready = Vec::new();
    // Keep the fuses that are still burning.
    world.fuses.retain_mut(|fuse| {
        if fuse.steps == 0 {
            ready.push(fuse.blast);
            return false;
        }
        fuse.steps -= 1;
        true
    });
    for blast in ready {
        explode(world, particles, blast);
        world.blasts.push(blast); // so main.rs can push things and shake
    }
}

/// What the rays did to a cell.
#[derive(Clone, Copy, PartialEq)]
enum Reached {
    No,
    /// Destroyed, with this share of the ray's power left (0 to 1).
    Destroyed(f32),
    /// The rays ended here.
    Edge,
}

fn explode(world: &mut World, particles: &mut Particles, blast: Blast) {
    let Blast { pos, radius } = blast;
    let loudness = (radius / 35.0).clamp(0.5, 1.0);
    world.noises.add(Sound::Explosion, pos, loudness);

    // First find out what gets destroyed, and only then change the world.
    // Otherwise later rays would fly through the holes of earlier ones and
    // dig deeper than they should.
    let reach = radius.ceil() as i32 + 1;
    let size = 2 * reach + 1;
    let corner = (pos.x.floor() as i32 - reach, pos.y.floor() as i32 - reach);
    let mut reached = vec![Reached::No; (size * size) as usize];

    let rays = (TAU * radius * 1.6) as i32;
    for ray in 0..rays {
        let direction = Vec2::from_angle(ray as f32 / rays as f32 * TAU);
        let full_power = radius * gen_range(0.88, 1.0);
        let mut power = full_power;
        let mut point = pos;
        loop {
            let (x, y) = (point.x.floor() as i32, point.y.floor() as i32);
            let Some(material) = world.get(x, y) else {
                break; // left the world
            };
            let index = ((y - corner.1) * size + x - corner.0) as usize;
            let cost = if !material.is_breakable() {
                f32::INFINITY // stops here
            } else if material.is_liquid() {
                AIR_COST + LIQUID_COST
            } else {
                AIR_COST + material.hardness() * HARDNESS_COST
            };
            power -= cost * RAY_STEP;
            if power <= 0.0 {
                if reached[index] == Reached::No {
                    reached[index] = Reached::Edge;
                }
                break;
            }
            let share = power / full_power;
            reached[index] = match reached[index] {
                Reached::Destroyed(old) => Reached::Destroyed(old.max(share)),
                _ => Reached::Destroyed(share),
            };
            point += direction * RAY_STEP;
        }
    }

    // `filter_map` over both passes: the position and what happened there.
    let cells: Vec<(i32, i32, Reached)> = reached
        .iter()
        .enumerate()
        .filter(|(_, r)| **r != Reached::No)
        .map(|(i, &r)| (corner.0 + i as i32 % size, corner.1 + i as i32 / size, r))
        .collect();
    for &(x, y, what) in &cells {
        if let Reached::Destroyed(share) = what {
            destroy_cell(world, particles, blast, (x, y), share);
        }
    }
    // Now that there's air next to them, cells at the edge can burn.
    for &(x, y, what) in &cells {
        if what == Reached::Edge {
            if world.get(x, y) == Some(Material::Tnt) {
                world.detonate(x, y);
            } else if gen_range(0.0, 1.0) < IGNITE_CHANCE {
                world.ignite(x, y);
            }
        }
    }

    // Only for show: a flash, flying flames and sparks.
    particles.spawn(Particle::new(
        pos,
        Vec2::ZERO,
        Kind::Flash {
            radius: radius * 0.8,
        },
    ));
    for _ in 0..radius as usize {
        let direction = Vec2::from_angle(gen_range(0.0, TAU));
        let vel = direction * gen_range(1.0, 3.5);
        particles.spawn(Particle::new(pos + direction * 2.0, vel, Kind::Flame));
        let vel = direction * gen_range(2.0, 6.0);
        particles.spawn(Particle::new(pos + direction * 2.0, vel, Kind::Spark));
    }
}

/// Destroys the cell at (x, y). `share` is how strong the explosion still
/// is there, from 1 (in the middle) to 0.
fn destroy_cell(
    world: &mut World,
    particles: &mut Particles,
    blast: Blast,
    (x, y): (i32, i32),
    share: f32,
) {
    let Some(material) = world.get(x, y) else {
        return;
    };
    let center = vec2(x as f32 + 0.5, y as f32 + 0.5);
    let outward = (center - blast.pos).normalize_or_zero();
    let push = |strength: f32| {
        let random = vec2(gen_range(-0.6, 0.6), gen_range(-1.2, 0.3));
        outward * strength * (0.5 + share) + random
    };
    match material {
        Material::Tnt => world.detonate(x, y),
        // Water isn't destroyed: it's flung away and lands somewhere else.
        Material::Water => {
            world.set(x, y, Material::Empty);
            particles.spawn(Particle::new(center, push(3.0), Kind::Water));
        }
        Material::Oil => world.set(x, y, Material::Fire),
        _ => {
            let is_chip = material.is_solid()
                && material != Material::Ember
                && gen_range(0.0, 1.0) < CHIP_CHANCE;
            if is_chip {
                particles.spawn(Particle::new(center, push(3.0), Kind::Chip(material)));
            }
            let chance = gen_range(0.0, 1.0);
            let left = if share > 0.45 && chance < FIRE_CHANCE {
                Material::Fire
            } else if chance < SMOKE_CHANCE {
                Material::Smoke
            } else {
                Material::Empty
            };
            world.set(x, y, left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bodies::Bodies;
    use crate::world::Fuse;

    const SIZE: usize = 100;

    /// A world completely filled with `material`.
    fn full_of(material: Material) -> World {
        let mut world = World::new(SIZE, SIZE);
        fill(&mut world, 0..100, 0..100, material);
        world
    }

    fn fill(
        world: &mut World,
        columns: std::ops::Range<i32>,
        rows: std::ops::Range<i32>,
        material: Material,
    ) {
        for y in rows {
            for x in columns.clone() {
                world.set(x, y, material);
            }
        }
    }

    fn count(world: &World, material: Material) -> usize {
        (0..SIZE * SIZE)
            .filter(|i| world.get((i % SIZE) as i32, (i / SIZE) as i32) == Some(material))
            .count()
    }

    fn explode_in_the_middle(world: &mut World) -> Particles {
        let mut particles = Particles::new();
        world.fuses.push(Fuse {
            blast: Blast {
                pos: vec2(50.0, 50.0),
                radius: 20.0,
            },
            steps: 0,
        });
        update(world, &mut particles);
        particles
    }

    #[test]
    fn explosions_make_bigger_holes_in_softer_materials() {
        let hole = |material| {
            let mut world = full_of(material);
            explode_in_the_middle(&mut world);
            assert!(world.noises.contains(Sound::Explosion));
            SIZE * SIZE - count(&world, material)
        };
        let (sand, wood, stone) = (
            hole(Material::Sand),
            hole(Material::Wood),
            hole(Material::Stone),
        );
        assert!(sand > wood && wood > stone, "{sand} {wood} {stone}");
        assert!(stone > 40, "even stone breaks: {stone}");
    }

    #[test]
    fn a_wall_protects_what_is_behind_it() {
        let mut world = World::new(SIZE, SIZE);
        fill(&mut world, 56..64, 30..70, Material::Stone); // the wall
        fill(&mut world, 64..68, 45..55, Material::Sand); // behind it
        fill(&mut world, 32..36, 45..55, Material::Sand); // not protected
        explode_in_the_middle(&mut world);
        assert_eq!(world.get(65, 50), Some(Material::Sand));
        assert_ne!(world.get(34, 50), Some(Material::Sand));
    }

    #[test]
    fn tnt_sets_off_other_tnt() {
        let mut world = World::new(SIZE, SIZE);
        fill(&mut world, 0..100, 90..100, Material::Stone);
        fill(&mut world, 20..28, 82..90, Material::Tnt);
        fill(&mut world, 40..48, 82..90, Material::Tnt);
        let mut particles = Particles::new();
        world.detonate(20, 82);
        let mut blasts = 0;
        for _ in 0..60 {
            particles.update(&mut world);
            world.update();
            update(&mut world, &mut particles);
            blasts += world.blasts.drain(..).count();
        }
        assert_eq!(blasts, 2);
        assert_eq!(count(&world, Material::Tnt), 0);
    }

    #[test]
    fn fire_and_bullets_set_off_tnt() {
        let mut world = World::new(SIZE, SIZE);
        fill(&mut world, 40..48, 40..48, Material::Tnt);
        world.ignite(40, 40);
        assert_eq!(world.fuses.len(), 1);

        let mut world = World::new(SIZE, SIZE);
        fill(&mut world, 40..48, 40..48, Material::Tnt);
        let mut particles = Particles::new();
        let bullet = Kind::Bullet { power: 12.0 };
        particles.spawn(Particle::new(vec2(5.0, 44.0), vec2(10.0, 0.0), bullet));
        for _ in 0..10 {
            particles.update(&mut world);
        }
        assert_eq!(world.fuses.len(), 1);
    }

    #[test]
    fn water_is_flung_away_but_not_lost() {
        let mut world = World::new(SIZE, SIZE);
        fill(&mut world, 0..100, 60..100, Material::Water);
        let before = count(&world, Material::Water);
        let mut particles = explode_in_the_middle(&mut world);
        for _ in 0..400 {
            particles.update(&mut world);
            world.update();
        }
        let after = count(&world, Material::Water);
        // A little is lost: drops that leave the world, and steam.
        assert!(after > before * 9 / 10, "{before} -> {after}");
    }

    #[test]
    fn explosions_push_loose_objects_away() {
        let mut world = World::new(SIZE, SIZE);
        let mut bodies = Bodies::new(&world);
        let mut particles = Particles::new();
        // A block hanging on a thin thread, which gets cut.
        fill(&mut world, 60..61, 0..40, Material::Stone);
        fill(&mut world, 56..66, 40..50, Material::Wood);
        world.set(60, 20, Material::Empty);
        let mut step = |world: &mut World, bodies: &mut Bodies| {
            world.update();
            bodies.update(world, &mut particles);
        };
        step(&mut world, &mut bodies);
        assert_eq!(bodies.len(), 1);
        bodies.push_away(&[Blast {
            pos: vec2(45.0, 47.0),
            radius: 20.0,
        }]);
        for _ in 0..15 {
            step(&mut world, &mut bodies);
        }
        let leftmost = (0..100)
            .find(|&x| (0..100).any(|y| world.get(x, y) == Some(Material::Wood)))
            .unwrap();
        assert!(leftmost > 60, "it should fly to the right: {leftmost}");
    }

    #[test]
    fn falling_objects_make_a_noise_when_they_land() {
        let mut world = World::new(SIZE, SIZE);
        let mut bodies = Bodies::new(&world);
        let mut particles = Particles::new();
        fill(&mut world, 0..100, 90..100, Material::Stone);
        fill(&mut world, 50..51, 0..20, Material::Stone);
        fill(&mut world, 45..57, 20..30, Material::Wood);
        world.set(50, 10, Material::Empty);
        bodies.update(&mut world, &mut particles);
        assert!(world.noises.contains(Sound::Crack), "it broke off");
        assert!(!world.noises.contains(Sound::Knock));
        for _ in 0..120 {
            bodies.update(&mut world, &mut particles);
        }
        assert!(world.noises.contains(Sound::Knock), "it landed");
        // Lying still is silent.
        world.noises.clear();
        for _ in 0..120 {
            bodies.update(&mut world, &mut particles);
        }
        assert!(!world.noises.contains(Sound::Knock));
    }

    /// Two holes at the same moment: one cuts the tower off the ground, the
    /// other cuts it in two. Both parts must fall.
    #[test]
    fn nothing_stays_in_the_air_after_several_cuts_at_once() {
        let mut world = World::new(SIZE, SIZE);
        let mut bodies = Bodies::new(&world);
        let mut particles = Particles::new();
        fill(&mut world, 0..100, 90..100, Material::Stone);
        fill(&mut world, 47..53, 20..90, Material::Wood);
        world.removed_structure.clear();
        fill(&mut world, 47..53, 80..84, Material::Empty);
        fill(&mut world, 47..53, 40..44, Material::Empty);
        bodies.update(&mut world, &mut particles);
        assert_eq!(bodies.len(), 2);
    }
}
