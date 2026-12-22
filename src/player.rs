//! The player: a small figure that runs, jumps and flies (jetpack) through
//! the pixel world, and aims at the mouse.
//!
//! The player isn't made of cells. It's a rectangle that moves freely and
//! checks the cells it would overlap: solid ones (sand, stone, wood) block
//! it, and gases don't matter.
//!
//! The player has weight:
//! - It takes up space in liquids: the world keeps liquid out of the
//!   player's cells, and liquid the player moves into is pushed aside
//!   (onto the surface beside them, so the level rises).
//! - Liquid carries it by how deep it's in and how heavy the liquid is:
//!   it floats in water (head above the surface) and sinks in oil.
//! - Standing or landing on a loose object pushes that object down.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::camera::Camera;
use crate::chunk::CellRect;
use crate::figure::{self, Look, Pose, SHOULDER_HEIGHT};
use crate::material::Material;
use crate::sound::Sound;
use crate::weapons::Weapon;
use crate::world::{Blast, BodyHit, World};

/// Size of the player's collision box, in cells.
pub const WIDTH: f32 = 5.0;
pub const HEIGHT: f32 = 12.0;

// Movement, in cells per step (speeds) and cells per step per step
// (accelerations). The simulation runs 60 steps per second.
const GRAVITY: f32 = 0.15;
const MAX_FALL_SPEED: f32 = 4.0;
const RUN_SPEED: f32 = 1.0;
/// How quickly the player reaches running speed: the share of the
/// difference made up each step, on the ground and in the air.
const GROUND_CONTROL: f32 = 0.3;
const AIR_CONTROL: f32 = 0.08;
const JUMP_SPEED: f32 = 2.2;
/// Upward push of the jetpack. It's only a bit stronger than gravity, so
/// the player lifts off slowly.
const JET_ACCELERATION: f32 = 0.22;
const MAX_FLY_SPEED: f32 = 1.3;
/// The player walks up steps this high (in cells) without jumping, so
/// bumpy sand doesn't stop them.
const STEP_UP: i32 = 3;
/// Fully in a liquid, velocity is multiplied by this every step, so the
/// player moves slowly (less when only partly in it).
const LIQUID_DRAG: f32 = 0.85;
/// How heavy the player is per cell of their box (water = 1, oil = 0.8).
/// Lighter than water, so they float in it; heavier than oil, so they sink.
const DENSITY: f32 = 0.85;
/// The player's weight, in the same units as loose objects' (cells of
/// water): its box is WIDTH x HEIGHT cells.
const MASS: f32 = WIDTH * HEIGHT * DENSITY;
/// Holding jump in a liquid swims upward this fast (cells per step per step).
const SWIM_ACCELERATION: f32 = 0.06;
/// Landing on a loose object passes on this share of the player's
/// momentum. Not all of it: the object doesn't carry the player along, so
/// the full momentum would push it too hard.
const LANDING_PUSH: f32 = 0.5;
/// Simulation steps per second. The player's speeds are per step, the loose
/// objects' (rapier's) per second.
const STEPS_PER_SECOND: f32 = 60.0;

/// Explosions throw the player this fast (in cells per step) at most, and
/// up to this many times further away than they destroy things.
const BLAST_SPEED: f32 = 4.0;
const BLAST_REACH: f32 = 1.6;

/// Length of the weapon barrel, in cells.
const BARREL_LENGTH: f32 = 6.0;

// Animation.
/// How many cells the player runs per picture of the stride (there are 4).
const CELLS_PER_STRIDE_PICTURE: f32 = 5.0;
/// Steps per picture when kicking in water.
const STEPS_PER_KICK_PICTURE: u32 = 10;
/// Steps in the air before it shows. Running downhill, the feet leave the
/// ground for a moment all the time, which would make the legs flicker.
const AIR_DELAY: u32 = 5;
/// The player blinks this often, for this long (in steps).
const BLINK_EVERY: u32 = 200;
const BLINK_LENGTH: u32 = 8;

/// What the player wants to do this step, read from the keyboard and mouse.
pub struct PlayerInput {
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub fly: bool,
    /// The world position (in cells) the mouse points at.
    pub aim: Vec2,
}

