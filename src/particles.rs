//! Particles: things flying freely through the air, in any direction and at
//! any speed, which the cell grid can't do (its cells only move to a
//! neighbor). Bullets, flames, water drops, chips knocked off by bullets,
//! and sparks. They aren't part of the grid: they're drawn on top of it, and
//! only change it when they hit something (a bullet breaks cells, a water
//! drop turns into a water cell where it lands, and so on).

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::camera::Camera;
use crate::material::Material;
use crate::sound::Sound;
use crate::world::{Blast, BodyHit, Fuse, World};

/// A bullet's starting power. Each cell it breaks costs that material's
/// hardness, so it digs deep into sand but only chips stone.
pub const BULLET_POWER: f32 = 12.0;

/// How hard a bullet pushes a loose object it hits.
const BULLET_PUSH: f32 = 400.0;

/// Power a bullet loses per cell of liquid it passes through.
const BULLET_LIQUID_DRAG: f32 = 0.3;

/// The chance that a cell broken by a bullet flies off as a chip, instead
/// of just disappearing.
const CHIP_CHANCE: f32 = 0.3;

/// Sparks flying off stone, per broken cell.
const SPARKS_PER_STONE_CELL: usize = 2;

/// The chance that a flame landing on water turns some of it into steam.
const FLAME_STEAM_CHANCE: f32 = 0.3;

/// A grenade explodes after this many steps, and reaches this far.
const GRENADE_FUSE: u16 = 80;
const GRENADE_RADIUS: f32 = 22.0;
/// How much speed a grenade keeps when it bounces off something.
const GRENADE_BOUNCE: f32 = 0.45;

/// More particles than this are not created (keeps the game fast).
const MAX_PARTICLES: usize = 20_000;

/// The kinds of particles. Unlike a TypeScript enum, a Rust enum variant can
/// carry its own data: a bullet has a power, a chip knows its material.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Bullet {
        power: f32,
    },
    Flame,
    Water,
    /// A piece knocked off by a bullet. It becomes a cell of its material
    /// where it lands (sand keeps falling as sand; wood and stone stay as
    /// rubble).
    Chip(Material),
    /// Only for show: a short-lived bright dot.
    Spark,
    /// Bounces around, then explodes.
    Grenade,
    /// Only for show: the bright ball of an explosion.
    Flash {
        radius: f32,
    },
}

/// How long the flash of an explosion lasts, in steps.
const FLASH_LIFE: u16 = 7;

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    /// Position in cells (with fractions: particles move smoothly).
    pub pos: Vec2,
    /// Velocity in cells per step.
    pub vel: Vec2,
    pub kind: Kind,
    /// Steps left before it disappears (or, for a flame, turns into a fire
    /// cell).
    pub life: u16,
}

impl Particle {
    pub fn new(pos: Vec2, vel: Vec2, kind: Kind) -> Particle {
        let life = match kind {
            Kind::Bullet { .. } => 200,
            Kind::Flame => gen_range(24, 40),
            Kind::Water => 300,
            Kind::Chip(_) => 300,
            Kind::Spark => gen_range(6, 14),
            Kind::Grenade => GRENADE_FUSE,
            Kind::Flash { .. } => FLASH_LIFE,
        };
        Particle {
            pos,
            vel,
            kind,
            life,
        }
    }
}

/// What happened to a particle in one step.
enum Fate {
    Alive,
    Gone,
}

pub struct Particles {
    list: Vec<Particle>,
}

impl Particles {
    pub fn new() -> Particles {
        Particles { list: Vec::new() }
    }

