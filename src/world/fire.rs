//! Fire: flames, burning wood, and what fire does to the cells around it.

use macroquad::rand::gen_range;

use super::World;
use crate::material::Material;

/// The chance per step that a flame moves up (it flickers, so not always).
const FLAME_RISE_CHANCE: f32 = 0.6;

/// The same, for a flame that still has something to burn next to it. It
/// mostly clings to its fuel, so a pool of oil burns up completely instead
/// of the flames flying off and leaving some of it behind.
const FLAME_CLING_RISE_CHANCE: f32 = 0.05;

/// The chance per step that burning wood sends a flame into the empty cell
/// above it.
const EMBER_FLAME_CHANCE: f32 = 0.25;

/// The chance that a flame leaves a puff of smoke when it burns out.
const SMOKE_CHANCE: f32 = 0.35;

/// The chance that water touching fire turns into steam.
const STEAM_CHANCE: f32 = 0.2;

/// Burning oil lasts this many times longer than a normal flame.
const OIL_FIRE_LIFE_FACTOR: u16 = 2;

/// The 8 cells around a cell, as (dx, dy) offsets.
const NEIGHBORS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

// `pub(super)` makes a method visible to the parent module (`world`) and
// its other files; plain `fn` would keep it private to this file.
impl World {
    /// Sets the cell at (x, y) on fire, if it can burn: wood starts to glow,
    /// oil turns into a long-lasting flame, grass into a short one. Does nothing to anything else,
    /// or to a cell that can't catch fire right now (see `can_catch_fire`).
    pub fn ignite(&mut self, x: i32, y: i32) {
        if !self.can_catch_fire(x, y) {
            return;
        }
        match self.get(x, y) {
            Some(Material::Wood) => self.transform(x, y, Material::Ember),
            Some(Material::Grass) => self.transform(x, y, Material::Fire),
            Some(Material::Oil) => {
                self.transform(x, y, Material::Fire);
                let index = self.index(x, y);
                self.cells[index].life *= OIL_FIRE_LIFE_FACTOR;
            }
            _ => {}
        }
    }

    /// A flame: burns out after a while, sets things around it on fire,
    /// is put out by water, and flickers upward.
    pub(super) fn update_fire(&mut self, x: i32, y: i32) {
        if self.burn_down(x, y) || self.affect_neighbors(x, y) {
            return;
        }
        let rise_chance = if self.touches_fuel(x, y) {
            FLAME_CLING_RISE_CHANCE
        } else {
            FLAME_RISE_CHANCE
        };
        if gen_range(0.0, 1.0) < rise_chance {
            let dx = gen_range(-1, 2); // -1, 0 or 1
            self.try_move(x, y, x + dx, y - 1);
        }
    }

    /// Burning wood: stays in place and burns for a while, sets things
    /// around it on fire, and sends flames up. Water puts it out, leaving
    /// wood that can catch fire again.
    pub(super) fn update_ember(&mut self, x: i32, y: i32) {
        if self.burn_down(x, y) || self.affect_neighbors(x, y) {
            return;
        }
        if gen_range(0.0, 1.0) < EMBER_FLAME_CHANCE && self.get(x, y - 1) == Some(Material::Empty) {
            self.transform(x, y - 1, Material::Fire);
        }
    }

    /// Fire needs air: only a flammable cell on the surface catches fire,
    /// one that touches empty space or a gas (smoke, flames, steam). Wood
    /// surrounded by more wood (or by water, or stone) doesn't burn yet. So
    /// fire eats into wood from the outside, layer by layer: each burned-out
    /// cell uncovers the ones behind it. And as the burning part is always on
    /// the surface, water can always reach it to put it out.
    fn can_catch_fire(&self, x: i32, y: i32) -> bool {
        let flammable = self.get(x, y).is_some_and(|m| m.flammability() > 0.0);
        flammable
            && NEIGHBORS
                .iter()
                .any(|&(dx, dy)| self.is_open(x + dx, y + dy))
    }

    /// Counts down the life of the burning cell at (x, y). Returns true if
    /// it burned out. Burned-out wood leaves a flame, which can set the wood
    /// behind it (that it just uncovered) on fire. A burned-out flame leaves
    /// a puff of smoke or nothing.
    fn burn_down(&mut self, x: i32, y: i32) -> bool {
        // Burning cells change every step (their color flickers), so they
        // stay awake and get redrawn.
        self.wake_around(x, y);
        let index = self.index(x, y);
        if self.cells[index].life > 0 {
            self.cells[index].life -= 1;
            return false;
        }
        let leftover = if self.cells[index].material == Material::Ember {
            Material::Fire
        } else if gen_range(0.0, 1.0) < SMOKE_CHANCE {
            Material::Smoke
        } else {
            Material::Empty
        };
        self.transform(x, y, leftover);
        true
    }

    /// True if any of the 8 cells around (x, y) can catch fire.
    fn touches_fuel(&self, x: i32, y: i32) -> bool {
        // `any` is like `.some()` on a TypeScript array.
        NEIGHBORS
            .iter()
            .any(|&(dx, dy)| self.can_catch_fire(x + dx, y + dy))
    }

    /// What the burning cell at (x, y) does to the 8 cells around it: sets
    /// flammable ones on fire (each with its own chance), and is put out by
    /// water, which partly turns into steam. Returns true if it was put out.
    fn affect_neighbors(&mut self, x: i32, y: i32) -> bool {
        for (dx, dy) in NEIGHBORS {
            let (nx, ny) = (x + dx, y + dy);
            match self.get(nx, ny) {
                Some(Material::Water) => {
                    if gen_range(0.0, 1.0) < STEAM_CHANCE {
                        self.transform(nx, ny, Material::Steam);
                    }
                    let put_out = if self.get(x, y) == Some(Material::Ember) {
                        Material::Wood
                    } else {
                        Material::Smoke
                    };
                    self.transform(x, y, put_out);
                    return true;
                }
                // `if` after a pattern adds a condition (a "match guard").
                Some(other) if gen_range(0.0, 1.0) < other.flammability() => {
                    self.ignite(nx, ny);
                }
                _ => {}
            }
        }
        false
    }
}