pub struct Player {
    /// The middle of the player's feet, in cells.
    pub pos: Vec2,
    /// In cells per step.
    vel: Vec2,
    on_ground: bool,
    flying: bool,
    /// Where the player aims (world position). They face that way.
    aim: Vec2,
    /// The cells the player took up after the last step (see `area`).
    area: Option<CellRect>,
    // For the animation:
    /// Steps since the player appeared.
    age: u32,
    /// Cells run so far. Goes down when running backward (away from the aim).
    distance: f32,
    /// Steps since the feet last touched the ground.
    air_time: u32,
    swimming: bool,
}

impl Player {
    pub fn new(pos: Vec2) -> Player {
        Player {
            pos,
            vel: Vec2::ZERO,
            on_ground: false,
            flying: false,
            aim: pos + vec2(10.0, 0.0),
            area: None,
            age: 0,
            distance: 0.0,
            air_time: 0,
            swimming: false,
        }
    }

    /// The free spot closest to `near` where a player fits, if there is
    /// one: where the player starts in the sandbox. (On the maps the start
    /// is chosen by hand.) They fall to the ground from there.
    pub fn find_start(world: &World, near: Vec2) -> Option<Vec2> {
        // Every second cell is close enough, and four times as fast.
        let rows = (HEIGHT as i32..=world.height as i32).step_by(2);
        rows.flat_map(|y| {
            (0..world.width as i32)
                .step_by(2)
                .map(move |x| vec2(x as f32 + 0.5, y as f32))
        })
        .filter(|&pos| !Player::new(pos).collides(world, pos))
        // `f32` has no complete order (because of NaN), so `min_by` needs
        // to be told how to compare: `total_cmp`.
        .min_by(|a, b| {
            a.distance_squared(near)
                .total_cmp(&b.distance_squared(near))
        })
    }

    /// -1 when facing left, 1 when facing right (toward the aim).
    pub fn facing(&self) -> f32 {
        if self.aim.x < self.pos.x { -1.0 } else { 1.0 }
    }

    fn shoulder(&self) -> Vec2 {
        self.pos - vec2(0.0, SHOULDER_HEIGHT)
    }

    /// The direction from the shoulder to the aim, as a vector of length 1.
    pub fn aim_direction(&self) -> Vec2 {
        let direction = self.aim - self.shoulder();
        if direction.length() < 0.01 {
            vec2(self.facing(), 0.0)
        } else {
            direction.normalize()
        }
    }

    /// The tip of the barrel, where shots come out.
    pub fn muzzle(&self) -> Vec2 {
        self.shoulder() + self.aim_direction() * BARREL_LENGTH
    }

    /// The middle of the player's body (for the camera to follow).
    pub fn center(&self) -> Vec2 {
        self.pos - vec2(0.0, HEIGHT / 2.0)
    }

    /// The cells the player takes up: the WIDTH x HEIGHT cells their box
    /// covers most of. Liquids are kept out of these.
    pub fn area(&self) -> CellRect {
        let min_x = (self.pos.x - WIDTH / 2.0).round() as i32;
        let max_y = self.pos.y.round() as i32 - 1;
        CellRect {
            min_x,
            min_y: max_y + 1 - HEIGHT as i32,
            max_x: min_x + WIDTH as i32 - 1,
            max_y,
        }
    }