    pub fn spawn(&mut self, particle: Particle) {
        if self.list.len() < MAX_PARTICLES {
            self.list.push(particle);
        }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Removes all particles.
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// Moves every particle one step and lets it act on the world.
    pub fn update(&mut self, world: &mut World) {
        // Particles can create new particles (a bullet knocks off chips),
        // so those are collected here and added at the end.
        let mut new_particles = Vec::new();
        // `retain_mut` keeps only the particles for which the closure
        // returns true (like `filter` in TypeScript, but in place).
        self.list.retain_mut(|particle| {
            matches!(
                update_particle(particle, world, &mut new_particles),
                Fate::Alive
            )
        });
        for particle in new_particles {
            self.spawn(particle);
        }
    }

    /// Draws every particle as one cell-sized square (bullets as a short
    /// streak, so you can see where they fly).
    pub fn draw(&self, camera: &Camera) {
        let size = camera.scale();
        for particle in &self.list {
            let screen = camera.world_to_screen(particle.pos.floor());
            match particle.kind {
                Kind::Bullet { .. } => {
                    let tail = camera.world_to_screen(particle.pos - particle.vel * 0.7);
                    let head = camera.world_to_screen(particle.pos);
                    draw_line(tail.x, tail.y, head.x, head.y, size, YELLOW);
                }
                Kind::Grenade => {
                    // 3 x 3 cells, with a light that blinks faster and
                    // faster toward the end.
                    let corner = camera.world_to_screen(particle.pos.floor() - 1.0);
                    let green = Color::from_rgba(62, 98, 58, 255);
                    draw_rectangle(corner.x, corner.y, 3.0 * size, 3.0 * size, green);
                    let light = Color::from_rgba(118, 160, 84, 255);
                    draw_rectangle(corner.x, corner.y, 2.0 * size, size, light);
                    let pace = if particle.life < 30 { 4 } else { 10 };
                    if particle.life / pace % 2 == 0 {
                        draw_rectangle(screen.x, screen.y, size, size, RED);
                    }
                }
                Kind::Flash { radius } => draw_flash(camera, particle, radius),
                _ => draw_rectangle(screen.x, screen.y, size, size, color_of(particle)),
            }
        }
    }
}

/// The ball of an explosion: white, then yellow, then orange, getting
/// smaller. Drawn row by row, so it has the same pixels as the world.
fn draw_flash(camera: &Camera, particle: &Particle, radius: f32) {
    let age = 1.0 - particle.life as f32 / FLASH_LIFE as f32; // 0 to 1
    let palette = Material::Fire.palette();
    let [r, g, b] = palette[5 - (age * 3.0) as usize];
    let color = Color::from_rgba(r, g, b, 230);
    let radius = radius * (1.0 - age * 0.5);
    let size = camera.scale();
    let reach = radius as i32;
    for row in -reach..=reach {
        let half = (radius * radius - (row * row) as f32).sqrt().floor();
        let left = particle.pos.floor() + vec2(-half, row as f32);
        let screen = camera.world_to_screen(left);
        draw_rectangle(screen.x, screen.y, (2.0 * half + 1.0) * size, size, color);
    }
}

fn color_of(particle: &Particle) -> Color {
    let rgb = |[r, g, b]: [u8; 3]| Color::from_rgba(r, g, b, 255);
    match particle.kind {
        Kind::Bullet { .. } => YELLOW,
        // Yellow while fresh, red when about to burn out.
        Kind::Flame => {
            let heat = (particle.life as f32 / 25.0).min(1.0);
            Color::new(1.0, 0.25 + 0.6 * heat, 0.1 * heat, 1.0)
        }
        Kind::Water => rgb(Material::Water.color()),
        Kind::Chip(material) => rgb(material.color()),
        Kind::Spark | Kind::Flash { .. } => Color::from_rgba(255, 240, 180, 255),
        Kind::Grenade => DARKGREEN,
    }
}

/// Moves `p` one step. It moves at most one cell at a time, so it can't
/// skip through a thin wall, and reacts to the first thing it hits.
fn update_particle(p: &mut Particle, world: &mut World, spawned: &mut Vec<Particle>) -> Fate {
    if p.life == 0 {
        return expire(p, world);
    }
    p.life -= 1;

    match p.kind {
        Kind::Flash { .. } => return Fate::Alive, // doesn't move
        Kind::Grenade => {
            move_grenade(p, world);
            return Fate::Alive;
        }
        _ => {}
    }

    // Forces: gravity (flames rise instead) and air drag.
    match p.kind {
        Kind::Bullet { .. } => p.vel.y += 0.01,
        Kind::Flame => {
            p.vel *= 0.95;
            p.vel.y -= 0.03;
        }
        Kind::Water => p.vel.y += 0.06,
        Kind::Chip(_) | Kind::Spark => p.vel.y += 0.12,
        Kind::Grenade | Kind::Flash { .. } => {} // handled above
    }

    let substeps = p.vel.length().ceil().max(1.0) as usize;
    let step = p.vel / substeps as f32;
    for _ in 0..substeps {
        let previous = p.pos;
        p.pos += step;
        let (x, y) = (p.pos.x.floor() as i32, p.pos.y.floor() as i32);
        let Some(material) = world.get(x, y) else {
            return Fate::Gone; // flew out of the world
        };
        let (px, py) = (previous.x.floor() as i32, previous.y.floor() as i32);
        let fate = match p.kind {
            Kind::Bullet { .. } => hit_by_bullet(p, world, x, y, material, spawned),
            Kind::Flame => hit_by_flame(world, (x, y), (px, py), material),
            Kind::Water => hit_by_water(world, (x, y), (px, py), material),
            Kind::Chip(chip) => hit_by_chip(p, world, (px, py), material, chip),
            Kind::Spark => {
                if material.is_solid() {
                    Some(Fate::Gone)
                } else {
                    None
                }
            }
            Kind::Grenade | Kind::Flash { .. } => None, // handled above
        };
        // `Some(fate)` = it hit something and that decided its fate;
        // `None` = it flew on.
        if let Some(fate) = fate {
            return fate;
        }
    }
    Fate::Alive
}

/// Moves a grenade one step: it flies in an arc and bounces off anything
/// solid, losing speed each time.
fn move_grenade(p: &mut Particle, world: &mut World) {
    // Outside the world counts as solid, so it stays inside.
    let blocked = |pos: Vec2| {
        world
            .get(pos.x.floor() as i32, pos.y.floor() as i32)
            .is_none_or(|m| m.is_solid())
    };
    p.vel.y += 0.1;
    let here = world.get(p.pos.x.floor() as i32, p.pos.y.floor() as i32);
    if here.is_some_and(|m| m.is_liquid()) {
        p.vel *= 0.9;
    }
    let substeps = p.vel.length().ceil().max(1.0);
    let step = p.vel / substeps;
    for _ in 0..substeps as usize {
        let next = p.pos + step;
        if !blocked(next) {
            p.pos = next;
            continue;
        }
        // Which way is it blocked? Turn that part of the velocity around.
        let wall = blocked(vec2(next.x, p.pos.y));
        let floor = blocked(vec2(p.pos.x, next.y));
        if wall || !floor {
            p.vel.x = -p.vel.x;
        }
        if floor || !wall {
            p.vel.y = -p.vel.y;
        }
        let loudness = p.vel.length() / 3.0;
        if loudness > 0.15 {
            world.noises.add(Sound::Bounce, p.pos, loudness.min(1.0));
        }
        p.vel *= GRENADE_BOUNCE;
        return;
    }
}

/// What a particle leaves behind when its life runs out: a flame becomes a
/// fire cell (if there's room), a grenade explodes, everything else just
/// disappears.
fn expire(p: &Particle, world: &mut World) -> Fate {
    if p.kind == Kind::Flame {
        world.place(
            p.pos.x.floor() as i32,
            p.pos.y.floor() as i32,
            Material::Fire,
        );
    }
    if p.kind == Kind::Grenade {
        world.fuses.push(Fuse {
            blast: Blast {
                pos: p.pos,
                radius: GRENADE_RADIUS,
            },
            steps: 0,
        });
    }
    Fate::Gone
}

/// A bullet entering cell (x, y). It breaks solid cells, around it too
/// (soft ones more often than hard ones, so a hole in sand is clean and wide
/// and one in stone is small and jagged), and loses power for each.
fn hit_by_bullet(
    p: &mut Particle,
    world: &mut World,
    x: i32,
    y: i32,
    material: Material,
    spawned: &mut Vec<Particle>,
) -> Option<Fate> {
    let Kind::Bullet { power } = p.kind else {
        return None;
    };
    let power = if material.is_liquid() {
        power - BULLET_LIQUID_DRAG
    } else if material.is_solid() {
        // A loose object gets pushed.
        if let Some(cell) = world.cell(x, y)
            && cell.body != 0
        {
            world.body_hits.push(BodyHit {
                body: cell.body,
                point: vec2(x as f32 + 0.5, y as f32 + 0.5),
                impulse: p.vel.normalize_or_zero() * BULLET_PUSH,
            });
        }
        // The cell it hits always breaks; the 4 around it may.
        if !material.is_breakable() {
            world.noises.add(Sound::Clang, p.pos, 0.5);
            for _ in 0..3 {
                let vel = -p.vel * 0.2 + vec2(gen_range(-1.5, 1.5), gen_range(-1.5, 1.5));
                spawned.push(Particle::new(p.pos - p.vel * 0.2, vel, Kind::Spark));
            }
            return Some(Fate::Gone);
        }
        let sound = match material {
            Material::Stone => Sound::HitStone,
            Material::Wood | Material::Ember => Sound::HitWood,
            _ => Sound::HitSoft,
        };
        world.noises.add(sound, p.pos, 0.8);
        break_cell(p, world, x, y, spawned);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let hardness = world.get(x + dx, y + dy).map_or(0.0, |m| m.hardness());
            if hardness > 0.0 && gen_range(0.0, 1.0) < 1.0 / hardness {
                break_cell(p, world, x + dx, y + dy, spawned);
            }
        }
        power - material.hardness()
    } else {
        power
    };
    if power <= 0.0 {
        return Some(Fate::Gone);
    }
    p.kind = Kind::Bullet { power };
    None
}

