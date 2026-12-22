//! The player's weapons. Each one turns "trigger held down" into particles.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use crate::particles::{BULLET_POWER, Kind, Particle, Particles};
use crate::sound::{Noises, Sound};

/// Bullet speed, in cells per step.
const BULLET_SPEED: f32 = 10.0;
/// Steps between two shots of the gun.
const GUN_COOLDOWN: u32 = 8;
/// How far off the aim a shot can go, in radians (1 radian ≈ 57°).
const GUN_SPREAD: f32 = 0.015;

/// Steps between two grenades, and how fast they're thrown.
const GRENADE_COOLDOWN: u32 = 35;
const THROW_SPEED: f32 = 3.5;

const FLAMES_PER_STEP: usize = 4;
const FLAME_SPEED: (f32, f32) = (2.8, 3.8);
const FLAME_SPREAD: f32 = 0.15;

const DROPS_PER_STEP: usize = 4;
const WATER_SPEED: (f32, f32) = (4.5, 5.5);
const WATER_SPREAD: f32 = 0.06;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weapon {
    Gun,
    Flamethrower,
    WaterHose,
    Grenade,
}

impl Weapon {
    /// All weapons, in order (keys 1 to 4).
    pub const ALL: [Weapon; 4] = [
        Weapon::Gun,
        Weapon::Flamethrower,
        Weapon::WaterHose,
        Weapon::Grenade,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Weapon::Gun => "Gun",
            Weapon::Flamethrower => "Flamethrower",
            Weapon::WaterHose => "Water hose",
            Weapon::Grenade => "Grenade",
        }
    }

    /// The weapon's color, for its toolbar button. (What it looks like in
    /// the player's hands is in figure.rs.)
    pub fn color(self) -> Color {
        match self {
            Weapon::Gun => Color::from_rgba(170, 170, 180, 255),
            Weapon::Flamethrower => Color::from_rgba(240, 120, 40, 255),
            Weapon::WaterHose => Color::from_rgba(70, 140, 240, 255),
            Weapon::Grenade => Color::from_rgba(96, 140, 74, 255),
        }
    }
}

pub struct Arsenal {
    pub selected: Weapon,
    /// Steps until the gun can fire (or a grenade be thrown) again.
    cooldown: u32,
}

impl Arsenal {
    pub fn new() -> Arsenal {
        Arsenal {
            selected: Weapon::Gun,
            cooldown: 0,
        }
    }

    /// Called once per simulation step. If `trigger` is held, fires the
    /// selected weapon from `muzzle` (in cells) in `direction` (a vector of
    /// length 1).
    pub fn update(
        &mut self,
        trigger: bool,
        muzzle: Vec2,
        direction: Vec2,
        particles: &mut Particles,
        noises: &mut Noises,
    ) {
        self.cooldown = self.cooldown.saturating_sub(1);
        if !trigger {
            return;
        }
        match self.selected {
            Weapon::Gun => {
                if self.cooldown == 0 {
                    let vel = spread(direction, GUN_SPREAD) * BULLET_SPEED;
                    let bullet = Kind::Bullet {
                        power: BULLET_POWER,
                    };
                    particles.spawn(Particle::new(muzzle, vel, bullet));
                    self.cooldown = GUN_COOLDOWN;
                    noises.add(Sound::Shot, muzzle, 1.0);
                }
            }
            Weapon::Flamethrower => {
                noises.add(Sound::Flamethrower, muzzle, 1.0);
                for _ in 0..FLAMES_PER_STEP {
                    let speed = gen_range(FLAME_SPEED.0, FLAME_SPEED.1);
                    let vel = spread(direction, FLAME_SPREAD) * speed;
                    particles.spawn(Particle::new(muzzle, vel, Kind::Flame));
                }
            }
            Weapon::Grenade => {
                if self.cooldown == 0 {
                    let vel = direction * THROW_SPEED;
                    particles.spawn(Particle::new(muzzle, vel, Kind::Grenade));
                    self.cooldown = GRENADE_COOLDOWN;
                    noises.add(Sound::Throw, muzzle, 1.0);
                }
            }
            Weapon::WaterHose => {
                noises.add(Sound::WaterHose, muzzle, 1.0);
                for _ in 0..DROPS_PER_STEP {
                    let speed = gen_range(WATER_SPEED.0, WATER_SPEED.1);
                    let vel = spread(direction, WATER_SPREAD) * speed;
                    particles.spawn(Particle::new(muzzle, vel, Kind::Water));
                }
            }
        }
    }
}

/// `direction`, turned by a random angle of up to `max_angle` either way.
fn spread(direction: Vec2, max_angle: f32) -> Vec2 {
    // `Vec2::from_angle(a).rotate(v)` turns v by the angle a.
    Vec2::from_angle(gen_range(-max_angle, max_angle)).rotate(direction)
}
