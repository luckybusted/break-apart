//! The player: a small figure that runs, jumps and flies (jetpack) through
//! the pixel world, and aims at the mouse.
//!
//! The player isn't made of cells. It's a rectangle that moves freely and
//! checks the cells it would overlap: solid ones (sand, stone, wood) block
//! it, liquids slow it down, and gases don't matter.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::camera::Camera;
use crate::world::World;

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
/// In a liquid, velocity is multiplied by this every step, and gravity is
/// weaker: the player sinks and moves slowly.
const LIQUID_DRAG: f32 = 0.85;
const LIQUID_GRAVITY: f32 = 0.3;

/// Length of the weapon barrel, in cells.
const BARREL_LENGTH: f32 = 6.0;
/// Height of the shoulder (where the barrel starts) above the feet.
const SHOULDER_HEIGHT: f32 = 8.0;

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
}

impl Player {
    pub fn new(pos: Vec2) -> Player {
        Player {
            pos,
            vel: Vec2::ZERO,
            on_ground: false,
            flying: false,
            aim: pos + vec2(10.0, 0.0),
        }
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

    /// Moves the player one simulation step.
    pub fn update(&mut self, world: &World, input: &PlayerInput) {
        self.aim = input.aim;
        self.flying = input.fly;

        // Stuck inside something (sand fell on the player, or someone
        // painted over them)? Climb out, one cell per step.
        if self.collides(world, self.pos) {
            self.pos.y -= 1.0;
            self.vel = Vec2::ZERO;
            return;
        }

        self.on_ground = self.collides(world, self.pos + vec2(0.0, 0.01));
        let in_liquid = world
            .get(
                self.center().x.floor() as i32,
                self.center().y.floor() as i32,
            )
            .is_some_and(|m| m.is_liquid());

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
        }
        let gravity = if in_liquid {
            GRAVITY * LIQUID_GRAVITY
        } else {
            GRAVITY
        };
        self.vel.y += gravity;
        if input.fly {
            self.vel.y = (self.vel.y - JET_ACCELERATION).max(-MAX_FLY_SPEED);
        }
        self.vel.y = self.vel.y.min(MAX_FALL_SPEED);
        if in_liquid {
            self.vel *= LIQUID_DRAG;
        }

        self.move_horizontally(world);
        self.move_vertically(world);
    }

    /// Moves by vel.x, in small steps, walking up low steps and stopping at
    /// walls.
    fn move_horizontally(&mut self, world: &World) {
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
                Some(lifted) if self.on_ground => self.pos = lifted,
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
        // The cells the box covers. The box's right and bottom edges are
        // exclusive: a box ending exactly at x = 10.0 doesn't touch cell 10.
        let min_x = (pos.x - WIDTH / 2.0).floor() as i32;
        let max_x = (pos.x + WIDTH / 2.0).ceil() as i32 - 1;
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

    /// Draws a simple figure: legs, body, a backpack (the jetpack), a head
    /// with an eye on the side it faces, and the weapon barrel pointing at
    /// the aim.
    pub fn draw(&self, camera: &Camera, barrel_color: Color) {
        let facing = self.facing();
        let scale = camera.scale();
        // Draws a box given in cells relative to the feet: `x` from the
        // center (mirrored when facing left), `y` up from the feet.
        let part = |x: f32, y: f32, w: f32, h: f32, color: Color| {
            let left = if facing > 0.0 { x } else { -x - w };
            let corner = camera.world_to_screen(self.pos + vec2(left, -y - h));
            draw_rectangle(corner.x, corner.y, w * scale, h * scale, color);
        };

        let legs = Color::from_rgba(40, 45, 60, 255);
        let body = Color::from_rgba(60, 170, 150, 255);
        let pack = Color::from_rgba(90, 95, 105, 255);
        let skin = Color::from_rgba(235, 200, 165, 255);
        let eye = Color::from_rgba(20, 20, 30, 255);

        part(-2.0, 0.0, 2.0, 4.0, legs);
        part(0.5, 0.0, 2.0, 4.0, legs);
        part(-2.5, 4.0, 5.0, 4.5, body);
        part(-3.5, 4.5, 1.5, 3.5, pack);
        part(-1.5, 8.5, 4.0, 3.5, skin);
        part(1.5, 10.0, 1.0, 1.0, eye);

        if self.flying {
            // Jetpack flame: a few flickering pixels under the backpack.
            for _ in 0..4 {
                let color = Color::new(1.0, gen_range(0.4, 0.9), 0.1, 1.0);
                part(
                    -3.5 + gen_range(0.0, 1.5),
                    4.5 - gen_range(1.0, 4.0),
                    1.0,
                    1.0,
                    color,
                );
            }
        }

        let from = camera.world_to_screen(self.shoulder());
        let to = camera.world_to_screen(self.muzzle());
        draw_line(from.x, from.y, to.x, to.y, 1.5 * scale, barrel_color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::Material;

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

    fn run(player: &mut Player, world: &World, input: &PlayerInput, steps: usize) {
        for _ in 0..steps {
            player.update(world, input);
        }
    }

    #[test]
    fn falls_and_lands_on_the_floor() {
        let world = world_with_floor();
        let mut player = Player::new(vec2(30.0, 15.0));
        run(&mut player, &world, &input(), 60);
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
        run(&mut player, &world, &right, 60);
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
        run(&mut player, &world, &right, 60);
        assert!(
            player.pos.x > 45.0,
            "stopped at the step, x = {}",
            player.pos.x
        );
        assert_eq!(player.pos.y, 33.0);
    }

    #[test]
    fn flies_up_while_holding_and_comes_back_down() {
        let world = world_with_floor();
        let mut player = Player::new(vec2(30.0, 35.0));
        let fly = PlayerInput {
            fly: true,
            ..input()
        };
        run(&mut player, &world, &fly, 30);
        assert!(
            player.pos.y < 30.0,
            "should be flying, y = {}",
            player.pos.y
        );
        run(&mut player, &world, &input(), 120);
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
        run(&mut player, &world, &input(), 20);
        assert!(!player.collides(&world, player.pos));
        assert_eq!(player.pos.y, 28.0);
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