/// Breaks the solid cell at (x, y): it disappears, sometimes flying off as
/// a chip (back toward the shooter, roughly). Stone also throws sparks.
fn break_cell(bullet: &Particle, world: &mut World, x: i32, y: i32, spawned: &mut Vec<Particle>) {
    let Some(material) = world.get(x, y).filter(|m| m.is_solid() && m.is_breakable()) else {
        return;
    };
    if material == Material::Tnt {
        world.detonate(x, y);
        return;
    }
    world.set(x, y, Material::Empty);
    let center = vec2(x as f32 + 0.5, y as f32 + 0.5);
    let back = -bullet.vel.normalize_or_zero();
    let random_push = || vec2(gen_range(-1.0, 1.0), gen_range(-1.5, 0.5));

    // Burning wood just breaks apart; anything else can leave a chip.
    if material != Material::Ember && gen_range(0.0, 1.0) < CHIP_CHANCE {
        let vel = back * gen_range(0.5, 2.0) + random_push();
        spawned.push(Particle::new(center, vel, Kind::Chip(material)));
    }
    if material == Material::Stone {
        for _ in 0..SPARKS_PER_STONE_CELL {
            let vel = back * gen_range(1.0, 3.0) + random_push() * 1.5;
            spawned.push(Particle::new(center, vel, Kind::Spark));
        }
    }
}