    /// Moves the player one simulation step.
    pub fn update(&mut self, world: &mut World, input: &PlayerInput) {
        self.aim = input.aim;
        self.flying = input.fly;
        self.age += 1;

        // Stuck inside something (sand fell on the player, or someone
        // painted over them)? Climb out, one cell per step.
        if self.collides(world, self.pos) {
            self.pos.y -= 1.0;
            self.vel = Vec2::ZERO;
            self.take_up_space(world, None);
            return;
        }

        self.on_ground = self.collides(world, self.pos + vec2(0.0, 0.01));
        let was_on_ground = self.on_ground;
        // How deep in liquid the player is (0 = not at all, 1 = completely),
        // and how heavy that liquid is.
        let liquid = self.liquid_around(world);
        let depth = liquid.map_or(0.0, |(surface, _)| {
            ((self.pos.y - surface) / HEIGHT).clamp(0.0, 1.0)
        });
        let in_liquid = depth > 0.0;

        // Running: speed up (or slow down) toward the wanted speed.
        let wanted = (input.right as i32 - input.left as i32) as f32 * RUN_SPEED;
        let control = if self.on_ground {
            GROUND_CONTROL
        } else {
            AIR_CONTROL
        };
        self.vel.x += (wanted - self.vel.x) * control;

        if input.jump && self.on_ground {
            self.vel.y = -JUMP_SPEED;
        } else if input.jump && in_liquid {
            self.vel.y -= SWIM_ACCELERATION;
        }
        // Gravity, minus the lift of the liquid the player pushes aside
        // (Archimedes: as heavy as that liquid). More lift than weight
        // pushes the player up: they float.
        let lift = liquid.map_or(0.0, |(_, weight)| depth * weight / DENSITY);
        self.vel.y += GRAVITY * (1.0 - lift);
        if input.fly {
            self.vel.y = (self.vel.y - JET_ACCELERATION).max(-MAX_FLY_SPEED);
        }
        self.vel.y = self.vel.y.min(MAX_FALL_SPEED);
        self.vel *= 1.0 - (1.0 - LIQUID_DRAG) * depth;

        let falling_speed = self.vel.y;
        let old_x = self.pos.x;
        self.move_horizontally(world, in_liquid);
        self.move_vertically(world);

        self.distance += (self.pos.x - old_x) * self.facing();
        self.air_time = if self.on_ground { 0 } else { self.air_time + 1 };
        let was_swimming = self.swimming;
        self.swimming = depth > 0.3;

        // Falling fast makes a noise at the end (as loud as the speed).
        let loudness = (falling_speed / 4.0).min(1.0);
        if self.swimming && !was_swimming && falling_speed > 1.0 {
            world.noises.add(Sound::Splash, self.pos, loudness);
        } else if self.on_ground && !was_on_ground && falling_speed > 1.0 {
            world.noises.add(Sound::Land, self.pos, loudness);
        }
        if self.flying {
            world.noises.add(Sound::Jetpack, self.pos, 1.0);
        }

        let surface = liquid.map(|(surface, _)| surface);
        self.take_up_space(world, surface);
        if self.on_ground {
            let landing_speed = if was_on_ground { 0.0 } else { falling_speed };
            self.press_on_loose_objects(world, landing_speed);
        }
    }

    /// An explosion throws the player away from it. (It doesn't hurt.)
    pub fn push_away(&mut self, blast: Blast) {
        let offset = self.center() - blast.pos;
        let strength = 1.0 - offset.length() / (blast.radius * BLAST_REACH);
        if strength > 0.0 {
            let direction = (offset.normalize_or_zero() + vec2(0.0, -0.5)).normalize_or_zero();
            self.vel += direction * strength * BLAST_SPEED;
        }
    }

    /// The liquid the player is in, if any: the y of its surface and its
    /// weight (see `World::liquid_beside`; the player's own cells never
    /// hold liquid). From the row below the feet: ground there is skipped.
    fn liquid_around(&self, world: &World) -> Option<(f32, f32)> {
        let area = self.area();
        world.liquid_beside(area.min_x, area.max_x, area.min_y, area.max_y + 1)
    }