/// A flame entering cell (x, y), coming from (px, py). Water puts it out;
/// anything else that's not open stops it, and gets set on fire if it
/// burns. Flames pass through empty space and gases.
fn hit_by_flame(
    world: &mut World,
    (x, y): (i32, i32),
    (px, py): (i32, i32),
    material: Material,
) -> Option<Fate> {
    if world.is_open(x, y) {
        return None;
    }
    if material == Material::Water {
        if gen_range(0.0, 1.0) < FLAME_STEAM_CHANCE {
            world.set(x, y, Material::Steam);
        }
        return Some(Fate::Gone);
    }
    world.ignite(x, y);
    world.place(px, py, Material::Fire);
    Some(Fate::Gone)
}

/// A water drop entering cell (x, y), coming from (px, py). It puts out
/// flames it flies through, and turns into a water cell when it hits
/// anything that's not open (the spot before it, so it lands on top).
fn hit_by_water(
    world: &mut World,
    (x, y): (i32, i32),
    (px, py): (i32, i32),
    material: Material,
) -> Option<Fate> {
    if material == Material::Fire {
        world.set(x, y, Material::Smoke);
        return None;
    }
    if world.is_open(x, y) {
        return None;
    }
    world.place(px, py, Material::Water);
    Some(Fate::Gone)
}