    /// Tells the world where the player is now, and pushes liquid out of
    /// the cells they moved into. It goes into the cells they just left if
    /// those are under the `surface` (swimming through water), or else
    /// onto the surface beside them (jumping in raises the level).
    fn take_up_space(&mut self, world: &mut World, surface: Option<f32>) {
        let area = self.area();
        let old = self.area.replace(area);
        world.set_player_area(Some(area));

        // The cells the player just left that liquid can go into.
        let mut free = Vec::new();
        if let (Some(old), Some(surface)) = (old, surface) {
            for y in old.min_y..=old.max_y {
                for x in old.min_x..=old.max_x {
                    let empty = world.get(x, y) == Some(Material::Empty);
                    if empty && !area.contains(x, y) && y as f32 >= surface {
                        free.push((x, y));
                    }
                }
            }
        }
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                if !world.get(x, y).is_some_and(|m| m.is_liquid()) {
                    continue;
                }
                let spot = take_nearest(&mut free, x, y)
                    .or_else(|| world.surface_spot(area.min_x, area.max_x, y));
                // No room anywhere (a closed pipe full of water)? Then the
                // liquid stays, which is fine.
                if let Some((to_x, to_y)) = spot {
                    let cell = world.take_cell(x, y);
                    world.put_cell(to_x, to_y, cell);
                }
            }
        }
    }

    /// The player stands on the ground: if some of it is a loose object,
    /// push it down with the player's weight (and, just after landing
    /// at `landing_speed`, a push from the landing). If the player stands
    /// on several things, each carries its share.
    fn press_on_loose_objects(&self, world: &mut World, landing_speed: f32) {
        let (min_x, max_x) = self.columns(self.pos);
        let y = self.pos.y.round() as i32; // the row under the feet
        // (object id, cells it has under the feet, sum of their x)
        let mut supports: Vec<(u32, usize, f32)> = Vec::new();
        let mut solid_cells = 0;
        for x in min_x..=max_x {
            let Some(cell) = world.cell(x, y).filter(|c| c.material.is_solid()) else {
                continue;
            };
            solid_cells += 1;
            if cell.body == 0 {
                continue; // static ground
            }
            match supports.iter_mut().find(|s| s.0 == cell.body) {
                Some(support) => {
                    support.1 += 1;
                    support.2 += x as f32 + 0.5;
                }
                None => supports.push((cell.body, 1, x as f32 + 0.5)),
            }
        }
        // The weight's push for one step, plus the landing's.
        let push = MASS * (GRAVITY + landing_speed * LANDING_PUSH) * STEPS_PER_SECOND;
        for (body, cells, x_sum) in supports {
            let share = cells as f32 / solid_cells as f32;
            world.body_hits.push(BodyHit {
                body,
                point: vec2(x_sum / cells as f32, y as f32),
                impulse: vec2(0.0, push * share),
            });
        }
    }

    /// Moves by vel.x, in small steps, walking up low steps and stopping at
    /// walls.
    /// In a liquid, the player can also walk up steps (out of the water).
    fn move_horizontally(&mut self, world: &World, in_liquid: bool) {
        let steps = (self.vel.x.abs() / 0.5).ceil() as usize;
        for _ in 0..steps {
            let next = self.pos + vec2(self.vel.x / steps as f32, 0.0);
            if !self.collides(world, next) {
                self.pos = next;
                continue;
            }
            // Blocked: is it a low step we can walk up?
            let step_up = (1..=STEP_UP)
                .map(|lift| next - vec2(0.0, lift as f32))
                .find(|&lifted| !self.collides(world, lifted));
            match step_up {
                Some(lifted) if self.on_ground || in_liquid => self.pos = lifted,
                _ => {
                    // A wall: move right up against it.
                    self.pos.x = if self.vel.x > 0.0 {
                        (next.x + WIDTH / 2.0).floor() - WIDTH / 2.0
                    } else {
                        (next.x - WIDTH / 2.0).ceil() + WIDTH / 2.0
                    };
                    self.vel.x = 0.0;
                    return;
                }
            }
        }
    }

    /// Moves by vel.y, in small steps, landing on the ground and bumping
    /// the head on ceilings.
    fn move_vertically(&mut self, world: &World) {
        let steps = (self.vel.y.abs() / 0.5).ceil() as usize;
        for _ in 0..steps {
            let next = self.pos + vec2(0.0, self.vel.y / steps as f32);
            if !self.collides(world, next) {
                self.pos = next;
                continue;
            }
            if self.vel.y > 0.0 {
                // Landed: put the feet exactly on top of the cell below.
                self.pos.y = next.y.floor();
                self.on_ground = true;
            }
            self.vel.y = 0.0;
            return;
        }
    }

    /// Would the player, standing at `pos`, overlap a solid cell? Outside
    /// the world counts as solid, so the player stays inside it.
    fn collides(&self, world: &World, pos: Vec2) -> bool {
        let (min_x, max_x) = self.columns(pos);
        let min_y = (pos.y - HEIGHT).floor() as i32;
        let max_y = pos.y.ceil() as i32 - 1;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if world.get(x, y).is_none_or(|m| m.is_solid()) {
                    return true;
                }
            }
        }
        false
    }

    /// The columns of cells the box touches, standing at `pos`. The box's
    /// right edge is exclusive: a box ending exactly at x = 10.0 doesn't
    /// touch column 10 (the same goes for its bottom edge and rows).
    fn columns(&self, pos: Vec2) -> (i32, i32) {
        let min_x = (pos.x - WIDTH / 2.0).floor() as i32;
        let max_x = (pos.x + WIDTH / 2.0).ceil() as i32 - 1;
        (min_x, max_x)
    }

    /// What the player is doing, as far as you can see it.
    fn pose(&self) -> Pose {
        if self.flying {
            Pose::Fly
        } else if self.air_time > AIR_DELAY {
            if self.swimming {
                Pose::Run((self.age / STEPS_PER_KICK_PICTURE) as usize % 4)
            } else if self.vel.y < 0.0 {
                Pose::Rise
            } else {
                Pose::Fall
            }
        } else if self.vel.x.abs() > 0.15 {
            // `rem_euclid` stays positive for negative distances, unlike `%`.
            let picture = (self.distance / CELLS_PER_STRIDE_PICTURE).rem_euclid(4.0);
            Pose::Run(picture as usize)
        } else {
            Pose::Stand
        }
    }

    /// Draws the figure (see figure.rs) and the jetpack's flame. In a
    /// liquid, the liquid is drawn behind it.
    pub fn draw(&self, camera: &Camera, world: &World, weapon: Weapon) {
        let facing = self.facing();
        let scale = camera.scale();

        // The player's cells hold no liquid (it's pushed aside), so in a
        // pool they'd show the background. Fill each row that has liquid
        // beside it with that liquid's color, behind the figure.
        if let Some(area) = self.area {
            for y in area.min_y..=area.max_y {
                let beside = [area.min_x - 1, area.max_x + 1]
                    .into_iter()
                    .filter_map(|x| world.get(x, y))
                    .find(|m| m.is_liquid());
                if let Some(liquid) = beside {
                    let [r, g, b] = liquid.color();
                    let corner = camera.world_to_screen(vec2(area.min_x as f32, y as f32));
                    let width = area.width() as f32 * scale;
                    draw_rectangle(
                        corner.x,
                        corner.y,
                        width,
                        scale,
                        Color::from_rgba(r, g, b, 255),
                    );
                }
            }
        }

        // Draws one pixel of the figure: x from its middle column, y up
        // from the feet.
        let pixel = |x: i32, y: i32, [r, g, b]: [u8; 3]| {
            let corner = self.pos + vec2(x as f32 - 0.5, -(y as f32) - 1.0);
            let screen = camera.world_to_screen(corner);
            draw_rectangle(
                screen.x,
                screen.y,
                scale,
                scale,
                Color::from_rgba(r, g, b, 255),
            );
        };

        if self.flying {
            // The jetpack's flame, below the backpack: bright at the top,
            // darker and thinner toward its flickering end.
            let fire = Material::Fire.palette();
            for column in [-4, -3] {
                let length = gen_range(2, 6);
                for i in 0..length {
                    let shade = (5 - i as usize).saturating_sub(gen_range(0, 2));
                    pixel(column * facing as i32, 3 - i, fire[shade]);
                }
            }
        }

        let look = Look {
            pose: self.pose(),
            blinking: self.age % BLINK_EVERY >= BLINK_EVERY - BLINK_LENGTH,
            facing,
            aim: self.aim_direction(),
            weapon,
        };
        for (x, y, color) in figure::pixels(&look) {
            pixel(x, y, color);
        }
    }
}