/// A chip entering a cell. It sinks through liquids (slowed down) and lands
/// on solids, becoming a cell of its material on the spot before.
fn hit_by_chip(
    p: &mut Particle,
    world: &mut World,
    (px, py): (i32, i32),
    material: Material,
    chip: Material,
) -> Option<Fate> {
    if material.is_liquid() {
        p.vel *= 0.8;
        return None;
    }
    if !material.is_solid() {
        return None;
    }
    if !world.is_open(px, py) {
        return Some(Fate::Gone); // no room to land
    }
    if matches!(chip, Material::Tnt | Material::Metal) {
        return Some(Fate::Gone); // these only exist as whole objects
    }
    // A chip becomes rubble only where it can lie: on ground that stays put.
    // (Sand falls by itself.) Stuck to a ceiling it would hang in the air,
    // and falling pieces would get caught on it.
    let below = world.cell(px, py + 1);
    if chip == Material::Sand || below.is_some_and(|c| c.is_static_solid()) {
        world.place(px, py, chip);
        return Some(Fate::Gone);
    }
    if below.is_some_and(|c| c.material.is_solid()) {
        return Some(Fate::Gone); // on a loose object: it can't become part of it
    }
    // It hit a wall or a ceiling: bounce off, and fall.
    p.pos = vec2(px as f32 + 0.5, py as f32 + 0.5);
    p.vel = vec2(p.vel.x * -0.3, p.vel.y.abs() * 0.2);
    Some(Fate::Alive)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(world: &mut World, x0: i32, y0: i32, x1: i32, y1: i32, material: Material) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                world.set(x, y, material);
            }
        }
    }

    fn count(world: &World, material: Material) -> usize {
        let mut n = 0;
        for y in 0..world.height as i32 {
            for x in 0..world.width as i32 {
                if world.get(x, y) == Some(material) {
                    n += 1;
                }
            }
        }
        n
    }

    /// Shoots one bullet to the right from (2, 20) and lets everything fly
    /// until all particles are gone.
    fn shoot_right(world: &mut World) {
        let mut particles = Particles::new();
        let bullet = Kind::Bullet {
            power: BULLET_POWER,
        };
        particles.spawn(Particle::new(vec2(2.0, 20.5), vec2(10.0, 0.0), bullet));
        for _ in 0..400 {
            particles.update(world);
        }
        assert_eq!(particles.len(), 0);
    }

    /// How many cells of `material` a bullet breaks in a thick wall of it
    /// (in the wall's area, so chips landing elsewhere don't count).
    fn cells_broken(material: Material) -> usize {
        let mut world = World::new(100, 40);
        fill(&mut world, 30, 10, 99, 30, material);
        shoot_right(&mut world);
        let mut broken = 0;
        for y in 10..=30 {
            for x in 30..100 {
                if world.get(x, y) != Some(material) {
                    broken += 1;
                }
            }
        }
        broken
    }

    #[test]
    fn bullets_dig_deeper_into_sand_than_stone() {
        // Averaged over several shots, because of the randomness.
        let average = |material| (0..20).map(|_| cells_broken(material)).sum::<usize>() / 20;
        let (sand, wood, stone) = (
            average(Material::Sand),
            average(Material::Wood),
            average(Material::Stone),
        );
        assert!(
            sand > wood && wood > stone,
            "sand {sand}, wood {wood}, stone {stone}"
        );
        assert!(stone >= 2, "even stone should get a dent, got {stone}");
    }

    #[test]
    fn bullets_fly_through_air_and_water() {
        let mut world = World::new(100, 40);
        fill(&mut world, 10, 0, 30, 39, Material::Water);
        fill(&mut world, 90, 0, 99, 39, Material::Sand);
        shoot_right(&mut world);
        assert_eq!(count(&world, Material::Water), 21 * 40);
        assert!(
            count(&world, Material::Sand) < 400,
            "the bullet should reach the sand"
        );
    }

    #[test]
    fn chips_never_stick_to_a_ceiling() {
        let mut world = World::new(40, 40);
        fill(&mut world, 0, 10, 39, 12, Material::Stone);
        fill(&mut world, 0, 35, 39, 39, Material::Stone);
        let mut particles = Particles::new();
        let chip = Kind::Chip(Material::Wood);
        particles.spawn(Particle::new(vec2(20.5, 25.0), vec2(0.5, -4.0), chip));
        for _ in 0..200 {
            particles.update(&mut world);
        }
        // It bounced off and landed on the floor.
        let on_floor = (0..40).any(|x| world.get(x, 34) == Some(Material::Wood));
        assert!(on_floor);
        assert_eq!(count(&world, Material::Wood), 1);
    }

    #[test]
    fn grenades_bounce_and_then_explode() {
        let mut world = World::new(100, 40);
        fill(&mut world, 0, 35, 99, 39, Material::Stone);
        let mut particles = Particles::new();
        let start = vec2(20.0, 20.0);
        particles.spawn(Particle::new(start, vec2(1.5, 0.0), Kind::Grenade));
        for _ in 0..GRENADE_FUSE {
            particles.update(&mut world);
            let grenade = particles.list[0].pos;
            assert!(grenade.y < 35.0, "it's in the floor: {grenade}");
        }
        particles.update(&mut world);
        assert_eq!(particles.len(), 0);
        assert_eq!(world.fuses.len(), 1);
        assert!(world.noises.contains(Sound::Bounce));
        assert!(world.fuses[0].blast.pos.x > 40.0, "it flew to the right");
    }

    #[test]
    fn water_drops_land_as_water() {
        let mut world = World::new(100, 40);
        fill(&mut world, 0, 35, 99, 39, Material::Stone);
        let mut particles = Particles::new();
        for i in 0..10 {
            let start = vec2(5.0 + i as f32, 5.0);
            particles.spawn(Particle::new(start, vec2(1.0, 0.0), Kind::Water));
        }
        for _ in 0..200 {
            particles.update(&mut world);
        }
        assert_eq!(particles.len(), 0);
        assert_eq!(count(&world, Material::Water), 10);
    }

    #[test]
    fn flames_set_wood_on_fire() {
        let mut world = World::new(40, 40);
        fill(&mut world, 20, 0, 39, 39, Material::Wood);
        let mut particles = Particles::new();
        particles.spawn(Particle::new(vec2(10.0, 20.0), vec2(3.0, 0.0), Kind::Flame));
        for _ in 0..20 {
            particles.update(&mut world);
        }
        assert!(count(&world, Material::Ember) > 0);
    }

    #[test]
    fn water_puts_out_flames_in_its_path() {
        let mut world = World::new(40, 40);
        fill(&mut world, 15, 15, 25, 25, Material::Fire);
        let mut particles = Particles::new();
        particles.spawn(Particle::new(vec2(2.0, 18.0), vec2(3.0, 0.0), Kind::Water));
        for _ in 0..8 {
            particles.update(&mut world);
        }
        // It curves down a little, so it doesn't fly along one row.
        assert!(count(&world, Material::Smoke) >= 8);
    }
}