/// Takes the spot closest to (x, y) out of `spots`, if there is one.
fn take_nearest(spots: &mut Vec<(i32, i32)>, x: i32, y: i32) -> Option<(i32, i32)> {
    let distance = |&(sx, sy): &(i32, i32)| (sx - x).pow(2) + (sy - y).pow(2);
    let i = (0..spots.len()).min_by_key(|&i| distance(&spots[i]))?;
    Some(spots.swap_remove(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 60 x 40 world with a stone floor in its bottom 5 rows (the floor's
    /// top is at y = 35).
    fn world_with_floor() -> World {
        let mut world = World::new(60, 40);
        for y in 35..40 {
            for x in 0..60 {
                world.set(x, y, Material::Stone);
            }
        }
        world
    }

    fn input() -> PlayerInput {
        PlayerInput {
            left: false,
            right: false,
            jump: false,
            fly: false,
            aim: vec2(100.0, 0.0),
        }
    }

    fn run(player: &mut Player, world: &mut World, input: &PlayerInput, steps: usize) {
        for _ in 0..steps {
            player.update(world, input);
        }
    }

    #[test]
    fn starts_in_free_space_close_to_the_wanted_spot() {
        let mut world = world_with_floor();
        let near = vec2(30.0, 20.0);
        let start = Player::find_start(&world, near).unwrap();
        assert!(start.distance(near) < 2.0, "{start}");

        // Bury that spot: the start moves to a free place.
        for y in 5..35 {
            for x in 20..40 {
                world.set(x, y, Material::Stone);
            }
        }
        let start = Player::find_start(&world, near).unwrap();
        assert!(!Player::new(start).collides(&world, start));

        // No room anywhere.
        for y in 0..40 {
            for x in 0..60 {
                world.set(x, y, Material::Stone);
            }
        }
        assert_eq!(Player::find_start(&world, near), None);
    }

    #[test]
    fn the_pose_fits_what_the_player_does() {
        let mut world = world_with_floor();
        let mut player = Player::new(vec2(20.0, 35.0));
        run(&mut player, &mut world, &input(), 10);
        assert_eq!(player.pose(), Pose::Stand);

        let right = PlayerInput {
            right: true,
            ..input()
        };
        run(&mut player, &mut world, &right, 10);
        assert!(matches!(player.pose(), Pose::Run(_)));

        let jump = PlayerInput {
            jump: true,
            ..input()
        };
        run(&mut player, &mut world, &jump, 8);
        assert_eq!(player.pose(), Pose::Rise);
        run(&mut player, &mut world, &input(), 14);
        assert_eq!(player.pose(), Pose::Fall);

        let fly = PlayerInput {
            fly: true,
            ..input()
        };
        run(&mut player, &mut world, &fly, 1);
        assert_eq!(player.pose(), Pose::Fly);
    }

    #[test]
    fn falls_and_lands_on_the_floor() {
        let mut world = world_with_floor();
        let mut player = Player::new(vec2(30.0, 15.0));
        run(&mut player, &mut world, &input(), 60);
        assert_eq!(player.pos.y, 35.0);
        assert!(player.on_ground);
    }

    #[test]
    fn runs_and_stops_at_walls() {
        let mut world = world_with_floor();
        for y in 0..35 {
            world.set(45, y, Material::Stone); // a wall
        }
        let mut player = Player::new(vec2(30.0, 35.0));
        let right = PlayerInput {
            right: true,
            ..input()
        };
        run(&mut player, &mut world, &right, 60);
        // The wall's left side is at x = 45, the player is 5 wide.
        assert_eq!(player.pos.x, 45.0 - WIDTH / 2.0);
    }

    #[test]
    fn walks_up_low_steps() {
        let mut world = world_with_floor();
        for y in 33..35 {
            for x in 40..60 {
                world.set(x, y, Material::Stone); // a step 2 cells high
            }
        }
        let mut player = Player::new(vec2(30.0, 35.0));
        let right = PlayerInput {
            right: true,
            ..input()
        };
        run(&mut player, &mut world, &right, 60);
        assert!(
            player.pos.x > 45.0,
            "stopped at the step, x = {}",
            player.pos.x
        );
        assert_eq!(player.pos.y, 33.0);
    }

    #[test]
    fn flies_up_while_holding_and_comes_back_down() {
        let mut world = world_with_floor();
        let mut player = Player::new(vec2(30.0, 35.0));
        let fly = PlayerInput {
            fly: true,
            ..input()
        };
        run(&mut player, &mut world, &fly, 30);
        assert!(
            player.pos.y < 30.0,
            "should be flying, y = {}",
            player.pos.y
        );
        run(&mut player, &mut world, &input(), 120);
        assert_eq!(player.pos.y, 35.0);
    }

    #[test]
    fn climbs_out_when_buried() {
        let mut world = world_with_floor();
        let mut player = Player::new(vec2(30.0, 35.0));
        for y in 28..35 {
            for x in 20..40 {
                world.set(x, y, Material::Sand); // sand painted over the legs
            }
        }
        run(&mut player, &mut world, &input(), 20);
        assert!(!player.collides(&world, player.pos));
        assert_eq!(player.pos.y, 28.0);
    }

    /// `world_with_floor`, with `liquid` in rows `top` to 34 (just above
    /// the floor), all the way across.
    fn world_with_pool(liquid: Material, top: i32) -> World {
        let mut world = world_with_floor();
        for y in top..35 {
            for x in 0..60 {
                world.set(x, y, liquid);
            }
        }
        world
    }

    fn count(world: &World, material: Material, rows: std::ops::Range<i32>) -> usize {
        rows.flat_map(|y| (0..60).map(move |x| (x, y)))
            .filter(|&(x, y)| world.get(x, y) == Some(material))
            .count()
    }

    /// Runs the player and the world together, like the game does.
    fn run_with_world(player: &mut Player, world: &mut World, steps: usize) {
        for _ in 0..steps {
            player.update(world, &input());
            world.update();
        }
    }

    /// True if any of the player's cells holds a liquid.
    fn liquid_inside(player: &Player, world: &World) -> bool {
        let area = player.area();
        (area.min_y..=area.max_y)
            .flat_map(|y| (area.min_x..=area.max_x).map(move |x| (x, y)))
            .any(|(x, y)| world.get(x, y).is_some_and(|m| m.is_liquid()))
    }

    #[test]
    fn pushes_water_aside() {
        // Water 6 deep. The player stands in it, up to their waist.
        let mut world = world_with_pool(Material::Water, 29);
        let mut player = Player::new(vec2(30.0, 35.0));
        run_with_world(&mut player, &mut world, 300);
        assert_eq!(player.pos.y, 35.0, "should still stand on the floor");
        assert!(!liquid_inside(&player, &world));
        // Nothing is lost: the water the player took the place of (5 x 6
        // cells) rose above the old surface.
        assert_eq!(count(&world, Material::Water, 0..35), 60 * 6);
        assert_eq!(count(&world, Material::Water, 0..29), 5 * 6);
    }

    #[test]
    fn floats_in_water_with_the_head_out() {
        let mut world = world_with_pool(Material::Water, 15);
        let mut player = Player::new(vec2(30.0, 14.0));
        run_with_world(&mut player, &mut world, 600);
        assert!(!liquid_inside(&player, &world));
        assert_eq!(count(&world, Material::Water, 0..35), 60 * 20);
        let (surface, _) = player.liquid_around(&world).expect("should be in water");
        let depth = (player.pos.y - surface) / HEIGHT;
        assert!(
            (0.75..0.95).contains(&depth),
            "{depth} of the player is under water"
        );
        assert!(player.vel.y.abs() < 0.05, "still moving: {}", player.vel.y);
    }

    #[test]
    fn floats_up_beside_something_over_the_water() {
        // A stone shelf in the water, right beside the player (on their
        // left). Under it, the water ends at the shelf, which isn't the
        // surface: the player must still float up to the real one.
        let mut world = world_with_pool(Material::Water, 15);
        for y in 22..24 {
            for x in 0..28 {
                world.set(x, y, Material::Stone);
            }
        }
        let mut player = Player::new(vec2(30.5, 35.0));
        run_with_world(&mut player, &mut world, 600);
        assert_eq!(player.area().min_x, 28, "should be right beside the shelf");
        let (surface, _) = player.liquid_around(&world).expect("should be in water");
        let depth = (player.pos.y - surface) / HEIGHT;
        assert!(
            (0.75..0.95).contains(&depth),
            "{depth} of the player is under water, at y = {}",
            player.pos.y
        );
        assert!(surface < 16.0, "the surface is at y = {surface}");
    }

    #[test]
    fn sinks_in_oil() {
        let mut world = world_with_pool(Material::Oil, 15);
        let mut player = Player::new(vec2(30.0, 14.0));
        run_with_world(&mut player, &mut world, 900);
        assert_eq!(player.pos.y, 35.0, "should be on the floor");
        assert!(!liquid_inside(&player, &world));
        assert_eq!(count(&world, Material::Oil, 0..35), 60 * 20);
    }

    #[test]
    fn faces_the_aim() {
        let mut player = Player::new(vec2(30.0, 35.0));
        player.aim = vec2(10.0, 30.0);
        assert_eq!(player.facing(), -1.0);
        player.aim = vec2(50.0, 30.0);
        assert_eq!(player.facing(), 1.0);
    }
}
